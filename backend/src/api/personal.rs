//! Endpoints with personal data. They exist only with `PERSONAL_FEATURES=true`.
//!
//! There is no login, so `guard` makes sure requests come from our own page:
//! the host check stops DNS rebinding, and the origin check stops other
//! websites from writing through the owner's browser.

use std::sync::Arc;

use axum::{
    Json,
    extract::{Path, Request, State, rejection::JsonRejection},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::{AppState, error::ApiError};
use crate::{
    domain::alert::{Alert, Condition, is_met},
    providers::telegram::Telegram,
    storage::alerts::{self, Event, NewAlert},
};

pub struct Personal {
    /// Addresses the page is opened at, such as `http://127.0.0.1:8088`.
    pub web_origins: Vec<String>,
    pub telegram: Option<Telegram>,
    /// For looking up past exchange rates.
    pub client: reqwest::Client,
}

impl Personal {
    fn allows(&self, method: &Method, headers: &HeaderMap) -> bool {
        let read = |name| headers.get(name).and_then(|value| value.to_str().ok());
        let known_host = read(header::HOST).is_some_and(|host| {
            self.web_origins
                .iter()
                .any(|origin| origin.split_once("://").is_some_and(|(_, known)| known == host))
        });
        let known_origin =
            read(header::ORIGIN).map(|origin| self.web_origins.iter().any(|known| known == origin));
        // Browsers always send an origin when writing.
        known_host && known_origin.unwrap_or(method == Method::GET)
    }
}

pub async fn guard(
    State(personal): State<Arc<Personal>>,
    request: Request,
    next: Next,
) -> Response {
    if personal.allows(request.method(), request.headers()) {
        let mut response = next.run(request).await;
        response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        response
    } else {
        ApiError::Forbidden("open this page at an address listed in WEB_ORIGINS").into_response()
    }
}

#[derive(Serialize)]
pub struct Features {
    personal: bool,
}

pub async fn features(State(state): State<AppState>) -> Json<Features> {
    Json(Features { personal: state.personal.is_some() })
}

#[derive(Serialize)]
pub struct AlertsView {
    /// Whether messages can be sent at all.
    telegram: bool,
    alerts: Vec<Alert>,
    events: Vec<Event>,
}

pub async fn list(State(state): State<AppState>) -> Result<Json<AlertsView>, ApiError> {
    let telegram = state.personal.as_ref().is_some_and(|personal| personal.telegram.is_some());
    let alerts = alerts::all(&state.pool).await?;
    let events = alerts::recent_events(&state.pool).await?;
    Ok(Json(AlertsView { telegram, alerts, events }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateAlert {
    symbol: String,
    condition: Condition,
    target: Decimal,
    #[serde(default)]
    note: String,
}

const MAX_PRICE: Decimal = Decimal::from_parts(1_000_000_000, 0, 0, false, 0);
const MAX_MOVE: Decimal = Decimal::ONE_HUNDRED;
const MAX_NOTE_CHARS: usize = 200;

pub async fn create(
    State(state): State<AppState>,
    body: Result<Json<CreateAlert>, JsonRejection>,
) -> Result<(StatusCode, Json<Alert>), ApiError> {
    let Json(new) = body.map_err(|_| ApiError::BadRequest("invalid alert"))?;
    let item = state.instrument(&new.symbol).ok_or(ApiError::NotFound("unknown symbol"))?;
    let limit = if new.condition == Condition::Move { MAX_MOVE } else { MAX_PRICE };
    if new.target <= Decimal::ZERO || new.target > limit || new.target.normalize().scale() > 8 {
        return Err(ApiError::BadRequest("target is out of range"));
    }
    let note = new.note.trim();
    if note.chars().count() > MAX_NOTE_CHARS || note.chars().any(char::is_control) {
        return Err(ApiError::BadRequest("note must be one line of at most 200 characters"));
    }
    let disarmed_at = state
        .hub
        .get(&item.symbol)
        .filter(|quote| is_met(new.condition, new.target, quote))
        .map(|quote| quote.as_of);
    let alert = NewAlert {
        symbol: &item.symbol,
        condition: new.condition,
        target: new.target.normalize(),
        note,
        disarmed_at,
    };
    let created = alerts::create(&state.pool, alert)
        .await?
        .ok_or(ApiError::Conflict("the maximum of 50 alerts is reached"))?;
    Ok((StatusCode::CREATED, Json(created)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateAlert {
    paused: bool,
}

pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    body: Result<Json<UpdateAlert>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(change) = body.map_err(|_| ApiError::BadRequest("invalid change"))?;
    found(alerts::set_paused(&state.pool, id, change.paused).await?)
}

pub async fn delete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    found(alerts::delete(&state.pool, id).await?)
}

fn found(exists: bool) -> Result<StatusCode, ApiError> {
    if exists { Ok(StatusCode::NO_CONTENT) } else { Err(ApiError::NotFound("unknown alert")) }
}

/// Sends a sample message right away, to check the Telegram settings.
pub async fn test_message(State(state): State<AppState>) -> Result<StatusCode, ApiError> {
    let telegram = state
        .personal
        .as_ref()
        .and_then(|personal| personal.telegram.as_ref())
        .ok_or(ApiError::Conflict("Telegram is not set up"))?;
    telegram.send("Market Tracer can reach you here.").await.map_err(|error| {
        tracing::warn!(%error, "test message failed");
        ApiError::BadGateway("Telegram did not accept the message; check the token and chat ID")
    })?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allows(method: Method, host: &str, origin: Option<&str>) -> bool {
        let personal = Personal {
            web_origins: vec!["http://127.0.0.1:8088".into()],
            telegram: None,
            client: reqwest::Client::new(),
        };
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, host.parse().unwrap());
        if let Some(origin) = origin {
            headers.insert(header::ORIGIN, origin.parse().unwrap());
        }
        personal.allows(&method, &headers)
    }

    #[test]
    fn accepts_only_our_own_page() {
        let ours = Some("http://127.0.0.1:8088");
        assert!(allows(Method::GET, "127.0.0.1:8088", None));
        assert!(allows(Method::POST, "127.0.0.1:8088", ours));
        assert!(!allows(Method::POST, "127.0.0.1:8088", None), "writing needs an origin");
        assert!(!allows(Method::POST, "127.0.0.1:8088", Some("https://evil.example")));
        assert!(!allows(Method::POST, "127.0.0.1:8088", Some("null")));
        assert!(!allows(Method::GET, "evil.example", None), "DNS rebinding");
        assert!(!allows(Method::GET, "evil.example:8088", Some("http://evil.example:8088")));
    }
}
