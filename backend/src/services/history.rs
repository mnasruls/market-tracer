use std::{collections::HashSet, sync::Arc, time::Duration};

use chrono::{DateTime, TimeDelta, Utc};
use reqwest::Client;
use sqlx::PgPool;
use tokio::time::{Instant, interval, sleep};
use tracing::{info, warn};

use super::watchlist::{Watchlist, tick_or_change};
use crate::{
    domain::{
        candle::{Candle, Interval},
        instrument::Instrument,
    },
    providers::{ProviderError, binance, yahoo},
    storage::database,
};

const SYNC_EVERY: Duration = Duration::from_secs(5 * 60);
const FULL_SYNC_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
const PAUSE_BETWEEN_CALLS: Duration = Duration::from_millis(300);
const INTRADAY_HISTORY: TimeDelta = TimeDelta::days(31);
const INTRADAY_RETENTION: TimeDelta = TimeDelta::days(35);
const DAILY_HISTORY: TimeDelta = TimeDelta::days(5 * 366);

#[derive(Debug, thiserror::Error)]
enum SyncError {
    #[error(transparent)]
    Provider(#[from] ProviderError),
    #[error("database: {0}")]
    Database(#[from] sqlx::Error),
}

/// Keeps candles current. A full sync runs at startup and daily, which also
/// picks up stock-split adjustments to old prices. An asset that was just added
/// gets its own full sync right away.
pub async fn run(pool: PgPool, client: Client, watchlist: Arc<Watchlist>) {
    let mut ticks = interval(SYNC_EVERY);
    let mut changes = watchlist.subscribe();
    let mut synced: HashSet<String> = HashSet::new();
    let mut last_full: Option<Instant> = None;
    loop {
        let scheduled = tick_or_change(&mut ticks, &mut changes).await;
        let full = scheduled && last_full.is_none_or(|at| at.elapsed() >= FULL_SYNC_EVERY);
        let now = Utc::now();
        let mut failures = 0;
        let instruments = watchlist.current();
        synced.retain(|symbol| instruments.iter().any(|item| item.symbol == *symbol));
        for item in instruments.iter() {
            let whole = full || !synced.contains(&item.symbol);
            if !whole && !(scheduled && item.market.is_active(now)) {
                continue;
            }
            let failures_before = failures;
            for candle_interval in [Interval::Day, Interval::FiveMinutes] {
                if let Err(error) = sync(&pool, &client, item, candle_interval, whole, now).await {
                    failures += 1;
                    warn!(%error, symbol = item.symbol, interval = candle_interval.as_str(), "candle sync failed");
                }
                sleep(PAUSE_BETWEEN_CALLS).await;
            }
            if whole && failures == failures_before {
                synced.insert(item.symbol.clone());
            }
        }
        if full {
            info!(failures, "full candle sync finished");
            if failures == 0 {
                last_full = Some(Instant::now());
            }
            if let Err(error) = database::prune_intraday(&pool, now - INTRADAY_RETENTION).await {
                warn!(%error, "pruning candles failed");
            }
        }
    }
}

async fn sync(
    pool: &PgPool,
    client: &Client,
    item: &Instrument,
    candle_interval: Interval,
    full: bool,
    now: DateTime<Utc>,
) -> Result<(), SyncError> {
    let latest = if full {
        None
    } else {
        database::latest_candle_time(pool, &item.symbol, candle_interval).await?
    };
    let since = sync_start(latest, candle_interval, now);
    let candles = fetch(client, item, candle_interval, since, now).await?;
    database::upsert_candles(pool, &item.symbol, candle_interval, &item.history_source, &candles)
        .await?;
    Ok(())
}

/// Resumes from the newest stored candle, which may have been incomplete.
fn sync_start(
    latest: Option<DateTime<Utc>>,
    candle_interval: Interval,
    now: DateTime<Utc>,
) -> DateTime<Utc> {
    let oldest = now
        - match candle_interval {
            Interval::FiveMinutes => INTRADAY_HISTORY,
            Interval::Day => DAILY_HISTORY,
        };
    latest.map_or(oldest, |time| time.max(oldest))
}

async fn fetch(
    client: &Client,
    item: &Instrument,
    candle_interval: Interval,
    since: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Result<Vec<Candle>, ProviderError> {
    if item.history_source == "binance" {
        return binance::fetch_candles(client, &item.history_symbol, candle_interval, since).await;
    }
    let range = yahoo_range(candle_interval, now - since);
    let chart = yahoo::fetch_chart(client, &item.history_symbol, candle_interval, range).await?;
    Ok(chart.candles(candle_interval))
}

/// The smallest Yahoo range that covers a gap.
fn yahoo_range(candle_interval: Interval, gap: TimeDelta) -> &'static str {
    match candle_interval {
        Interval::FiveMinutes if gap < TimeDelta::hours(12) => "1d",
        Interval::FiveMinutes if gap < TimeDelta::days(4) => "5d",
        Interval::FiveMinutes => "1mo",
        Interval::Day if gap < TimeDelta::days(4) => "5d",
        Interval::Day if gap < TimeDelta::days(28) => "1mo",
        Interval::Day => "5y",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resumes_from_the_latest_candle_but_never_beyond_the_window() {
        let now: DateTime<Utc> = "2026-12-26T00:00:00Z".parse().unwrap();
        let recent = now - TimeDelta::hours(1);
        assert_eq!(sync_start(Some(recent), Interval::FiveMinutes, now), recent);
        let oldest = now - INTRADAY_HISTORY;
        assert_eq!(sync_start(None, Interval::FiveMinutes, now), oldest);
        let ancient = now - TimeDelta::days(400);
        assert_eq!(sync_start(Some(ancient), Interval::FiveMinutes, now), oldest);
    }

    #[test]
    fn yahoo_range_covers_the_gap() {
        assert_eq!(yahoo_range(Interval::FiveMinutes, TimeDelta::minutes(5)), "1d");
        assert_eq!(yahoo_range(Interval::FiveMinutes, TimeDelta::days(3)), "5d");
        assert_eq!(yahoo_range(Interval::FiveMinutes, INTRADAY_HISTORY), "1mo");
        assert_eq!(yahoo_range(Interval::Day, TimeDelta::days(1)), "5d");
        assert_eq!(yahoo_range(Interval::Day, TimeDelta::days(20)), "1mo");
        assert_eq!(yahoo_range(Interval::Day, DAILY_HISTORY), "5y");
    }
}
