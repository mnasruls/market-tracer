//! End-to-end tests of the HTTP API against real Postgres and Redis.
//! Start both with `docker compose -f docker-compose.dev.yml up -d --wait`.
//!
//! Uses `TEST_DATABASE_URL`, never `DATABASE_URL`, so a development database
//! cannot be touched by accident. Every test gets its own new database.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    env,
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    extract::connect_info::MockConnectInfo,
    http::{Request, StatusCode},
};
use chrono::{DateTime, TimeDelta, Utc};
use http_body_util::BodyExt;
use market_tracer::{
    api::{self, AppState},
    domain::{
        candle::{Candle, Interval, Range},
        market::Market,
        news::Article,
        quote::{ChangeBasis, PriceBasis, Quote, Source},
    },
    services::hub::Hub,
    storage::{cache::Cache, database, news},
};
use serde_json::Value;
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool};
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;

/// Nothing listens here, which also proves the app works without Redis.
const NO_REDIS: &str = "redis://127.0.0.1:1";

struct App {
    router: Router,
    pool: PgPool,
    hub: Arc<Hub>,
    shutdown: CancellationToken,
}

async fn new_database() -> PgPool {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let base = env::var("TEST_DATABASE_URL")
        .unwrap_or_else(|_| "postgres://test:test@127.0.0.1:55432/market_tracer_test".into());
    let stamp = Utc::now().timestamp_micros();
    let name = format!("t_{stamp}_{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let mut admin = PgConnection::connect(&base).await.expect("test Postgres is not running");
    sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&mut admin)
        .await
        .unwrap();
    let (server, _) = base.rsplit_once('/').unwrap();
    let pool = database::connect(&format!("{server}/{name}")).await.unwrap();
    database::migrate(&pool).await.unwrap();
    pool
}

async fn app_with(redis_url: &str) -> App {
    let pool = new_database().await;
    let hub = Arc::new(Hub::new());
    let shutdown = CancellationToken::new();
    let instruments = database::active_instruments(&pool).await.unwrap();
    let cache = Cache::new(redis_url).unwrap();
    let state = AppState::new(hub.clone(), pool.clone(), cache, instruments, shutdown.clone());
    let router = api::router(state, Some("http://localhost:5173"), false)
        .unwrap()
        .layer(MockConnectInfo(SocketAddr::from(([10, 0, 0, 1], 1234))));
    App { router, pool, hub, shutdown }
}

async fn get(app: &App, path: &str) -> (StatusCode, Value) {
    let request = Request::get(path).body(Body::empty()).unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

fn candle(open_time: DateTime<Utc>, open: i64, close: i64) -> Candle {
    Candle {
        open_time,
        open: open.into(),
        high: (open.max(close) + 5).into(),
        low: (open.min(close) - 5).into(),
        close: close.into(),
        volume: 10.into(),
    }
}

fn quote(symbol: &str, price: i64) -> Quote {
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

#[tokio::test]
async fn lists_the_ten_seeded_instruments_without_provider_details() {
    let app = app_with(NO_REDIS).await;
    let (status, body) = get(&app, "/api/v1/instruments").await;
    assert_eq!(status, StatusCode::OK);
    let symbols: Vec<&str> =
        body.as_array().unwrap().iter().map(|item| item["symbol"].as_str().unwrap()).collect();
    assert_eq!(
        symbols,
        ["BBRI", "BBCA", "BBNI", "BMRI", "NVDA", "BTC", "ETH", "SOL", "HYPE", "XAU"]
    );
    assert!(body[0].get("quote_symbol").is_none());
}

#[tokio::test]
async fn upserting_candles_twice_replaces_them() {
    let app = app_with(NO_REDIS).await;
    let start: DateTime<Utc> = "2026-12-26T00:00:00Z".parse().unwrap();
    let save = |close| {
        let candles = [candle(start, 100, close)];
        let pool = app.pool.clone();
        async move {
            database::upsert_candles(&pool, "BTC", Interval::FiveMinutes, "binance", &candles)
                .await
                .unwrap()
        }
    };
    save(101).await;
    save(107).await;
    let rows = database::candles(&app.pool, "BTC", Market::Crypto, Range::Day).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].close, 107.into());
}

