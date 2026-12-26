use std::{collections::BTreeMap, fmt::Write, time::Duration};

use axum::{
    Json,
    extract::{Path, Query, State, rejection::QueryRejection},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, TimeDelta, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tokio::time::timeout;

use super::{AppState, error::ApiError};
use crate::{
    domain::{
        candle::{Candle, Range},
        instrument::Instrument,
        market::{Market, Session},
    },
    services::hub::QuoteView,
    storage::database,
};

pub async fn not_found() -> ApiError {
    ApiError::NotFound("not found")
}

pub async fn instruments(State(state): State<AppState>) -> Json<Vec<Instrument>> {
    Json(state.watchlist.current().to_vec())
}

pub async fn quotes(State(state): State<AppState>) -> Json<Vec<QuoteView>> {
    Json(state.hub.snapshot())
}

#[derive(Serialize)]
pub struct MarketView {
    market: Market,
    name: &'static str,
    is_open: bool,
    /// When the market next opens or closes. Absent for markets that never close.
    next_change: Option<DateTime<Utc>>,
    /// Sessions from 24 hours ago to 24 hours ahead.
    sessions: Vec<Session>,
}

pub async fn markets() -> Json<Vec<MarketView>> {
    let now = Utc::now();
    Json(Market::ALL.into_iter().map(|market| market_view(market, now)).collect())
}

fn market_view(market: Market, now: DateTime<Utc>) -> MarketView {
    let day = TimeDelta::days(1);
    let current = market.current_session(now);
    let next_change = match current {
        _ if market == Market::Crypto => None,
        Some(session) => Some(session.close),
        // The longest IDX holiday break is about ten days.
        None => market
            .sessions_between(now, now + TimeDelta::days(14))
            .into_iter()
            .map(|session| session.open)
            .find(|open| *open > now),
    };
    MarketView {
        market,
        name: market.name(),
        is_open: current.is_some(),
        next_change,
        sessions: market.sessions_between(now - day, now + day),
    }
}

#[derive(Deserialize)]
pub struct CandleQuery {
    range: Range,
}

#[derive(Serialize)]
struct CandleResponse<'a> {
    symbol: &'a str,
    range: Range,
    interval_seconds: u64,
    source: &'a str,
    price_basis: &'a str,
    candles: Vec<Candle>,
}

pub async fn candles(
    State(state): State<AppState>,
    Path(symbol): Path<String>,
    query: Result<Query<CandleQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let Query(CandleQuery { range }) =
        query.map_err(|_| ApiError::BadRequest("range must be 1d, 1w, 1m, 1y, or 5y"))?;
    let item = state.instrument(&symbol).ok_or(ApiError::NotFound("unknown symbol"))?;

    let key = format!("candles:{}:{}", item.symbol, range.as_str());
    if let Some(cached) = state.cache.get(&key).await {
        return Ok(json_response(cached));
    }
    let candles = database::candles(&state.pool, &item.symbol, item.market, range).await?;
    let is_empty = candles.is_empty();
    let body = serde_json::to_string(&CandleResponse {
        symbol: &item.symbol,
        range,
        interval_seconds: range.bin().as_secs(),
        source: &item.history_source,
        price_basis: &item.history_basis,
        candles,
    })?;
    if !is_empty {
        let minutes = if range == Range::Day { 1 } else { 5 };
        state.cache.set(&key, &body, Some(Duration::from_secs(minutes * 60))).await;
    }
    Ok(json_response(body))
}

pub(super) const SPARKLINES_KEY: &str = "sparklines";

/// Closing prices of the latest day for every instrument, for small charts.
pub async fn sparklines(State(state): State<AppState>) -> Result<Response, ApiError> {
    if let Some(cached) = state.cache.get(SPARKLINES_KEY).await {
        return Ok(json_response(cached));
    }
    let instruments = state.watchlist.current();
    let mut lines: BTreeMap<&str, Vec<Decimal>> = BTreeMap::new();
    for item in instruments.iter() {
        let candles = database::candles(&state.pool, &item.symbol, item.market, Range::Day).await?;
        lines.insert(&item.symbol, thin(candles.iter().map(|candle| candle.close).collect()));
    }
    let body = serde_json::to_string(&lines)?;
    if lines.values().all(|line| !line.is_empty()) {
        state.cache.set(SPARKLINES_KEY, &body, Some(Duration::from_secs(60))).await;
    }
    Ok(json_response(body))
}

/// Keeps at most about 60 points, always including the newest.
fn thin(closes: Vec<Decimal>) -> Vec<Decimal> {
    let step = closes.len().div_ceil(60).max(1);
    let mut kept: Vec<Decimal> = closes.into_iter().rev().step_by(step).collect();
    kept.reverse();
    kept
}

pub(super) fn json_response(body: String) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], body).into_response()
}

#[derive(Serialize)]
struct Readiness {
    postgres: bool,
    redis: bool,
}

/// Ready when Postgres answers. Redis is reported but optional.
pub async fn ready(State(state): State<AppState>) -> Response {
    let query = sqlx::query("SELECT 1").execute(&state.pool);
    let (postgres, redis) =
        tokio::join!(timeout(Duration::from_secs(2), query), state.cache.ping());
    let postgres = matches!(postgres, Ok(Ok(_)));
    let status = if postgres { StatusCode::OK } else { StatusCode::SERVICE_UNAVAILABLE };
    (status, Json(Readiness { postgres, redis })).into_response()
}

/// Prometheus text format.
pub async fn metrics(State(state): State<AppState>) -> String {
    let now = Utc::now();
    let mut text = String::from("# TYPE market_tracer_streams gauge\n");
    let _ = writeln!(text, "market_tracer_streams {}", state.slots.count());
    text.push_str("# TYPE market_tracer_quote_silence_seconds gauge\n");
    for view in state.hub.snapshot() {
        let silence = (now - view.quote.received_at).num_seconds();
        let _ = writeln!(
            text,
            "market_tracer_quote_silence_seconds{{symbol=\"{}\"}} {silence}",
            view.quote.symbol
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thinning_keeps_the_newest_point() {
        let closes: Vec<Decimal> = (0..289).map(Decimal::from).collect();
        let kept = thin(closes);
        assert!(kept.len() <= 60);
        assert_eq!(kept.last(), Some(&288.into()));
        assert_eq!(thin(vec![1.into()]), vec![1.into()]);
        assert!(thin(Vec::new()).is_empty());
    }

    #[test]
    fn next_change_crosses_a_long_holiday() {
        // Christmas closure, then a weekend: IDX reopens Monday at 09:00 WIB.
        let view = market_view(Market::Idx, "2026-12-25T05:00:00Z".parse().unwrap());
        assert!(!view.is_open);
        assert_eq!(view.next_change.unwrap().to_rfc3339(), "2026-12-28T02:00:00+00:00");
    }

    #[test]
    fn open_markets_report_their_close() {
        let view = market_view(Market::Nasdaq, "2026-12-28T15:00:00Z".parse().unwrap());
        assert!(view.is_open);
        assert_eq!(view.next_change.unwrap().to_rfc3339(), "2026-12-28T21:00:00+00:00");
        assert!(market_view(Market::Crypto, Utc::now()).next_change.is_none());
    }
}
