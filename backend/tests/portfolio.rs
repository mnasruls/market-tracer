//! End-to-end tests of the portfolio against real Postgres.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use common::{App, NO_REDIS, ORIGIN, app_with, call, personal_app, quote};
use http_body_util::BodyExt;
use market_tracer::domain::{market::Market, quote::Converted};
use serde_json::{Value, json};
use tower::ServiceExt;

const PATH: &str = "/api/v1/portfolio";
const TRADES: &str = "/api/v1/portfolio/transactions";
const IMPORT: &str = "/api/v1/portfolio/import";

fn bank(side: &str, quantity: &str, day: &str) -> String {
    json!({ "symbol": "BBRI", "side": side, "quantity": quantity, "price": "3000",
            "currency": "IDR", "traded_on": day })
    .to_string()
}

async fn post(app: &App, body: &str) -> (StatusCode, Value) {
    call(app, "POST", TRADES, ORIGIN, body).await
}

async fn show(app: &App) -> Value {
    let (status, body) = call(app, "GET", PATH, ORIGIN, "").await;
    assert_eq!(status, StatusCode::OK);
    body
}

async fn export(app: &App) -> String {
    let request = Request::get("/api/v1/portfolio/export")
        .header("host", "127.0.0.1:8088")
        .body(Body::empty())
        .unwrap();
    let response = app.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.headers()["cache-control"], "no-store");
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    String::from_utf8(bytes.to_vec()).unwrap()
}

fn publish_gold(app: &App) {
    let mut gold = quote("XAU", 3600);
    gold.market = Market::Gold;
    gold.converted = Some(Converted {
        price: 2_000_000.into(),
        currency: "IDR".into(),
        unit: "gram".into(),
        rate: 18_000.into(),
    });
    app.hub.publish(gold);
}

#[tokio::test]
async fn portfolio_is_off_by_default_and_refuses_other_websites() {
    let app = app_with(NO_REDIS).await;
    assert_eq!(call(&app, "GET", PATH, ORIGIN, "").await.0, StatusCode::NOT_FOUND);
    assert_eq!(call(&app, "POST", IMPORT, ORIGIN, "").await.0, StatusCode::NOT_FOUND);

    let app = personal_app().await;
    let evil = "https://evil.example";
    for (method, path) in [("GET", PATH), ("POST", TRADES), ("POST", IMPORT)] {
        let body = bank("buy", "100", "2026-01-05");
        assert_eq!(call(&app, method, path, evil, &body).await.0, StatusCode::FORBIDDEN, "{path}");
    }
}

#[tokio::test]
async fn values_holdings_in_rupiah_at_the_current_rate() {
    let app = personal_app().await;
    assert_eq!(post(&app, &bank("buy", "100", "2026-01-05")).await.0, StatusCode::CREATED);
    let bitcoin = r#"{"symbol":"BTC","side":"buy","quantity":"0.5","price":"50000",
        "currency":"USDT","fee":"10","usd_idr":"16000","traded_on":"2026-01-05"}"#;
    assert_eq!(post(&app, bitcoin).await.0, StatusCode::CREATED);
    app.hub.publish(quote("BTC", 60_000));

    let body = show(&app).await;
    assert_eq!(body["totals"]["unpriced"], json!(["BBRI", "BTC"]), "no exchange rate yet");
    publish_gold(&app);
    let body = show(&app).await;
    assert_eq!(body["rate"]["usd_idr"], "18000");
    assert_eq!(body["totals"]["unpriced"], json!(["BBRI"]));
    let bitcoin = &body["holdings"][0];
    assert_eq!(bitcoin["symbol"], "BTC");
    assert_eq!(bitcoin["cost"], "400160000");
    assert_eq!(bitcoin["valuation"]["value"], "540000000");
    assert_eq!(body["transactions"][0]["amount"], "25010");
}

