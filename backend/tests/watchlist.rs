//! End-to-end tests of changing the watchlist against real Postgres. Looking
//! assets up at the sources is covered by unit tests with recorded replies.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::StatusCode;
use chrono::{TimeDelta, Utc};
use common::{App, NO_REDIS, ORIGIN, app_with, call, get, personal_app, quote};
use market_tracer::{
    domain::{
        event::{Event, Kind, jakarta_date},
        instrument::Instrument,
        listing::Listing,
    },
    services::watchlist::Watchlist,
    storage::{
        events::{Origin, sync},
        watchlist::{Added, MAX_ASSETS, Removed, add, remove},
    },
};
use serde_json::json;

fn stock(id: &str, exchange: &str, name: &str) -> Instrument {
    let listing = Listing {
        id: id.into(),
        exchange: exchange.into(),
        kind: "EQUITY".into(),
        long_name: Some(name.into()),
        short_name: None,
    };
    let ticker = listing.ticker(|_| false).unwrap();
    listing.instrument(&ticker, 0).unwrap()
}

fn telkom() -> Instrument {
    stock("TLKM.JK", "JKT", "PT Telkom Indonesia (Persero) Tbk")
}

async fn delete(app: &App, symbol: &str) -> StatusCode {
    call(app, "DELETE", &format!("/api/v1/watchlist/{symbol}"), ORIGIN, "").await.0
}

async fn symbols(app: &App) -> Vec<String> {
    let (_, body) = call(app, "GET", "/api/v1/instruments", ORIGIN, "").await;
    let items = body.as_array().unwrap();
    items.iter().map(|item| item["symbol"].as_str().unwrap().to_owned()).collect()
}

#[tokio::test]
async fn an_added_asset_appears_everywhere_without_a_restart() {
    let app = personal_app().await;
    let watchlist = Watchlist::load(&app.pool).await.unwrap();
    let mut changes = watchlist.subscribe();
    assert_eq!(add(&app.pool, &telkom()).await.unwrap(), Added::Yes("TLKM".into()));
    assert_eq!(add(&app.pool, &telkom()).await.unwrap(), Added::AlreadyListed);
    assert!(!watchlist.contains("TLKM"));
    watchlist.reload(&app.pool).await.unwrap();
    assert!(watchlist.contains("TLKM"));
    changes.changed().await.unwrap();
    assert_eq!(changes.borrow().last().unwrap().symbol, "TLKM", "listed last");
    assert_eq!(changes.borrow().last().unwrap().asset_class, "id_stock");
}

#[tokio::test]
async fn a_ticker_used_twice_gets_a_suffix() {
    let app = personal_app().await;
    let sol = stock("SOL", "NYQ", "Emeren Group Ltd");
    assert_eq!(add(&app.pool, &sol).await.unwrap(), Added::Yes("SOL-US".into()));
    let berkshire = stock("BRK-B", "NYQ", "Berkshire Hathaway Inc.");
    assert_eq!(add(&app.pool, &berkshire).await.unwrap(), Added::Yes("BRK-B".into()));
}

