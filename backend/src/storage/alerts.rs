use chrono::{DateTime, TimeDelta, Utc};
use rust_decimal::Decimal;
use serde::Serialize;
use sqlx::{FromRow, PgPool};

use crate::domain::alert::{Alert, Condition};

pub const MAX_ALERTS: i64 = 50;

#[derive(Debug, Serialize, FromRow)]
pub struct Event {
    pub id: i64,
    /// Null for reminders that concern no single asset.
    pub symbol: Option<String>,
    pub message: String,
    pub delivery: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, FromRow)]
pub struct Pending {
    pub id: i64,
    pub message: String,
    pub attempts: i32,
    pub created_at: DateTime<Utc>,
}

pub struct NewAlert<'a> {
    pub symbol: &'a str,
    pub condition: Condition,
    pub target: Decimal,
    pub note: &'a str,
    /// Set when the condition is already true, so it waits for a new crossing.
    pub disarmed_at: Option<DateTime<Utc>>,
}

/// Returns `None` when the maximum number of alerts exists.
pub async fn create(pool: &PgPool, new: NewAlert<'_>) -> Result<Option<Alert>, sqlx::Error> {
    sqlx::query_as(
        "INSERT INTO alerts (symbol, condition, target, note, disarmed_at)
         SELECT $1, $2, $3, $4, $5 WHERE (SELECT count(*) FROM alerts) < $6
         RETURNING id, symbol, condition, target, note, paused, disarmed_at, created_at",
    )
    .bind(new.symbol)
    .bind(new.condition.as_str())
    .bind(new.target)
    .bind(new.note)
    .bind(new.disarmed_at)
    .bind(MAX_ALERTS)
    .fetch_optional(pool)
    .await
}

pub async fn all(pool: &PgPool) -> Result<Vec<Alert>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, symbol, condition, target, note, paused, disarmed_at, created_at
         FROM alerts ORDER BY id DESC",
    )
    .fetch_all(pool)
    .await
}

pub async fn active_for(pool: &PgPool, symbol: &str) -> Result<Vec<Alert>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, symbol, condition, target, note, paused, disarmed_at, created_at
         FROM alerts WHERE symbol = $1 AND NOT paused ORDER BY id",
    )
    .bind(symbol)
    .fetch_all(pool)
    .await
}

/// Returns false when the alert does not exist.
pub async fn set_paused(pool: &PgPool, id: i64, paused: bool) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("UPDATE alerts SET paused = $2 WHERE id = $1")
        .bind(id)
        .bind(paused)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn delete(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM alerts WHERE id = $1").bind(id).execute(pool).await?;
    Ok(result.rows_affected() > 0)
}

pub async fn rearm(pool: &PgPool, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE alerts SET disarmed_at = NULL WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Disarms the alert and records its message together, or does neither.
/// Returns false when the alert was changed or removed in the meantime.
pub async fn fire(
    pool: &PgPool,
    alert: &Alert,
    price_time: DateTime<Utc>,
    message: &str,
    deliver: bool,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "WITH fired AS (
             UPDATE alerts SET disarmed_at = $2
             WHERE id = $1 AND NOT paused AND disarmed_at IS NOT DISTINCT FROM $3
             RETURNING id, symbol
         )
         INSERT INTO alert_events (alert_id, symbol, message, delivery)
         SELECT id, symbol, $4, $5 FROM fired",
    )
    .bind(alert.id)
    .bind(price_time)
    .bind(alert.disarmed_at)
    .bind(message)
    .bind(if deliver { "pending" } else { "skipped" })
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn recent_events(pool: &PgPool) -> Result<Vec<Event>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, symbol, message, delivery, created_at
         FROM alert_events ORDER BY id DESC LIMIT 20",
    )
    .fetch_all(pool)
    .await
}

pub async fn due(pool: &PgPool) -> Result<Vec<Pending>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, message, attempts, created_at FROM alert_events
         WHERE delivery = 'pending' AND next_attempt_at <= now() ORDER BY id LIMIT 10",
    )
    .fetch_all(pool)
    .await
}

/// Marks a message as finished, successfully or not.
pub async fn finish(pool: &PgPool, id: i64, sent: bool) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE alert_events SET delivery = $2, attempts = attempts + 1 WHERE id = $1")
        .bind(id)
        .bind(if sent { "sent" } else { "failed" })
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn retry_after(pool: &PgPool, id: i64, delay: TimeDelta) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE alert_events SET attempts = attempts + 1, next_attempt_at = $2 WHERE id = $1",
    )
    .bind(id)
    .bind(Utc::now() + delay)
    .execute(pool)
    .await?;
    Ok(())
}
