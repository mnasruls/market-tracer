use std::{collections::HashMap, sync::Arc, time::Duration};

use chrono::{DateTime, NaiveTime, TimeDelta, Utc};
use chrono_tz::Asia::Jakarta;
use rust_decimal::Decimal;
use sqlx::PgPool;
use tokio::time::{Instant, interval_at};
use tracing::{info, warn};

use super::watchlist::Watchlist;
use crate::{
    domain::{
        event::jakarta_date,
        instrument::Instrument,
        news::title_key,
        outlook::completed,
        summary::{INSTRUCTIONS, Material, Move, Source},
    },
    providers::claude::{Claude, highest_cost},
    storage::{
        database, events, news,
        summary::{self as store, Limits, NewCall},
    },
};

const POLL: Duration = Duration::from_secs(5 * 60);
/// Lets prices and news arrive first after a start.
const START_DELAY: Duration = Duration::from_secs(3 * 60);
const HEADLINES_PER_ASSET: i64 = 6;
/// Shared by all assets, so a longer watchlist does not cost much more.
const HEADLINES: usize = 60;
const HEADLINE_AGE: TimeDelta = TimeDelta::hours(72);
const EVENT_DAYS: TimeDelta = TimeDelta::days(7);
const PAID_CALLS_PER_DAY: i64 = 2;
const PAUSE_BETWEEN_CALLS: TimeDelta = TimeDelta::minutes(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Too early, or today's summary exists.
    NothingToDo,
    /// Yesterday's prices or any headlines are still missing.
    NotEnoughData,
    /// The monthly or daily limit, or the pause after a failure.
    LimitReached,
    Failed,
    Written,
}

pub async fn run(pool: PgPool, watchlist: Arc<Watchlist>, claude: Claude, limit: Decimal) {
    let mut ticks = interval_at(Instant::now() + START_DELAY, POLL);
    let mut previous = Outcome::NothingToDo;
    loop {
        ticks.tick().await;
        match write_due(&pool, &watchlist.current(), &claude, limit, Utc::now()).await {
            Ok(outcome) => {
                if outcome != previous {
                    info!(?outcome, "daily summary");
                }
                previous = outcome;
            }
            Err(error) => warn!(%error, "daily summary failed"),
        }
    }
}

/// Writes today's summary once it is morning in Jakarta. By then New York has
/// closed, and the crypto day, which ends at midnight UTC, is complete.
pub async fn write_due(
    pool: &PgPool,
    instruments: &[Instrument],
    claude: &Claude,
    limit: Decimal,
    now: DateTime<Utc>,
) -> Result<Outcome, sqlx::Error> {
    let today = jakarta_date(now);
    let start = NaiveTime::from_hms_opt(7, 15, 0).unwrap_or_default();
    if now.with_timezone(&Jakarta).time() < start || store::latest(pool, today).await?.is_some() {
        return Ok(Outcome::NothingToDo);
    }
    let material = gather(pool, instruments, now).await?;
    let yesterday = now.date_naive() - TimeDelta::days(1);
    let current = material.moves.iter().any(|item| item.date >= yesterday);
    if !current || material.headlines.is_empty() {
        return Ok(Outcome::NotEnoughData);
    }

    let prompt = material.prompt();
    let call = NewCall { day: today, now, highest_cost: highest_cost(INSTRUCTIONS, &prompt) };
    let limits = Limits {
        monthly_cost: limit,
        paid_calls_per_day: PAID_CALLS_PER_DAY,
        pause: PAUSE_BETWEEN_CALLS,
    };
    let Some(id) = store::reserve(pool, &call, &limits).await? else {
        return Ok(Outcome::LimitReached);
    };
    let reply = claude.write(INSTRUCTIONS, &prompt).await;
    if let Some(cost) = reply.cost {
        store::settle(pool, id, cost).await?;
        info!(%cost, "daily summary requested");
    }
    let draft = match reply.draft {
        Ok(draft) => draft,
        Err(error) => {
            warn!(error, "the summary request failed");
            return Ok(Outcome::Failed);
        }
    };
    let Some(summary) = material.check(draft) else {
        warn!("no text in the summary passed the checks");
        return Ok(Outcome::Failed);
    };
    store::save(pool, today, &summary).await?;
    Ok(Outcome::Written)
}

/// Only public data goes to the service, never the portfolio or alerts. The
/// outlook is left out too: it may not be shown without its track record.
async fn gather(
    pool: &PgPool,
    instruments: &[Instrument],
    now: DateTime<Utc>,
) -> Result<Material, sqlx::Error> {
    let mut material = Material::default();
    let mut seen = HashMap::new();
    let share = i64::try_from(HEADLINES / instruments.len().max(1)).unwrap_or_default();
    let headlines = share.clamp(2, HEADLINES_PER_ASSET);
    for item in instruments {
        let candles =
            completed(database::daily_candles(pool, &item.symbol).await?, item.market, now);
        if let [.., before, last] = candles.as_slice()
            && !before.close.is_zero()
        {
            material.moves.push(Move {
                symbol: item.symbol.clone(),
                name: item.name.clone(),
                date: last.open_time.date_naive(),
                close: last.close,
                change_pct: ((last.close / before.close - Decimal::ONE) * Decimal::ONE_HUNDRED)
                    .round_dp(2),
                price_basis: item.history_basis.clone(),
            });
        }
        for story in news::latest(pool, &[&item.symbol], headlines).await? {
            if story.published_at < now - HEADLINE_AGE {
                continue;
            }
            // The same story can be about several assets.
            let index = *seen.entry(title_key(&story.title)).or_insert_with(|| {
                material.headlines.push(Source {
                    title: story.title,
                    publisher: story.publisher,
                    url: Some(story.url),
                    symbols: Vec::new(),
                });
                material.headlines.len() - 1
            });
            material.headlines[index].symbols.push(item.symbol.clone());
        }
    }
    let today = jakarta_date(now);
    for stored in events::between(pool, today, today + EVENT_DAYS).await? {
        let event = stored.event;
        let item = instruments.iter().find(|item| Some(&item.symbol) == event.symbol.as_ref());
        let tracked = event.symbol.is_none() || item.is_some();
        if tracked && event.is_upcoming(now) {
            let (what, when) = event.describe(item);
            material.events.push(Source {
                title: format!("{what}, {when}"),
                publisher: event.source,
                url: event.url,
                symbols: event.symbol.into_iter().collect(),
            });
        }
    }
    Ok(material)
}
