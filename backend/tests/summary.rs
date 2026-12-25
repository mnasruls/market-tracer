//! The daily summary, against a real Postgres and a mock of the AI service.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use anthropic::{
    ErrorType,
    transport::mock::MockHttpClient,
    types::messages::{Message, StopReason},
};
use axum::http::StatusCode;
use chrono::{DateTime, TimeDelta, Utc};
use common::{App, NO_REDIS, app_with, candle, get};
use market_tracer::{
    domain::{candle::Interval, event::jakarta_date, news::Article},
    providers::claude::Claude,
    services::summary::{Outcome, write_due},
    storage::{database, news},
};
use rust_decimal::Decimal;
use serde_json::{Value, json};

const LIMIT: Decimal = Decimal::from_parts(5, 0, 0, false, 0);

/// 08:00 today in Jakarta.
fn morning() -> DateTime<Utc> {
    jakarta_date(Utc::now()).and_hms_opt(1, 0, 0).unwrap().and_utc()
}

/// Bitcoin fell from 200 to 150 yesterday, with one headline about it.
async fn app() -> App {
    let app = app_with(NO_REDIS).await;
    let midnight = morning().date_naive().and_hms_opt(0, 0, 0).unwrap().and_utc();
    let day = |ago, close| candle(midnight - TimeDelta::days(ago), 200, close);
    database::upsert_candles(
        &app.pool,
        "BTC",
        Interval::Day,
        "test",
        &[day(2, 200), day(1, 150), day(0, 999)],
    )
    .await
    .unwrap();
    let article = Article {
        title: "Bitcoin funds see outflows".into(),
        url: "https://news.example/1".into(),
        publisher: "Example".into(),
        published_at: morning() - TimeDelta::hours(5),
    };
    news::save(&app.pool, "BTC", &article, &["flows"]).await.unwrap();
    app
}

fn reply(note: &str) -> Message {
    let text = |text: &str| json!({ "text": text, "sources": ["h1"] });
    let body = json!({
        "overview": text(note),
        "assets": [{ "symbol": "BTC", "text": note, "sources": ["h1"] }],
        "coming_up": null,
    });
    let mut message = Message::mock(body.to_string());
    message.usage.input_tokens = 5_000;
    message.usage.output_tokens = 2_000;
    message
}

async fn write(app: &App, api: &MockHttpClient, limit: Decimal, now: DateTime<Utc>) -> Outcome {
    let instruments = database::active_instruments(&app.pool).await.unwrap();
    let claude = Claude::with_client(api.client());
    write_due(&app.pool, &instruments, &claude, limit, now).await.unwrap()
}

async fn spent(app: &App) -> Decimal {
    sqlx::query_scalar("SELECT COALESCE(SUM(cost_usd), 0) FROM summary_calls")
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn writes_one_summary_a_day_with_our_numbers() {
    let app = app().await;
    assert_eq!(get(&app, "/api/v1/summary").await, (StatusCode::OK, Value::Null));

    let api = MockHttpClient::new();
    api.push_message(reply("Outflows may have weighed on it."));
    let early = morning() - TimeDelta::hours(1);
    assert_eq!(write(&app, &api, LIMIT, early).await, Outcome::NothingToDo);
    assert_eq!(write(&app, &api, LIMIT, morning()).await, Outcome::Written);
    assert_eq!(write(&app, &api, LIMIT, morning()).await, Outcome::NothingToDo);
    assert_eq!(api.requests().len(), 1);
    assert_eq!(spent(&app).await, Decimal::new(6, 2));

    let request = api.last_request().json();
    assert_eq!(request["model"], "claude-opus-5-6");
    assert_eq!(request["output_config"]["format"]["type"], "json_schema");
    assert!(request.get("tools").is_none(), "the model must not get tools");
    let prompt = request["messages"].to_string();
    assert!(prompt.contains("Bitcoin funds see outflows") && prompt.contains("-25"), "{prompt}");

    let (status, body) = get(&app, "/api/v1/summary").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["day"], json!(jakarta_date(Utc::now())));
    let asset = &body["assets"][0];
    assert_eq!((&asset["symbol"], &asset["change_pct"]), (&json!("BTC"), &json!("-25.00")));
    assert_eq!(asset["note"]["text"], "Outflows may have weighed on it.");
    assert_eq!(asset["note"]["sources"][0]["url"], "https://news.example/1");
}

#[tokio::test]
async fn never_spends_more_than_the_limits() {
    let app = app().await;
    let api = MockHttpClient::new();
    let little = Decimal::new(10, 2);
    assert_eq!(write(&app, &api, little, morning()).await, Outcome::LimitReached);
    assert_eq!(api.requests().len(), 0, "refused before asking");

    // An unusable reply is paid for. The next try waits half an hour.
    api.push_message(reply("It fell 25%."));
    assert_eq!(write(&app, &api, LIMIT, morning()).await, Outcome::Failed);
    let soon = morning() + TimeDelta::minutes(10);
    assert_eq!(write(&app, &api, LIMIT, soon).await, Outcome::LimitReached);
    assert_eq!(spent(&app).await, Decimal::new(6, 2));

    // A lost reply counts at its highest price, and is the last try today.
    api.push_stall();
    let later = morning() + TimeDelta::hours(1);
    assert_eq!(write(&app, &api, LIMIT, later).await, Outcome::Failed);
    assert!(spent(&app).await > Decimal::new(38, 2));
    let last = morning() + TimeDelta::hours(2);
    assert_eq!(write(&app, &api, LIMIT, last).await, Outcome::LimitReached);
    assert_eq!(api.requests().len(), 2);
}

#[tokio::test]
async fn refused_requests_are_free_and_cut_off_replies_are_not_shown() {
    let app = app().await;
    let api = MockHttpClient::new();
    api.push_api_error(529, ErrorType::Overloaded, "busy");
    assert_eq!(write(&app, &api, LIMIT, morning()).await, Outcome::Failed);
    assert_eq!(api.requests().len(), 1, "no hidden retries");
    assert_eq!(spent(&app).await, Decimal::ZERO);

    let mut refused = reply("Outflows may have weighed on it.");
    refused.stop_reason = Some(StopReason::Refusal);
    api.push_message(refused);
    let later = morning() + TimeDelta::hours(1);
    assert_eq!(write(&app, &api, LIMIT, later).await, Outcome::Failed);
    assert_eq!(get(&app, "/api/v1/summary").await.1, Value::Null);
}

#[tokio::test]
async fn waits_for_news_and_fresh_prices() {
    let app = app().await;
    let api = MockHttpClient::new();
    let next_week = morning() + TimeDelta::days(7);
    assert_eq!(write(&app, &api, LIMIT, next_week).await, Outcome::NotEnoughData);
    sqlx::query("DELETE FROM news").execute(&app.pool).await.unwrap();
    assert_eq!(write(&app, &api, LIMIT, morning()).await, Outcome::NotEnoughData);
}