#[tokio::test]
async fn week_range_resamples_into_half_hours() {
    let app = app_with(NO_REDIS).await;
    let start: DateTime<Utc> = "2026-12-26T00:00:00Z".parse().unwrap();
    let candles: Vec<Candle> = (0..12)
        .map(|index| candle(start + TimeDelta::minutes(5 * index), 100 + index, 101 + index))
        .collect();
    database::upsert_candles(&app.pool, "BTC", Interval::FiveMinutes, "binance", &candles)
        .await
        .unwrap();
    let (status, body) = get(&app, "/api/v1/instruments/BTC/candles?range=1w").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["interval_seconds"], 1800);
    let bins = body["candles"].as_array().unwrap();
    assert_eq!(bins.len(), 2);
    assert_eq!(bins[0]["open"], "100");
    assert_eq!(bins[0]["close"], "106");
    assert_eq!(bins[0]["high"], "111");
    assert_eq!(bins[0]["low"], "95");
    assert_eq!(bins[0]["volume"], "60");
    assert_eq!(bins[1]["time"], start.timestamp() + 1800);
}

#[tokio::test]
async fn stock_day_chart_shows_only_the_latest_session() {
    let app = app_with(NO_REDIS).await;
    let yesterday_close: DateTime<Utc> = "2026-12-28T08:55:00Z".parse().unwrap();
    let today_open: DateTime<Utc> = "2026-12-29T02:00:00Z".parse().unwrap();
    let candles = [candle(yesterday_close, 100, 101), candle(today_open, 102, 103)];
    database::upsert_candles(&app.pool, "BBRI", Interval::FiveMinutes, "yahoo", &candles)
        .await
        .unwrap();
    let rows = database::candles(&app.pool, "BBRI", Market::Idx, Range::Day).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].open_time, today_open);
}

#[tokio::test]
async fn pruning_removes_only_old_intraday_candles() {
    let app = app_with(NO_REDIS).await;
    let old: DateTime<Utc> = "2026-01-01T00:00:00Z".parse().unwrap();
    let recent = old + TimeDelta::days(60);
    for interval in [Interval::FiveMinutes, Interval::Day] {
        let candles = [candle(old, 100, 101), candle(recent, 100, 101)];
        database::upsert_candles(&app.pool, "BTC", interval, "binance", &candles).await.unwrap();
    }
    let cutoff = old + TimeDelta::days(30);
    assert_eq!(database::prune_intraday(&app.pool, cutoff).await.unwrap(), 1);
}

#[tokio::test]
async fn rejects_unknown_symbols_ranges_and_paths() {
    let app = app_with(NO_REDIS).await;
    for (path, expected) in [
        ("/api/v1/instruments/NOPE/candles?range=1d", StatusCode::NOT_FOUND),
        ("/api/v1/instruments/BTC'--/candles?range=1d", StatusCode::NOT_FOUND),
        ("/api/v1/instruments/BTC/candles?range=99y", StatusCode::BAD_REQUEST),
        ("/api/v1/instruments/BTC/candles", StatusCode::BAD_REQUEST),
        ("/api/v1/nothing", StatusCode::NOT_FOUND),
    ] {
        let (status, body) = get(&app, path).await;
        assert_eq!(status, expected, "{path}");
        assert!(body["error"].is_string(), "{path}");
    }
}

#[tokio::test]
async fn limits_requests_per_client() {
    let app = app_with(NO_REDIS).await;
    for _ in 0..120 {
        assert_eq!(get(&app, "/api/v1/quotes").await.0, StatusCode::OK);
    }
    assert_eq!(get(&app, "/api/v1/quotes").await.0, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(get(&app, "/health/live").await.0, StatusCode::OK);
}

#[tokio::test]
async fn stream_sends_a_snapshot_then_updates_and_ends_on_shutdown() {
    let app = app_with(NO_REDIS).await;
    app.hub.publish(quote("BTC", 100));
    let request = Request::get("/api/v1/stream").body(Body::empty()).unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.headers()["content-type"], "text/event-stream");
    let mut body = response.into_body();
    let mut next = async || {
        let frame = timeout(Duration::from_secs(5), body.frame()).await.expect("no event in time");
        frame.map(|frame| String::from_utf8(frame.unwrap().into_data().unwrap().to_vec()).unwrap())
    };

    let first = next().await.unwrap();
    assert!(first.contains("event: snapshot") && first.contains("\"price\":\"100\""), "{first}");
    app.hub.publish(quote("BTC", 105));
    let second = next().await.unwrap();
    assert!(second.contains("event: quote") && second.contains("\"price\":\"105\""), "{second}");
    app.shutdown.cancel();
    assert!(next().await.is_none());
}

