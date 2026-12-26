//! Shared by the integration tests. Each test file uses only part of it.

#![allow(dead_code)]

use std::{
    env,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};

use axum::{
    Router,
    body::Body,
    extract::connect_info::MockConnectInfo,
    http::{Request, StatusCode},
};
use chrono::{DateTime, Utc};
use http_body_util::BodyExt;
use market_tracer::{
    api::{self, AppState, personal::Personal},
    domain::{
        candle::Candle,
        market::Market,
        quote::{ChangeBasis, PriceBasis, Quote, Source},
    },
    services::{hub::Hub, watchlist::Watchlist},
    storage::{cache::Cache, database},
};
use serde_json::Value;
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool};
use tokio::sync::OnceCell;
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;

/// Nothing listens here, which also proves the app works without Redis.
pub const NO_REDIS: &str = "redis://127.0.0.1:1";

pub struct App {
    pub router: Router,
    pub pool: PgPool,
    pub hub: Arc<Hub>,
    pub shutdown: CancellationToken,
}

pub async fn new_database() -> PgPool {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let base = env::var("TEST_DATABASE_URL")
        .unwrap_or_else(|_| "postgres://test:test@127.0.0.1:55432/market_tracer_test".into());
    static CLEANED: OnceCell<()> = OnceCell::const_new();
    let stamp = Utc::now().timestamp_micros();
    let name = format!("t_{stamp}_{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let mut admin = PgConnection::connect(&base).await.expect("test Postgres is not running");
    CLEANED.get_or_init(|| drop_old_databases(&base, stamp)).await;
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&mut admin)
        .await
        .unwrap();
    let (server, _) = base.rsplit_once('/').unwrap();
    let pool = database::connect(&format!("{server}/{name}")).await.unwrap();
    database::migrate(&pool).await.unwrap();
    pool
}

/// Test databases live in memory, so leftovers of earlier runs would fill it.
/// Recent ones may belong to tests that are running right now.
async fn drop_old_databases(base: &str, now: i64) {
    let mut admin = PgConnection::connect(base).await.unwrap();
    let names: Vec<String> =
        sqlx::query_scalar("SELECT datname FROM pg_database WHERE datname ~ '^t_[0-9]+_[0-9]+$'")
            .fetch_all(&mut admin)
            .await
            .unwrap();
    let ten_minutes = 10 * 60 * 1_000_000;
    for name in names {
        let created = name.split('_').nth(1).and_then(|part| part.parse::<i64>().ok());
        if created.is_some_and(|created| now - created > ten_minutes) {
            // Another test process may be dropping the same one.
            let _ = sqlx::query(AssertSqlSafe(format!("DROP DATABASE IF EXISTS {name}")))
                .execute(&mut admin)
                .await;
        }
    }
}

pub async fn app_with(redis_url: &str) -> App {
    build(redis_url, None).await
}

pub async fn build(redis_url: &str, personal: Option<Personal>) -> App {
    let pool = new_database().await;
    let hub = Arc::new(Hub::new());
    let shutdown = CancellationToken::new();
    let watchlist = Arc::new(Watchlist::load(&pool).await.unwrap());
    let cache = Cache::new(redis_url).unwrap();
    let state =
        AppState::new(hub.clone(), pool.clone(), cache, watchlist, shutdown.clone(), personal);
    let router = api::router(state, Some("http://localhost:5173"), false)
        .unwrap()
        .layer(MockConnectInfo(SocketAddr::from(([10, 0, 0, 1], 1234))));
    App { router, pool, hub, shutdown }
}

pub async fn get(app: &App, path: &str) -> (StatusCode, Value) {
    let request = Request::get(path).body(Body::empty()).unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

pub fn candle(open_time: DateTime<Utc>, open: i64, close: i64) -> Candle {
    Candle {
        open_time,
        open: open.into(),
        high: (open.max(close) + 5).into(),
        low: (open.min(close) - 5).into(),
        close: close.into(),
        volume: 10.into(),
    }
}

pub fn quote(symbol: &str, price: i64) -> Quote {
    let now = Utc::now();
    Quote {
        symbol: symbol.into(),
        market: Market::Crypto,
        price: price.into(),
        change: None,
        change_pct: None,
        change_basis: ChangeBasis::Rolling24h,
        day_high: None,
        day_low: None,
        volume: None,
        converted: None,
        source: Source::Binance,
        price_basis: PriceBasis::Spot,
        delayed: false,
        as_of: now,
        received_at: now,
    }
}

pub const ORIGIN: &str = "http://127.0.0.1:8088";

/// An app with personal features on and Telegram not set up.
pub async fn personal_app() -> App {
    let client = reqwest::Client::new();
    let personal = Personal { web_origins: vec![ORIGIN.into()], telegram: None, client };
    build(NO_REDIS, Some(personal)).await
}

pub async fn call(
    app: &App,
    method: &str,
    path: &str,
    origin: &str,
    body: &str,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "127.0.0.1:8088")
        .header("origin", origin)
        .header("content-type", "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}
