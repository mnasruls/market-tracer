//! The event calendar. Reading is public; adding dates is a personal feature.

use axum::{
    Json,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, QueryRejection},
    },
    http::StatusCode,
};
use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::{AppState, error::ApiError};
use crate::{
    domain::{
        event::{Event, Kind, Missing, jakarta_date, missing_years},
        instrument::Instrument,
    },
    storage::events::{self as store, Added, Stored},
};

const AHEAD: TimeDelta = TimeDelta::days(120);
/// As far back as the charts go.
const BEHIND: TimeDelta = TimeDelta::days(5 * 366);

#[derive(Serialize)]
struct EventView {
    id: i64,
    kind: Kind,
    symbol: Option<String>,
    date: NaiveDate,
    /// The exact time, when it is known.
    at: Option<DateTime<Utc>>,
    amount: Option<Decimal>,
    /// For dividends, the last trading day that includes it.
    last_day_to_buy: Option<NaiveDate>,
    confirmed: bool,
    source: String,
    url: Option<String>,
    /// Entered by the owner, so it can be deleted.
    own: bool,
}

#[derive(Serialize)]
pub struct Calendar {
    upcoming: Vec<EventView>,
    /// Past dividends of the requested asset.
    past_dividends: Vec<EventView>,
    /// Yearly calendars that still have to be added.
    missing: Vec<Missing>,
}

#[derive(Deserialize)]
pub struct EventsQuery {
    symbol: Option<String>,
}

pub async fn list(
    State(state): State<AppState>,
    query: Result<Query<EventsQuery>, QueryRejection>,
) -> Result<Json<Calendar>, ApiError> {
    let Query(EventsQuery { symbol }) = query.map_err(|_| ApiError::BadRequest("invalid query"))?;
    let asset = match &symbol {
        Some(symbol) => Some(state.instrument(symbol).ok_or(ApiError::NotFound("unknown symbol"))?),
        None => None,
    };
    let now = Utc::now();
    let today = jakarta_date(now);
    let from = today - if asset.is_some() { BEHIND } else { TimeDelta::days(1) };
    let rows = store::between(&state.pool, from, today + AHEAD).await?;
    let (upcoming, past): (Vec<Stored>, Vec<Stored>) = rows
        .into_iter()
        .filter(|row| match (&asset, &row.event.symbol) {
            (Some(asset), _) => concerns(&row.event, asset),
            // Leaves out assets that are no longer tracked.
            (None, Some(symbol)) => state.watchlist.contains(symbol),
            (None, None) => true,
        })
        .partition(|row| row.event.is_upcoming(now));
    let view = |row: Stored| {
        let item = row.event.symbol.as_ref().and_then(|symbol| state.instrument(symbol));
        view(row, item.as_ref())
    };
    let known = store::known_years(&state.pool).await?;
    Ok(Json(Calendar {
        upcoming: upcoming.into_iter().map(view).collect(),
        past_dividends: past
            .into_iter()
            .filter(|row| asset.is_some() && row.event.kind == Kind::Dividend)
            .map(view)
            .collect(),
        missing: missing_years(&known, today),
    }))
}

fn concerns(event: &Event, asset: &Instrument) -> bool {
    match &event.symbol {
        Some(symbol) => *symbol == asset.symbol,
        None => event.kind.concerns(asset.market),
    }
}

fn view(row: Stored, item: Option<&Instrument>) -> EventView {
    let event = row.event;
    EventView {
        id: row.id,
        at: event.at(),
        last_day_to_buy: item.and_then(|item| event.last_day_to_buy(item.market)),
        own: row.origin == "owner",
        kind: event.kind,
        symbol: event.symbol,
        date: event.date,
        amount: event.amount.map(|amount| amount.normalize()),
        confirmed: event.confirmed,
        source: event.source,
        url: event.url,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewEvent {
    kind: Kind,
    symbol: String,
    date: NaiveDate,
    amount: Option<Decimal>,
}

const MAX_AMOUNT: Decimal = Decimal::from_parts(1_000_000, 0, 0, false, 0);

pub async fn create(
    State(state): State<AppState>,
    body: Result<Json<NewEvent>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(new) = body.map_err(|_| ApiError::BadRequest("invalid event"))?;
    let item = state.instrument(&new.symbol).ok_or(ApiError::NotFound("unknown symbol"))?;
    if !matches!(item.asset_class.as_str(), "id_bank" | "id_stock" | "us_stock")
        || !matches!(new.kind, Kind::Dividend | Kind::Earnings)
    {
        return Err(ApiError::BadRequest("only stock dividends and earnings can be added"));
    }
    let today = jakarta_date(Utc::now());
    if new.date < today || new.date > today + TimeDelta::days(366) {
        return Err(ApiError::BadRequest("the date must be within the next year"));
    }
    if new.kind == Kind::Dividend && !item.market.trades_on(new.date) {
        return Err(ApiError::BadRequest("an ex-date must be a trading day"));
    }
    let fits = |amount: Decimal| {
        amount > Decimal::ZERO && amount <= MAX_AMOUNT && amount.normalize().scale() <= 8
    };
    if new.amount.is_some_and(|amount| new.kind != Kind::Dividend || !fits(amount)) {
        return Err(ApiError::BadRequest("the dividend amount is out of range"));
    }
    let event = Event {
        kind: new.kind,
        symbol: Some(item.symbol.clone()),
        date: new.date,
        amount: new.amount,
        confirmed: true,
        source: "Added by you".into(),
        url: None,
    };
    match store::add(&state.pool, &event).await? {
        Added::Yes => Ok(StatusCode::CREATED),
        Added::AlreadyListed => Err(ApiError::Conflict("that date is already listed")),
        Added::Full => Err(ApiError::Conflict("the maximum of 100 own dates is reached")),
    }
}

pub async fn delete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    if store::delete(&state.pool, id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::NotFound("unknown date, or not one you added"))
    }
}
