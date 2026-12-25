use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use rust_decimal::Decimal;
use serde::Serialize;
use sqlx::{FromRow, PgPool, types::Json};

use crate::domain::summary::Summary;

#[derive(Debug, Serialize, FromRow)]
pub struct Stored {
    pub day: NaiveDate,
    pub created_at: DateTime<Utc>,
    #[serde(flatten)]
    pub body: Json<Summary>,
}

pub struct NewCall {
    pub day: NaiveDate,
    pub now: DateTime<Utc>,
    /// The most this call can cost.
    pub highest_cost: Decimal,
}

pub struct Limits {
    pub monthly_cost: Decimal,
    /// Calls that cost something. Free failures may be repeated.
    pub paid_calls_per_day: i64,
    pub pause: TimeDelta,
}

/// The newest summary written on or after a day.
pub async fn latest(pool: &PgPool, since: NaiveDate) -> Result<Option<Stored>, sqlx::Error> {
    sqlx::query_as(
        "SELECT day, created_at, body FROM summaries WHERE day >= $1 ORDER BY day DESC LIMIT 1",
    )
    .bind(since)
    .fetch_optional(pool)
    .await
}

pub async fn save(pool: &PgPool, day: NaiveDate, summary: &Summary) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO summaries (day, body) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(day)
        .bind(Json(summary))
        .execute(pool)
        .await?;
    Ok(())
}

/// Records a call at its highest cost before it is made, so that a crash can
/// never hide spending. Returns `None` when a limit does not allow the call.
pub async fn reserve(
    pool: &PgPool,
    call: &NewCall,
    limits: &Limits,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO summary_calls (day, started_at, cost_usd)
         SELECT $1, $2, $3
         WHERE $3 + (SELECT COALESCE(SUM(cost_usd), 0) FROM summary_calls
                     WHERE date_trunc('month', day) = date_trunc('month', $1)) <= $4
           AND (SELECT count(*) FROM summary_calls WHERE day = $1 AND cost_usd > 0) < $5
           AND NOT EXISTS (SELECT 1 FROM summary_calls WHERE started_at > $6)
         RETURNING id",
    )
    .bind(call.day)
    .bind(call.now)
    .bind(call.highest_cost)
    .bind(limits.monthly_cost)
    .bind(limits.paid_calls_per_day)
    .bind(call.now - limits.pause)
    .fetch_optional(pool)
    .await
}

/// Replaces the highest cost of a call with its real one.
pub async fn settle(pool: &PgPool, id: i64, cost: Decimal) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE summary_calls SET cost_usd = $2 WHERE id = $1")
        .bind(id)
        .bind(cost)
        .execute(pool)
        .await?;
    Ok(())
}
