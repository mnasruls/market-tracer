pub mod error;
pub mod events;
pub mod handlers;
pub mod insights;
pub mod limits;
pub mod personal;
pub mod portfolio;
pub mod stream;
pub mod watchlist;

use std::{sync::Arc, time::Duration};

use anyhow::{Context, Result};
use axum::{
    Router,
    http::{HeaderValue, Method, StatusCode, header},
    middleware,
    routing::{delete, get, patch, post},
};
use sqlx::PgPool;
use tokio_util::sync::CancellationToken;
use tower_http::{
    cors::CorsLayer, limit::RequestBodyLimitLayer, set_header::SetResponseHeaderLayer,
    timeout::TimeoutLayer, trace::TraceLayer,
};

use crate::{
    domain::instrument::Instrument,
    services::{hub::Hub, watchlist::Watchlist},
    storage::cache::Cache,
};
use limits::{RateLimiter, StreamSlots};
use personal::Personal;

const REQUESTS_PER_MINUTE: u32 = 120;
/// Each of these calls outside sources, so they get their own lower limit.
const LOOKUPS_PER_MINUTE: u32 = 20;
const STREAMS_PER_CLIENT: usize = 10;
const STREAMS_TOTAL: usize = 200;

#[derive(Clone)]
pub struct AppState {
    pub hub: Arc<Hub>,
    pub pool: PgPool,
    pub cache: Cache,
    pub watchlist: Arc<Watchlist>,
    pub slots: Arc<StreamSlots>,
    pub shutdown: CancellationToken,
    /// Present only when personal features are switched on.
    pub personal: Option<Arc<Personal>>,
}

impl AppState {
    pub fn new(
        hub: Arc<Hub>,
        pool: PgPool,
        cache: Cache,
        watchlist: Arc<Watchlist>,
        shutdown: CancellationToken,
        personal: Option<Personal>,
    ) -> Self {
        let slots = Arc::new(StreamSlots::new(STREAMS_PER_CLIENT, STREAMS_TOTAL));
        Self { hub, pool, cache, watchlist, slots, shutdown, personal: personal.map(Arc::new) }
    }

    pub fn instrument(&self, symbol: &str) -> Option<Instrument> {
        self.watchlist.current().iter().find(|item| item.symbol == symbol).cloned()
    }
}

pub fn router(state: AppState, cors_origin: Option<&str>, trust_proxy: bool) -> Result<Router> {
    let limiter = Arc::new(RateLimiter::new(REQUESTS_PER_MINUTE));
    let mut api = Router::new()
        .route("/instruments", get(handlers::instruments))
        .route("/quotes", get(handlers::quotes))
        .route("/markets", get(handlers::markets))
        .route("/sparklines", get(handlers::sparklines))
        .route("/instruments/{symbol}/candles", get(handlers::candles))
        .route("/instruments/{symbol}/outlook", get(insights::outlook))
        .route("/instruments/{symbol}/news", get(insights::asset_news))
        .route("/news", get(insights::news))
        .route("/events", get(events::list))
        .route("/summary", get(insights::summary))
        .route("/features", get(personal::features))
        .route("/stream", get(stream::quotes));
    let mut uploads = Router::new();
    if let Some(settings) = state.personal.clone() {
        let guard = middleware::from_fn_with_state(settings, personal::guard);
        let lookups = Arc::new(RateLimiter::new(LOOKUPS_PER_MINUTE));
        let routes = Router::new()
            .route("/watchlist", post(watchlist::add))
            .route("/watchlist/search", get(watchlist::search))
            .route_layer(middleware::from_fn_with_state(lookups, limits::enforce))
            .route("/watchlist/{symbol}", delete(watchlist::remove))
            .route("/alerts", get(personal::list).post(personal::create))
            .route("/alerts/{id}", patch(personal::update).delete(personal::delete))
            .route("/alerts/test", post(personal::test_message))
            .route("/events", post(events::create))
            .route("/events/{id}", delete(events::delete))
            .route("/portfolio", get(portfolio::show))
            .route("/portfolio/transactions", post(portfolio::create))
            .route("/portfolio/transactions/{id}", delete(portfolio::delete))
            .route("/portfolio/export", get(portfolio::export))
            .route("/portfolio/rate", get(portfolio::past_rate))
            .layer(guard.clone());
        api = api.merge(routes);
        uploads = Router::new()
            .route("/portfolio/import", post(portfolio::import))
            .layer(guard)
            .layer(RequestBodyLimitLayer::new(portfolio::IMPORT_LIMIT));
    }
    let api = api
        .layer(RequestBodyLimitLayer::new(1024))
        .merge(uploads)
        .fallback(handlers::not_found)
        .layer(middleware::from_fn_with_state(limiter, limits::enforce))
        .layer(middleware::from_fn_with_state(trust_proxy, limits::identify));

    let mut app = Router::new()
        .nest("/api/v1", api)
        // Not proxied by nginx, so these stay internal.
        .route("/health/live", get(|| async { "ok" }))
        .route("/health/ready", get(handlers::ready))
        .route("/metrics", get(handlers::metrics))
        .with_state(state)
        .layer(TimeoutLayer::with_status_code(
            StatusCode::SERVICE_UNAVAILABLE,
            Duration::from_secs(10),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(TraceLayer::new_for_http());
    if let Some(origin) = cors_origin {
        let origin: HeaderValue = origin.parse().context("CORS_ORIGIN is invalid")?;
        app = app.layer(CorsLayer::new().allow_origin(origin).allow_methods([Method::GET]));
    }
    Ok(app)
}