#[tokio::test]
async fn is_ready_without_redis() {
    let app = app_with(NO_REDIS).await;
    let (status, body) = get(&app, "/health/ready").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["postgres"], true);
    assert_eq!(body["redis"], false);
}

#[tokio::test]
async fn serves_repeated_chart_requests_from_redis() {
    let url = env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379/15".into());
    let mut redis = redis::Client::open(url.as_str())
        .unwrap()
        .get_multiplexed_async_connection()
        .await
        .unwrap();
    let _: () = redis::cmd("DEL").arg("candles:ETH:1d").query_async(&mut redis).await.unwrap();

    let app = app_with(&url).await;
    let path = "/api/v1/instruments/ETH/candles?range=1d";
    let (_, empty) = get(&app, path).await;
    assert_eq!(empty["candles"].as_array().unwrap().len(), 0);

    // An empty chart must not have been cached.
    let candles = [candle(Utc::now(), 100, 101)];
    database::upsert_candles(&app.pool, "ETH", Interval::FiveMinutes, "binance", &candles)
        .await
        .unwrap();
    let (_, filled) = get(&app, path).await;
    assert_eq!(filled["candles"].as_array().unwrap().len(), 1);

    sqlx::query("DELETE FROM candles").execute(&app.pool).await.unwrap();
    assert_eq!(get(&app, path).await.1, filled);
}

#[tokio::test]
async fn quotes_survive_a_round_trip_through_redis() {
    let url = env::var("TEST_REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:56379/15".into());
    let cache = Cache::new(&url).unwrap();
    let original = quote("HYPE", 69);
    cache.save_quote(&original).await;
    assert_eq!(cache.load_quote("HYPE").await, Some(original));
}

#[tokio::test]
async fn outlook_needs_history_then_reports_a_lean() {
    let app = app_with(NO_REDIS).await;
    let path = "/api/v1/instruments/BTC/outlook";
    let (status, body) = get(&app, path).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["outlook"].is_null());

    let start = Utc::now() - TimeDelta::days(300);
    let candles: Vec<Candle> = (0..300)
        .map(|day| candle(start + TimeDelta::days(day), 1000 + day * 2, 1000 + day * 2 + day % 3))
        .collect();
    database::upsert_candles(&app.pool, "BTC", Interval::Day, "binance", &candles).await.unwrap();
    let (_, body) = get(&app, path).await;
    assert_eq!(body["outlook"]["lean"], "up", "{body}");
    assert!(body["outlook"]["range_low"].is_string());
    assert_eq!(get(&app, "/api/v1/instruments/NOPE/outlook").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn news_merges_one_story_across_assets_and_filters() {
    let app = app_with(NO_REDIS).await;
    let article = |title: &str, minutes: i64| Article {
        title: title.into(),
        url: "https://news.example/story".into(),
        publisher: "Example".into(),
        published_at: Utc::now() - TimeDelta::minutes(minutes),
    };
    let shared = article("Saham BBRI dan BMRI bagi dividen", 5);
    assert!(news::save(&app.pool, "BBRI", &shared, &["earnings"]).await.unwrap());
    assert!(news::save(&app.pool, "BMRI", &shared, &["earnings"]).await.unwrap());
    assert!(!news::save(&app.pool, "BBRI", &shared, &["earnings"]).await.unwrap(), "duplicate");
    let quantum = article("Bitcoin and the quantum threat", 1);
    news::save(&app.pool, "BTC", &quantum, &["security"]).await.unwrap();

    let (_, all) = get(&app, "/api/v1/news").await;
    assert_eq!(all.as_array().unwrap().len(), 2);
    assert_eq!(all[0]["topics"][0], "security", "newest first");
    assert_eq!(all[1]["symbols"], serde_json::json!(["BBRI", "BMRI"]));
    let (_, one) = get(&app, "/api/v1/news?symbol=BTC").await;
    assert_eq!(one.as_array().unwrap().len(), 1);
    let (_, class) = get(&app, "/api/v1/news?asset_class=id_bank").await;
    assert_eq!(class.as_array().unwrap().len(), 1);
    assert_eq!(get(&app, "/api/v1/news?symbol=x'--").await.0, StatusCode::NOT_FOUND);

    let cutoff = Utc::now() - TimeDelta::minutes(3);
    assert_eq!(news::prune(&app.pool, cutoff).await.unwrap(), 2);
}