#[tokio::test]
async fn keeps_sales_within_what_was_held() {
    let app = personal_app().await;
    post(&app, &bank("buy", "100", "2026-01-05")).await;
    assert_eq!(post(&app, &bank("sell", "60", "2026-02-05")).await.0, StatusCode::CREATED);
    let (status, body) = post(&app, &bank("sell", "41", "2026-03-05")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("BBRI"));

    let rows = show(&app).await["transactions"].clone();
    let (sale, purchase) = (&rows[0]["id"], &rows[1]["id"]);
    let delete =
        async |id: &Value| call(&app, "DELETE", &format!("{TRADES}/{id}"), ORIGIN, "").await.0;
    assert_eq!(delete(purchase).await, StatusCode::BAD_REQUEST, "the sale needs it");
    assert_eq!(delete(sale).await, StatusCode::NO_CONTENT);
    assert_eq!(delete(purchase).await, StatusCode::NO_CONTENT);
    assert_eq!(delete(purchase).await, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn simultaneous_sales_cannot_use_the_same_shares() {
    let app = personal_app().await;
    post(&app, &bank("buy", "100", "2026-01-05")).await;
    let sale = bank("sell", "100", "2026-02-05");
    let (first, second) = tokio::join!(post(&app, &sale), post(&app, &sale));
    let mut statuses = [first.0, second.0];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::CREATED, StatusCode::BAD_REQUEST]);
}

#[tokio::test]
async fn an_export_restores_the_same_holdings() {
    let app = personal_app().await;
    // Two identical purchases are both real.
    for body in [
        bank("buy", "100", "2026-01-05"),
        bank("buy", "100", "2026-01-05"),
        bank("sell", "50", "2026-02-05"),
    ] {
        assert_eq!(post(&app, &body).await.0, StatusCode::CREATED);
    }
    let file = export(&app).await;
    let restored = personal_app().await;
    let (status, result) = call(&restored, "POST", IMPORT, ORIGIN, &file).await;
    assert_eq!((status, &result["added"]), (StatusCode::OK, &json!(3)));
    assert_eq!(show(&restored).await["holdings"], show(&app).await["holdings"]);
    assert_eq!(export(&restored).await, file);

    let (_, again) = call(&restored, "POST", IMPORT, ORIGIN, &file).await;
    assert_eq!(again, json!({ "added": 0, "already_recorded": 3 }));
}

#[tokio::test]
async fn a_bad_import_changes_nothing() {
    let app = personal_app().await;
    let header = "date,symbol,side,quantity,price,currency,fee,usd_idr";
    let good = "2026-01-05,BBRI,buy,100,3000,IDR,0,";
    for (row, problem) in [
        ("2026-01-05,NOPE,buy,100,3000,IDR,0,", "line 3: unknown symbol"),
        ("2026-01-05,BTC,buy,1,50000,USDT,0,", "line 3: the USD/IDR rate is missing"),
        ("2026-01-05,BBRI,sell,101,3000,IDR,0,", "more BBRI would be sold"),
    ] {
        let file = format!("{header}\n{good}\n{row}\n");
        let (status, body) = call(&app, "POST", IMPORT, ORIGIN, &file).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(body["error"].as_str().unwrap().starts_with(problem), "{body}");
    }
    assert_eq!(show(&app).await["transactions"], json!([]));

    // Larger than ordinary requests may be, but still limited.
    let rows = format!("{good}\n").repeat(1500);
    let (status, body) = call(&app, "POST", IMPORT, ORIGIN, &format!("{header}\n{rows}")).await;
    assert_eq!((status, &body["added"]), (StatusCode::OK, &json!(1500)));
    let (status, _) = call(&app, "POST", IMPORT, ORIGIN, &format!("{header}\n{rows}{rows}")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let huge = "x".repeat(300_000);
    let status = call(&app, "POST", IMPORT, ORIGIN, &huge).await.0;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(post(&app, &huge).await.0, StatusCode::BAD_REQUEST);
}
