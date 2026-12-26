use std::time::Duration;

use axum::{
    Json,
    extract::{Path, Query, State, rejection::QueryRejection},
    response::Response,
};
use chrono::{TimeDelta, Utc};
use serde::{Deserialize, Serialize};

use super::{AppState, error::ApiError, handlers::json_response};
use crate::{
    domain::{
        event::jakarta_date,
        outlook::{self, Outlook},
    },
    storage::{
        database,
        news::{self, Story},
        summary::{self, Stored},
    },
};

const OUTLOOK_TTL: Duration = Duration::from_secs(5 * 60);
const MAX_STORIES: i64 = 12;
/// Enough to mark charts with every story of about two months.
const MAX_ASSET_STORIES: i64 = 300;

#[derive(Serialize)]
struct OutlookResponse<'a> {
    symbol: &'a str,
    /// Which prices were analyzed. Gold uses futures, not spot.
    price_basis: &'a str,
    /// Null when there is too little price history.
    outlook: Option<Outlook>,
}

pub async fn outlook(
    State(state): State<AppState>,
    Path(symbol): Path<String>,
) -> Result<Response, ApiError> {
    let item = state.instrument(&symbol).ok_or(ApiError::NotFound("unknown symbol"))?;
    let key = format!("outlook:{}", item.symbol);
    if let Some(cached) = state.cache.get(&key).await {
        return Ok(json_response(cached));
    }
    let candles = database::daily_candles(&state.pool, &item.symbol).await?;
    let candles = outlook::completed(candles, item.market, Utc::now());
    let outlook = outlook::analyze(&candles, u32::try_from(item.price_decimals)?);
    let found = outlook.is_some();
    let body = serde_json::to_string(&OutlookResponse {
        symbol: &item.symbol,
        price_basis: &item.history_basis,
        outlook,
    })?;
    if found {
        state.cache.set(&key, &body, Some(OUTLOOK_TTL)).await;
    }
    Ok(json_response(body))
}

/// Limits stories to one asset or one asset class. Without either, all assets.
#[derive(Deserialize)]
pub struct NewsQuery {
    symbol: Option<String>,
    asset_class: Option<String>,
}

pub async fn news(
    State(state): State<AppState>,
    query: Result<Query<NewsQuery>, QueryRejection>,
) -> Result<Json<Vec<Story>>, ApiError> {
    let Query(query) = query.map_err(|_| ApiError::BadRequest("invalid query"))?;
    let instruments = state.watchlist.current();
    let symbols: Vec<&str> = instruments
        .iter()
        .filter(|item| query.symbol.as_ref().is_none_or(|symbol| *symbol == item.symbol))
        .filter(|item| query.asset_class.as_ref().is_none_or(|class| *class == item.asset_class))
        .map(|item| item.symbol.as_str())
        .collect();
    if symbols.is_empty() {
        return Err(ApiError::NotFound("unknown symbol or asset class"));
    }
    Ok(Json(news::latest(&state.pool, &symbols, MAX_STORIES).await?))
}

/// Every stored story about one asset, newest first, for marking charts.
pub async fn asset_news(
    State(state): State<AppState>,
    Path(symbol): Path<String>,
) -> Result<Json<Vec<Story>>, ApiError> {
    let item = state.instrument(&symbol).ok_or(ApiError::NotFound("unknown symbol"))?;
    Ok(Json(news::latest(&state.pool, &[&item.symbol], MAX_ASSET_STORIES).await?))
}

/// The newest daily summary, or null when there is none from today or yesterday.
pub async fn summary(State(state): State<AppState>) -> Result<Json<Option<Stored>>, ApiError> {
    let yesterday = jakarta_date(Utc::now()) - TimeDelta::days(1);
    Ok(Json(summary::latest(&state.pool, yesterday).await?))
}
