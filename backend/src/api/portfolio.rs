//! Portfolio endpoints. They sit behind `personal::guard`, like alerts.

use anyhow::Context;
use axum::{
    Json,
    extract::{Path, Query, State, rejection::JsonRejection},
    http::{StatusCode, header},
    response::IntoResponse,
};
use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Asia::Jakarta;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::{AppState, error::ApiError};
use crate::{
    domain::{
        market::Market,
        portfolio::{Holding, Totals, Trade, replay, summarize},
        quote::Status,
        trade_csv,
    },
    providers::yahoo,
    storage::portfolio::{self as store, Recorded, Refused},
};

/// Enough for the maximum number of trades.
pub const IMPORT_LIMIT: usize = 256 * 1024;

fn today() -> NaiveDate {
    Utc::now().with_timezone(&Jakarta).date_naive()
}

impl From<Refused> for ApiError {
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::Oversold(symbol) => {
                Self::Invalid(format!("more {symbol} would be sold than was held at the time"))
            }
            Refused::Full => Self::Conflict("the maximum of 2000 transactions is reached"),
            Refused::Unknown => Self::NotFound("unknown transaction"),
            Refused::Database(error) => error.into(),
        }
    }
}

#[derive(Serialize)]
struct Rate {
    usd_idr: Decimal,
    received_at: DateTime<Utc>,
    status: Status,
}

#[derive(Serialize)]
struct Transaction {
    #[serde(flatten)]
    recorded: Recorded,
    /// Money paid or received, after the fee, in the transaction's currency.
    amount: Decimal,
}

#[derive(Serialize)]
pub struct Portfolio {
    totals: Totals,
    holdings: Vec<Holding>,
    /// Null until the first exchange rate arrives.
    rate: Option<Rate>,
    transactions: Vec<Transaction>,
}

pub async fn show(State(state): State<AppState>) -> Result<Json<Portfolio>, ApiError> {
    let recorded = store::all(&state.pool).await?;
    let quotes = state.hub.snapshot();
    // The gold job keeps the exchange rate, because gold is shown in Rupiah.
    let rate = quotes.iter().find(|view| view.quote.market == Market::Gold).and_then(|view| {
        let converted = view.quote.converted.as_ref()?;
        let received_at = view.quote.received_at;
        Some(Rate { usd_idr: converted.rate, received_at, status: view.status })
    });
    let mut holdings = Vec::new();
    for item in state.watchlist.current().iter() {
        let trades: Vec<&Trade> =
            recorded.iter().map(|row| &row.trade).filter(|row| row.symbol == item.symbol).collect();
        if trades.is_empty() {
            continue;
        }
        let position = replay(trades).map_err(|_| {
            anyhow::anyhow!("stored {} trades sell more than was held", item.symbol)
        })?;
        let quote = quotes
            .iter()
            .find(|view| view.quote.symbol == item.symbol)
            .map(|view| (view.quote.as_ref(), view.status));
        holdings.push(position.holding(item, quote, rate.as_ref().map(|rate| rate.usd_idr)));
    }
    let totals = summarize(&mut holdings);
    let transactions = recorded
        .into_iter()
        .map(|recorded| Transaction { amount: recorded.trade.amount().normalize(), recorded })
        .collect();
    Ok(Json(Portfolio { totals, holdings, rate, transactions }))
}

fn validate(state: &AppState, trade: &Trade) -> Result<(), &'static str> {
    let item = state.instrument(&trade.symbol).ok_or("unknown symbol")?;
    trade.validate(&item, today())
}

pub async fn create(
    State(state): State<AppState>,
    body: Result<Json<Trade>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(trade) = body.map_err(|_| ApiError::BadRequest("invalid transaction"))?;
    validate(&state, &trade).map_err(ApiError::BadRequest)?;
    store::add(&state.pool, &trade).await?;
    Ok(StatusCode::CREATED)
}

pub async fn delete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    store::delete(&state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn export(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let recorded = store::all(&state.pool).await?;
    let text = trade_csv::write(recorded.iter().rev().map(|row| &row.trade));
    let headers = [
        (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
        (header::CONTENT_DISPOSITION, "attachment; filename=\"market-tracer-portfolio.csv\""),
    ];
    Ok((headers, text))
}

#[derive(Serialize)]
pub struct Imported {
    added: usize,
    already_recorded: usize,
}

pub async fn import(
    State(state): State<AppState>,
    text: String,
) -> Result<Json<Imported>, ApiError> {
    let rows = trade_csv::read(&text).map_err(ApiError::Invalid)?;
    for (line, trade) in &rows {
        validate(&state, trade)
            .map_err(|problem| ApiError::Invalid(format!("line {line}: {problem}")))?;
    }
    let trades: Vec<Trade> = rows.into_iter().map(|(_, trade)| trade).collect();
    let added = store::import(&state.pool, &trades).await?;
    Ok(Json(Imported { added, already_recorded: trades.len() - added }))
}

#[derive(Deserialize)]
pub struct RateQuery {
    date: NaiveDate,
}

#[derive(Serialize)]
pub struct PastRate {
    usd_idr: Decimal,
}

/// The exchange rate on a date, to fill in the form.
pub async fn past_rate(
    State(state): State<AppState>,
    query: Result<Query<RateQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<PastRate>, ApiError> {
    let Query(RateQuery { date }) = query.map_err(|_| ApiError::BadRequest("invalid date"))?;
    let earliest = NaiveDate::from_ymd_opt(2002, 1, 1).unwrap_or_default();
    if date < earliest || date > today() {
        return Err(ApiError::BadRequest("the date must be between 2002 and today"));
    }
    let personal = state.personal.as_ref().context("personal features are off")?;
    let usd_idr = yahoo::usd_idr_on(&personal.client, date).await.map_err(|error| {
        tracing::warn!(%error, %date, "past USD/IDR rate failed");
        ApiError::BadGateway("the exchange rate for that date is unavailable")
    })?;
    Ok(Json(PastRate { usd_idr }))
}
