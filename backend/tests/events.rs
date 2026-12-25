//! End-to-end tests of the event calendar against real Postgres.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::StatusCode;
use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use common::{App, NO_REDIS, ORIGIN, app_with, call, get, personal_app};
use market_tracer::{
    domain::event::{Event, Kind, jakarta_date},
    services::events::remind_due,
    storage::{
        alerts, database,
        events::{Origin, sync},
    },
};
use serde_json::json;

const PATH: &str = "/api/v1/events";

fn event(kind: Kind, symbol: Option<&str>, date: NaiveDate) -> Event {
    Event {
        kind,
        symbol: symbol.map(Into::into),
        date,
        amount: None,
        confirmed: true,
        source: "Test".into(),
        url: None,
    }
}

fn today() -> NaiveDate {
    jakarta_date(Utc::now())
}

async fn save(app: &App, origin: Origin, events: &[Event]) {
    sync(&app.pool, origin, events, today()).await.unwrap();
}

/// A weekday soon, so that it is a trading day outside the holiday lists.
fn trading_day(symbol_market: market_tracer::domain::market::Market) -> NaiveDate {
    (today() + TimeDelta::days(5)).iter_days().find(|day| symbol_market.trades_on(*day)).unwrap()
}

#[tokio::test]
async fn shows_each_asset_only_what_concerns_it() {
    let app = app_with(NO_REDIS).await;
    let soon = today() + TimeDelta::days(10);
    let past = today() - TimeDelta::days(40);
    save(&app, Origin::Fed, &[event(Kind::Fed, None, soon), event(Kind::Fed, None, past)]).await;
    save(&app, Origin::File, &[event(Kind::BankIndonesia, None, soon)]).await;
    let paid = [("BBRI", past), ("BBRI", soon), ("NVDA", past)]
        .map(|(symbol, date)| event(Kind::Dividend, Some(symbol), date));
    save(&app, Origin::Yahoo, &paid).await;

    let count = async |query: &str| {
        let (status, body) = get(&app, &format!("{PATH}{query}")).await;
        assert_eq!(status, StatusCode::OK);
        let length = |field: &str| body[field].as_array().unwrap().len();
        (length("upcoming"), length("past_dividends"))
    };
    assert_eq!(count("").await, (3, 0));
    assert_eq!(count("?symbol=BBRI").await, (3, 1));
    assert_eq!(count("?symbol=NVDA").await, (1, 1));
    assert_eq!(count("?symbol=BTC").await, (1, 0), "Bank Indonesia is not listed");
    assert_eq!(get(&app, "/api/v1/events?symbol=NOPE").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn warns_about_missing_years() {
    let app = app_with(NO_REDIS).await;
    let (_, body) = get(&app, PATH).await;
    assert!(body["missing"].as_array().unwrap().len() >= 2);
    let both = [30, 60].map(|days| today() + TimeDelta::days(days));
    save(&app, Origin::Fed, &both.map(|date| event(Kind::Fed, None, date))).await;
    save(&app, Origin::File, &both.map(|date| event(Kind::BankIndonesia, None, date))).await;
    assert_eq!(get(&app, PATH).await.1["missing"], json!([]));
}

#[tokio::test]
async fn a_sync_moves_dates_but_keeps_other_origins() {
    let app = app_with(NO_REDIS).await;
    let (old, new) = (today() + TimeDelta::days(10), today() + TimeDelta::days(11));
    save(&app, Origin::File, &[event(Kind::Earnings, Some("NVDA"), old)]).await;
    save(&app, Origin::Fed, &[event(Kind::Fed, None, old)]).await;
    save(&app, Origin::Fed, &[event(Kind::Fed, None, new)]).await;
    let (_, body) = get(&app, PATH).await;
    let dates: Vec<_> = body["upcoming"].as_array().unwrap().iter().map(|e| &e["date"]).collect();
    assert_eq!(dates, [&json!(old), &json!(new)], "NVDA stays, the Fed moved");

    let mut dividend = event(Kind::Dividend, Some("BBRI"), old);
    dividend.amount = Some(100.into());
    save(&app, Origin::Yahoo, &[dividend.clone()]).await;
    dividend.amount = Some(1.into());
    save(&app, Origin::File, &[dividend]).await;
    let (_, body) = get(&app, "/api/v1/events?symbol=BBRI").await;
    assert_eq!(body["upcoming"][0]["amount"], "100", "our file does not override Yahoo");
}

#[tokio::test]
async fn the_owner_can_add_and_delete_dates() {
    use market_tracer::domain::market::Market;
    let app = personal_app().await;
    let day = trading_day(Market::Idx);
    let post =
        async |body: serde_json::Value| call(&app, "POST", PATH, ORIGIN, &body.to_string()).await.0;
    let good = json!({ "kind": "dividend", "symbol": "BBNI", "date": day, "amount": "250" });
    assert_eq!(post(good.clone()).await, StatusCode::CREATED);
    assert_eq!(post(good.clone()).await, StatusCode::CONFLICT);
    let foreign = call(&app, "POST", PATH, "https://evil.example", &good.to_string()).await;
    assert_eq!(foreign.0, StatusCode::FORBIDDEN);
    let sunday = day.iter_days().find(|day| !Market::Idx.trades_on(*day)).unwrap();
    for bad in [
        json!({ "kind": "fed", "symbol": "BBNI", "date": day }),
        json!({ "kind": "dividend", "symbol": "BTC", "date": day }),
        json!({ "kind": "dividend", "symbol": "BBNI", "date": sunday }),
        json!({ "kind": "dividend", "symbol": "BBNI", "date": "2020-01-02" }),
        json!({ "kind": "dividend", "symbol": "BBNI", "date": day, "amount": "-1" }),
        json!({ "kind": "earnings", "symbol": "BBNI", "date": day, "amount": "5" }),
    ] {
        assert_eq!(post(bad.clone()).await, StatusCode::BAD_REQUEST, "{bad}");
    }

    save(&app, Origin::Fed, &[event(Kind::Fed, None, day)]).await;
    let (_, body) = call(&app, "GET", PATH, ORIGIN, "").await;
    let events = body["upcoming"].as_array().unwrap();
    let id = |kind: &str| events.iter().find(|event| event["kind"] == kind).unwrap()["id"].clone();
    let delete = async |id| call(&app, "DELETE", &format!("{PATH}/{id}"), ORIGIN, "").await.0;
    assert_eq!(delete(id("fed")).await, StatusCode::NOT_FOUND, "only own dates");
    assert_eq!(delete(id("dividend")).await, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn calendar_is_public_but_changing_it_is_not() {
    let app = app_with(NO_REDIS).await;
    assert_eq!(get(&app, PATH).await.0, StatusCode::OK);
    let status = call(&app, "POST", PATH, ORIGIN, "{}").await.0;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn reminds_once_on_the_last_day_to_buy() {
    let app = app_with(NO_REDIS).await;
    let mut dividend = event(Kind::Dividend, Some("BBRI"), "2027-01-04".parse().unwrap());
    dividend.amount = Some(140.into());
    let meeting = event(Kind::Fed, None, "2027-01-27".parse().unwrap());
    let from = "2026-12-01".parse().unwrap();
    sync(&app.pool, Origin::File, &[dividend, meeting], from).await.unwrap();
    let items = database::active_instruments(&app.pool).await.unwrap();
    let messages = async |time: &str| {
        let now: DateTime<Utc> = time.parse().unwrap();
        remind_due(&app.pool, &items, now, true).await.unwrap();
        alerts::recent_events(&app.pool).await.unwrap()
    };
    assert_eq!(messages("2026-12-30T01:59:00Z").await.len(), 0);
    let sent = messages("2026-12-30T02:00:00Z").await;
    assert_eq!(sent.len(), 1);
    assert!(sent[0].message.contains("BBRI") && sent[0].message.contains("Rp140"));
    assert_eq!(sent[0].delivery, "pending");
    assert_eq!(messages("2026-12-30T02:01:00Z").await.len(), 1, "only once");
    let sent = messages("2027-01-27T03:00:00Z").await;
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].symbol, None);
}
