//! End-to-end tests of price alerts against real Postgres.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use common::{App, NO_REDIS, app_with, build, get, quote};
use http_body_util::BodyExt;
use market_tracer::{
    api::personal::Personal,
    providers::ProviderError,
    services::alerts,
    storage::{alerts as alert_store, database},
};
use serde_json::Value;
use tower::ServiceExt;

const ORIGIN: &str = "http://127.0.0.1:8088";

async fn personal_app() -> App {
    let personal = Personal { web_origins: vec![ORIGIN.into()], telegram: None };
    build(NO_REDIS, Some(personal)).await
}

async fn call(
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

#[tokio::test]
async fn alerts_do_not_exist_unless_switched_on() {
    let app = app_with(NO_REDIS).await;
    assert_eq!(call(&app, "GET", "/api/v1/alerts", ORIGIN, "").await.0, StatusCode::NOT_FOUND);
    assert_eq!(get(&app, "/api/v1/features").await.1["personal"], false);
}

#[tokio::test]
async fn alerts_can_be_created_paused_and_deleted() {
    let app = personal_app().await;
    let body = r#"{"symbol":"BTC","condition":"above","target":"50000","note":" Sell some "}"#;
    let (status, alert) = call(&app, "POST", "/api/v1/alerts", ORIGIN, body).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(alert["note"], "Sell some");
    assert!(alert["disarmed_at"].is_null());
    let path = format!("/api/v1/alerts/{}", alert["id"]);

    let paused = call(&app, "PATCH", &path, ORIGIN, r#"{"paused":true}"#).await;
    assert_eq!(paused.0, StatusCode::NO_CONTENT);
    let (_, list) = call(&app, "GET", "/api/v1/alerts", ORIGIN, "").await;
    assert_eq!(list["alerts"][0]["paused"], true);
    assert_eq!(list["telegram"], false);
    assert_eq!(call(&app, "DELETE", &path, ORIGIN, "").await.0, StatusCode::NO_CONTENT);
    assert_eq!(call(&app, "DELETE", &path, ORIGIN, "").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn alerts_reject_other_websites_and_bad_input() {
    let app = personal_app().await;
    let good = r#"{"symbol":"BTC","condition":"above","target":"1"}"#;
    let foreign = call(&app, "POST", "/api/v1/alerts", "https://evil.example", good).await;
    assert_eq!(foreign.0, StatusCode::FORBIDDEN);
    for (body, expected) in [
        (r#"{"symbol":"NOPE","condition":"above","target":"1"}"#, StatusCode::NOT_FOUND),
        (r#"{"symbol":"BTC","condition":"above","target":"0"}"#, StatusCode::BAD_REQUEST),
        (r#"{"symbol":"BTC","condition":"above","target":"-5"}"#, StatusCode::BAD_REQUEST),
        (r#"{"symbol":"BTC","condition":"move","target":"101"}"#, StatusCode::BAD_REQUEST),
        (r#"{"symbol":"BTC","condition":"near","target":"1"}"#, StatusCode::BAD_REQUEST),
        (
            r#"{"symbol":"BTC","condition":"above","target":"1","note":"a\nb"}"#,
            StatusCode::BAD_REQUEST,
        ),
        ("not json", StatusCode::BAD_REQUEST),
    ] {
        assert_eq!(call(&app, "POST", "/api/v1/alerts", ORIGIN, body).await.0, expected, "{body}");
    }
    for _ in 0..alert_store::MAX_ALERTS {
        assert_eq!(call(&app, "POST", "/api/v1/alerts", ORIGIN, good).await.0, StatusCode::CREATED);
    }
    assert_eq!(call(&app, "POST", "/api/v1/alerts", ORIGIN, good).await.0, StatusCode::CONFLICT);
}

/// Publishes a price and checks alerts the way the background job does.
async fn tick(app: &App, price: i64) {
    app.hub.publish(quote("BTC", price));
    let items = database::active_instruments(&app.pool).await.unwrap();
    for view in app.hub.snapshot() {
        alerts::check(&app.pool, &view, &items, true).await.unwrap();
    }
}

async fn event_count(app: &App) -> usize {
    alert_store::recent_events(&app.pool).await.unwrap().len()
}

#[tokio::test]
async fn an_alert_fires_once_and_again_after_a_retreat() {
    let app = personal_app().await;
    let body = r#"{"symbol":"BTC","condition":"above","target":"1000"}"#;
    call(&app, "POST", "/api/v1/alerts", ORIGIN, body).await;
    // The state lives in the database, so this also covers a restart.
    for (price, expected) in
        [(999, 0), (1000, 1), (1010, 1), (999, 1), (1001, 1), (990, 1), (1000, 2)]
    {
        tick(&app, price).await;
        assert_eq!(event_count(&app).await, expected, "at {price}");
    }
}

#[tokio::test]
async fn an_alert_that_is_already_true_waits_for_a_new_crossing() {
    let app = personal_app().await;
    app.hub.publish(quote("BTC", 1500));
    let body = r#"{"symbol":"BTC","condition":"above","target":"1000"}"#;
    let (_, alert) = call(&app, "POST", "/api/v1/alerts", ORIGIN, body).await;
    assert!(alert["disarmed_at"].is_string());
    tick(&app, 1501).await;
    assert_eq!(event_count(&app).await, 0);
    tick(&app, 900).await;
    tick(&app, 1100).await;
    assert_eq!(event_count(&app).await, 1);
}

#[tokio::test]
async fn failed_deliveries_are_retried_and_wrong_settings_are_not() {
    let app = personal_app().await;
    let body = r#"{"symbol":"BTC","condition":"above","target":"1000"}"#;
    call(&app, "POST", "/api/v1/alerts", ORIGIN, body).await;
    tick(&app, 1000).await;
    let state = async || alert_store::recent_events(&app.pool).await.unwrap()[0].delivery.clone();
    let make_due = async || {
        sqlx::query("UPDATE alert_events SET next_attempt_at = now()")
            .execute(&app.pool)
            .await
            .unwrap();
    };

    alerts::deliver_due(&app.pool, async |_| Err(ProviderError::Status(502))).await.unwrap();
    assert_eq!(state().await, "pending");
    assert!(alert_store::due(&app.pool).await.unwrap().is_empty(), "waits before retrying");
    make_due().await;
    alerts::deliver_due(&app.pool, async |text: String| {
        assert!(text.starts_with("Bitcoin (BTC) rose to 1,000.00 USDT"), "{text}");
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(state().await, "sent");

    tick(&app, 900).await;
    tick(&app, 1000).await;
    alerts::deliver_due(&app.pool, async |_| Err(ProviderError::Status(401))).await.unwrap();
    assert_eq!(state().await, "failed");
}
