use std::{collections::HashSet, sync::Arc, time::Duration};

use chrono::{DateTime, TimeDelta, Utc};
use reqwest::Client;
use sqlx::PgPool;
use tokio::time::{Instant, interval, sleep, sleep_until};
use tracing::{info, warn};

use super::watchlist::Watchlist;
use crate::{
    domain::{
        event::{Event, Kind, from_file, jakarta_date, missing_years},
        instrument::Instrument,
    },
    providers::{ProviderError, fed, yahoo},
    storage::events::{self as store, Origin},
};

const FILE: &str = include_str!("../data/events.csv");
const REFRESH: Duration = Duration::from_secs(24 * 60 * 60);
const RETRY: Duration = Duration::from_secs(60 * 60);
const REMINDER_POLL: Duration = Duration::from_secs(60);
const PAUSE_BETWEEN_CALLS: Duration = Duration::from_secs(1);

/// Keeps the calendar current from our file, the Fed, and Yahoo.
pub async fn run(pool: PgPool, client: Client, watchlist: Arc<Watchlist>) {
    let mut changes = watchlist.subscribe();
    loop {
        changes.borrow_and_update();
        let instruments = watchlist.current();
        let mut known: HashSet<String> =
            instruments.iter().map(|item| item.symbol.clone()).collect();
        let failures = refresh(&pool, &client, &instruments).await;
        info!(failures, "event calendar updated");
        let mut next = Instant::now() + if failures == 0 { REFRESH } else { RETRY };
        loop {
            tokio::select! {
                () = sleep_until(next) => break,
                Ok(()) = changes.changed() => {}
            }
            for item in watchlist.current().iter() {
                if known.insert(item.symbol.clone())
                    && let Err(error) = sync_dividends(&pool, &client, item).await
                {
                    warn!(%error, symbol = item.symbol, "dividends of a new asset failed");
                    next = next.min(Instant::now() + RETRY);
                }
            }
        }
    }
}

async fn sync_dividends(pool: &PgPool, client: &Client, item: &Instrument) -> anyhow::Result<()> {
    if item.quote_source != "yahoo" {
        return Ok(());
    }
    let events = dividends(client, item).await?;
    Ok(store::sync(pool, Origin::Yahoo, &events, jakarta_date(Utc::now())).await?)
}

async fn refresh(pool: &PgPool, client: &Client, instruments: &[Instrument]) -> usize {
    let today = jakarta_date(Utc::now());
    let mut failures = 0;
    let mut check = |name: &str, result: anyhow::Result<()>| {
        if let Err(error) = result {
            failures += 1;
            warn!(%error, name, "event source failed");
        }
    };
    let from_our_file = async {
        let events = from_file(FILE).map_err(anyhow::Error::msg)?;
        Ok(store::sync(pool, Origin::File, &events, today).await?)
    };
    check("file", from_our_file.await);
    let from_fed = async {
        let events = fed_events(client).await?;
        Ok(store::sync(pool, Origin::Fed, &events, today).await?)
    };
    check("fed", from_fed.await);
    for item in instruments.iter().filter(|item| item.quote_source == "yahoo") {
        check(&item.symbol, sync_dividends(pool, client, item).await);
        sleep(PAUSE_BETWEEN_CALLS).await;
    }
    match store::known_years(pool).await {
        Ok(known) => {
            for missing in missing_years(&known, today) {
                warn!(
                    kind = missing.kind.as_str(),
                    year = missing.year,
                    "calendar year is missing"
                );
            }
        }
        Err(error) => check("years", Err(error.into())),
    }
    failures
}

async fn fed_events(client: &Client) -> Result<Vec<Event>, ProviderError> {
    let dates = fed::decision_dates(client).await?;
    let event = |date| Event {
        kind: Kind::Fed,
        symbol: None,
        date,
        amount: None,
        confirmed: true,
        source: "Federal Reserve".into(),
        url: Some(fed::CALENDAR_URL.into()),
    };
    Ok(dates.into_iter().map(event).collect())
}

async fn dividends(client: &Client, item: &Instrument) -> Result<Vec<Event>, ProviderError> {
    let paid = yahoo::dividends(client, &item.quote_symbol).await?;
    let event = |(date, amount)| Event {
        kind: Kind::Dividend,
        symbol: Some(item.symbol.clone()),
        date,
        amount: Some(amount),
        confirmed: true,
        source: "Yahoo Finance".into(),
        url: None,
    };
    Ok(paid.into_iter().map(event).collect())
}

/// Queues reminders. Runs only with personal features on.
pub async fn remind(pool: PgPool, watchlist: Arc<Watchlist>, deliver: bool) {
    let mut ticks = interval(REMINDER_POLL);
    loop {
        ticks.tick().await;
        if let Err(error) = remind_due(&pool, &watchlist.current(), Utc::now(), deliver).await {
            warn!(%error, "event reminders failed");
        }
    }
}

pub async fn remind_due(
    pool: &PgPool,
    instruments: &[Instrument],
    now: DateTime<Utc>,
    deliver: bool,
) -> Result<(), sqlx::Error> {
    let today = jakarta_date(now);
    // Long holidays can put the last day to buy well before the ex-date.
    let events =
        store::between(pool, today - TimeDelta::days(1), today + TimeDelta::days(21)).await?;
    for stored in events.iter().filter(|stored| stored.reminded_at.is_none()) {
        let event = &stored.event;
        let item = instruments.iter().find(|item| Some(&item.symbol) == event.symbol.as_ref());
        if event.symbol.is_some() && item.is_none() {
            // The asset is no longer tracked.
            continue;
        }
        if event.is_reminder_due(item.map(|item| item.market), now)
            && store::remind(pool, stored.id, &event.reminder(item), deliver).await?
        {
            info!(id = stored.id, "event reminder queued");
        }
    }
    Ok(())
}
