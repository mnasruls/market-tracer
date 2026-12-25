use std::time::Duration;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sqlx::{PgPool, postgres::PgPoolOptions};

use crate::domain::{
    candle::{Candle, Interval, Range},
    instrument::Instrument,
    market::Market,
};

pub async fn connect(url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(5))
        .connect(url)
        .await
}

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!().run(pool).await
}

pub async fn active_instruments(pool: &PgPool) -> Result<Vec<Instrument>, sqlx::Error> {
    sqlx::query_as(
        "SELECT symbol, name, asset_class, market, currency, unit, price_decimals,
                quote_source, quote_symbol, history_source, history_symbol, history_basis,
                news_language, news_query, news_keywords
         FROM instruments WHERE active ORDER BY sort_order, symbol",
    )
    .fetch_all(pool)
    .await
}

/// Inserts or replaces candles in one statement. Safe to repeat.
pub async fn upsert_candles(
    pool: &PgPool,
    symbol: &str,
    interval: Interval,
    source: &str,
    candles: &[Candle],
) -> Result<u64, sqlx::Error> {
    if candles.is_empty() {
        return Ok(0);
    }
    let times: Vec<DateTime<Utc>> = candles.iter().map(|candle| candle.open_time).collect();
    let column = |pick: fn(&Candle) -> Decimal| candles.iter().map(pick).collect::<Vec<_>>();
    let result = sqlx::query(
        "INSERT INTO candles (symbol, interval, source, open_time, open, high, low, close, volume)
         SELECT $1, $2, $3, * FROM UNNEST
             ($4::timestamptz[], $5::numeric[], $6::numeric[], $7::numeric[], $8::numeric[], $9::numeric[])
         ON CONFLICT (symbol, interval, open_time) DO UPDATE SET
             open = EXCLUDED.open, high = EXCLUDED.high, low = EXCLUDED.low,
             close = EXCLUDED.close, volume = EXCLUDED.volume, source = EXCLUDED.source",
    )
    .bind(symbol)
    .bind(interval.as_str())
    .bind(source)
    .bind(times)
    .bind(column(|candle| candle.open))
    .bind(column(|candle| candle.high))
    .bind(column(|candle| candle.low))
    .bind(column(|candle| candle.close))
    .bind(column(|candle| candle.volume))
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

pub async fn latest_candle_time(
    pool: &PgPool,
    symbol: &str,
    interval: Interval,
) -> Result<Option<DateTime<Utc>>, sqlx::Error> {
    sqlx::query_scalar("SELECT MAX(open_time) FROM candles WHERE symbol = $1 AND interval = $2")
        .bind(symbol)
        .bind(interval.as_str())
        .fetch_one(pool)
        .await
}

/// Candles for a chart range, resampled to the range's bin width.
pub async fn candles(
    pool: &PgPool,
    symbol: &str,
    market: Market,
    range: Range,
) -> Result<Vec<Candle>, sqlx::Error> {
    // 2001-01-01 was a Monday, so weekly bins start on Mondays.
    sqlx::query_as(
        "SELECT date_bin(make_interval(secs => $3), open_time, TIMESTAMPTZ '2001-01-01 00:00+00') AS open_time,
                (array_agg(open ORDER BY open_time))[1] AS open,
                MAX(high) AS high,
                MIN(low) AS low,
                (array_agg(close ORDER BY open_time DESC))[1] AS close,
                SUM(volume) AS volume
         FROM candles
         WHERE symbol = $1 AND interval = $2
           AND open_time > (SELECT MAX(open_time) FROM candles WHERE symbol = $1 AND interval = $2)
                           - make_interval(secs => $4)
         GROUP BY 1 ORDER BY 1",
    )
    .bind(symbol)
    .bind(range.source_interval().as_str())
    .bind(range.bin().as_secs_f64())
    .bind(range.window(market).as_secs_f64())
    .fetch_all(pool)
    .await
}

/// Every stored daily candle, oldest first.
pub async fn daily_candles(pool: &PgPool, symbol: &str) -> Result<Vec<Candle>, sqlx::Error> {
    sqlx::query_as(
        "SELECT open_time, open, high, low, close, volume FROM candles
         WHERE symbol = $1 AND interval = '1d' ORDER BY open_time",
    )
    .bind(symbol)
    .fetch_all(pool)
    .await
}

pub async fn prune_intraday(pool: &PgPool, before: DateTime<Utc>) -> Result<u64, sqlx::Error> {
    let result = sqlx::query("DELETE FROM candles WHERE interval = '5m' AND open_time < $1")
        .bind(before)
        .execute(pool)
        .await?;
    Ok(result.rows_affected())
}