#[tokio::test]
async fn removing_hides_an_asset_until_it_returns() {
    let app = personal_app().await;
    app.hub.publish(quote("SOL", 100));
    let alert = json!({ "symbol": "SOL", "condition": "above", "target": "200" }).to_string();
    assert_eq!(call(&app, "POST", "/api/v1/alerts", ORIGIN, &alert).await.0, StatusCode::CREATED);
    let soon = jakarta_date(Utc::now()) + TimeDelta::days(9);
    let earnings = Event {
        kind: Kind::Earnings,
        symbol: Some("NVDA".into()),
        date: soon,
        amount: None,
        confirmed: true,
        source: "Test".into(),
        url: None,
    };
    sync(&app.pool, Origin::File, &[earnings], soon).await.unwrap();

    assert_eq!(delete(&app, "SOL").await, StatusCode::NO_CONTENT);
    assert_eq!(delete(&app, "NVDA").await, StatusCode::NO_CONTENT);
    assert_eq!(delete(&app, "SOL").await, StatusCode::NOT_FOUND);
    assert_eq!(symbols(&app).await.len(), 8);
    assert!(app.hub.get("SOL").is_none());
    let (_, alerts) = call(&app, "GET", "/api/v1/alerts", ORIGIN, "").await;
    assert_eq!(alerts["alerts"], json!([]));
    let (_, calendar) = call(&app, "GET", "/api/v1/events", ORIGIN, "").await;
    assert_eq!(calendar["upcoming"], json!([]), "no earnings of a removed asset");
    let path = "/api/v1/instruments/SOL/candles?range=1d";
    assert_eq!(call(&app, "GET", path, ORIGIN, "").await.0, StatusCode::NOT_FOUND);

    let nvidia = stock("NVDA", "NMS", "Renamed Inc.");
    assert_eq!(add(&app.pool, &nvidia).await.unwrap(), Added::Yes("NVDA".into()));
    let restored = Watchlist::load(&app.pool).await.unwrap().current();
    let nvidia = restored.iter().find(|item| item.symbol == "NVDA").unwrap();
    assert_eq!(nvidia.name, "Nvidia", "keeps its settings");
}

#[tokio::test]
async fn gold_and_assets_with_transactions_stay() {
    let app = personal_app().await;
    assert_eq!(delete(&app, "XAU").await, StatusCode::CONFLICT);
    let trade = json!({
        "symbol": "BBRI", "side": "buy", "quantity": "100", "price": "3000",
        "currency": "IDR", "fee": "0", "usd_idr": null, "traded_on": "2026-12-01",
    });
    let path = "/api/v1/portfolio/transactions";
    let created = call(&app, "POST", path, ORIGIN, &trade.to_string()).await;
    assert_eq!(created.0, StatusCode::CREATED, "{}", created.1);
    assert_eq!(delete(&app, "BBRI").await, StatusCode::CONFLICT);
    assert_eq!(remove(&app.pool, "BBRI").await.unwrap(), Removed::HasTrades);
    assert_eq!(symbols(&app).await.len(), 10);
}

#[tokio::test]
async fn the_list_has_a_limit() {
    let app = personal_app().await;
    for index in 10..MAX_ASSETS {
        let item = stock(&format!("T{index}.JK"), "JKT", "Test");
        assert!(matches!(add(&app.pool, &item).await.unwrap(), Added::Yes(_)));
    }
    assert_eq!(add(&app.pool, &telkom()).await.unwrap(), Added::Full);
}

#[tokio::test]
async fn refuses_bad_input_before_calling_any_source() {
    let app = personal_app().await;
    let post = async |body: &str| call(&app, "POST", "/api/v1/watchlist", ORIGIN, body).await.0;
    assert_eq!(post("{}").await, StatusCode::BAD_REQUEST);
    for listing in ["../../v1/x", "AAPL?x=1", "GC=F", "aapl", ""] {
        let body = json!({ "listing": listing }).to_string();
        assert_eq!(post(&body).await, StatusCode::NOT_FOUND, "{listing}");
    }
    for query in ["", "?q=", "?q=%20", "?q=a%22b", "?q=a/b", &format!("?q={}", "a".repeat(41))] {
        let path = format!("/api/v1/watchlist/search{query}");
        let status = call(&app, "GET", &path, ORIGIN, "").await.0;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
    }
}

#[tokio::test]
async fn is_personal_and_has_a_lower_rate_limit() {
    let public = app_with(NO_REDIS).await;
    assert_eq!(get(&public, "/api/v1/watchlist/search?q=a").await.0, StatusCode::NOT_FOUND);
    let app = personal_app().await;
    let foreign = "https://evil.example";
    let removed = call(&app, "DELETE", "/api/v1/watchlist/SOL", foreign, "").await;
    assert_eq!(removed.0, StatusCode::FORBIDDEN);
    let search = async || call(&app, "GET", "/api/v1/watchlist/search?q=", ORIGIN, "").await.0;
    for _ in 0..20 {
        assert_eq!(search().await, StatusCode::BAD_REQUEST);
    }
    assert_eq!(search().await, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(delete(&app, "SOL").await, StatusCode::NO_CONTENT, "not counted together");
}
