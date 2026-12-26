//! Changing which assets are tracked. A personal feature.

use anyhow::Context;
use axum::{
    Json,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::StatusCode,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};

use super::{AppState, error::ApiError, handlers::SPARKLINES_KEY};
use crate::{
    domain::{instrument::Instrument, market::Market},
    services::listing::{self, Refused},
    storage::watchlist::{self as store, Added, Removed},
};

const MAX_QUERY_CHARS: usize = 40;

#[derive(Deserialize)]
pub struct SearchQuery {
    q: String,
}

#[derive(Serialize)]
pub struct Found {
    /// Identifies the listing when adding it.
    listing: String,
    ticker: String,
    name: String,
    market: Market,
    /// Whether it is already tracked.
    added: bool,
}

fn client(state: &AppState) -> Result<&Client, ApiError> {
    Ok(&state.personal.as_ref().context("personal features are off")?.client)
}

pub async fn search(
    State(state): State<AppState>,
    query: Result<Query<SearchQuery>, QueryRejection>,
) -> Result<Json<Vec<Found>>, ApiError> {
    let Query(SearchQuery { q }) = query.map_err(|_| ApiError::BadRequest("invalid search"))?;
    let text = q.trim();
    let allowed = |letter: char| letter.is_alphanumeric() || " .&'-".contains(letter);
    if text.is_empty() || text.chars().count() > MAX_QUERY_CHARS || !text.chars().all(allowed) {
        return Err(ApiError::BadRequest("search with 1 to 40 letters or digits"));
    }
    let found = listing::search(client(&state)?, text).await.map_err(|error| {
        tracing::warn!(%error, "asset search failed");
        ApiError::BadGateway("the search is unavailable right now")
    })?;
    let tracked = state.watchlist.current();
    let view = |item: listing::Match| {
        let market = item.listing.market()?;
        let pair = format!("{}USDT", item.ticker);
        let source = if market == Market::Crypto { &pair } else { &item.listing.id };
        Some(Found {
            added: tracked.iter().any(|known| known.quote_symbol == *source),
            name: item.listing.name(),
            ticker: item.ticker,
            market,
            listing: item.listing.id,
        })
    };
    Ok(Json(found.into_iter().filter_map(view).collect()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewAsset {
    listing: String,
}

pub async fn add(
    State(state): State<AppState>,
    body: Result<Json<NewAsset>, JsonRejection>,
) -> Result<(StatusCode, Json<Instrument>), ApiError> {
    let Json(new) = body.map_err(|_| ApiError::BadRequest("invalid asset"))?;
    let (item, quote) =
        listing::resolve(client(&state)?, &new.listing).await.map_err(|refused| match refused {
            Refused::Unknown => ApiError::NotFound("this asset has no usable prices"),
            Refused::NotOnBinance => ApiError::Conflict("Binance does not trade this coin"),
            Refused::OtherCoin => {
                ApiError::Conflict("Binance trades a different coin under this ticker")
            }
            Refused::Source(error) => {
                tracing::warn!(%error, "checking a new asset failed");
                ApiError::BadGateway("the price source is unavailable right now")
            }
        })?;
    let symbol = match store::add(&state.pool, &item).await? {
        Added::Yes(symbol) => symbol,
        Added::AlreadyListed => return Err(ApiError::Conflict("it is already on your list")),
        Added::Full => return Err(ApiError::Conflict("the maximum of 30 assets is reached")),
    };
    state.watchlist.reload(&state.pool).await?;
    if let Some(mut quote) = quote {
        quote.symbol.clone_from(&symbol);
        state.hub.publish(quote);
    }
    state.cache.forget(SPARKLINES_KEY).await;
    let added = state.instrument(&symbol).context("the new asset is missing")?;
    tracing::info!(symbol, "asset added");
    Ok((StatusCode::CREATED, Json(added)))
}

pub async fn remove(
    State(state): State<AppState>,
    Path(symbol): Path<String>,
) -> Result<StatusCode, ApiError> {
    match store::remove(&state.pool, &symbol).await? {
        Removed::Yes => {}
        Removed::Unknown => return Err(ApiError::NotFound("unknown symbol")),
        Removed::Needed => {
            return Err(ApiError::Conflict("gold also supplies the exchange rate, so it stays"));
        }
        Removed::HasTrades => {
            return Err(ApiError::Conflict("it has transactions in your portfolio"));
        }
    }
    state.watchlist.reload(&state.pool).await?;
    state.hub.remove(&symbol);
    state.cache.forget(SPARKLINES_KEY).await;
    tracing::info!(symbol, "asset removed");
    Ok(StatusCode::NO_CONTENT)
}
