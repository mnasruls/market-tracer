use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};

use crate::domain::event::{Event, Kind};

pub const MAX_OWN: i64 = 100;

/// Who maintains a row. A sync only ever removes its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Fed,
    Yahoo,
    File,
}

impl Origin {
    fn as_str(self) -> &'static str {
        match self {
            Self::Fed => "fed",
            Self::Yahoo => "yahoo",
            Self::File => "file",
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct Stored {
    pub id: i64,
    pub origin: String,
    pub reminded_at: Option<DateTime<Utc>>,
    #[sqlx(flatten)]
    pub event: Event,
}

#[derive(Debug, Serialize)]
pub enum Added {
    Yes,
    AlreadyListed,
    Full,
}

/// Replaces an origin's events from a date on, so moved or cancelled dates
/// disappear. Yahoo reports dividends that took place, so it also corrects
/// amounts that were entered by hand.
pub async fn sync(
    pool: &PgPool,
    origin: Origin,
    events: &[Event],
    from: NaiveDate,
) -> Result<(), sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let kinds: Vec<&str> = events.iter().map(|event| event.kind.as_str()).collect();
    let symbols: Vec<&str> =
        events.iter().map(|event| event.symbol.as_deref().unwrap_or_default()).collect();
    let dates: Vec<NaiveDate> = events.iter().map(|event| event.date).collect();
    if origin != Origin::Yahoo {
        sqlx::query(
            "DELETE FROM events WHERE origin = $1 AND event_date >= $2
             AND (kind, COALESCE(symbol, ''), event_date) NOT IN
                 (SELECT * FROM UNNEST($3::text[], $4::text[], $5::date[]))",
        )
        .bind(origin.as_str())
        .bind(from)
        .bind(kinds)
        .bind(symbols)
        .bind(dates)
        .execute(&mut *transaction)
        .await?;
    }
    for event in events {
        sqlx::query(
            "INSERT INTO events (kind, symbol, event_date, amount, confirmed, source, url, origin)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (kind, (COALESCE(symbol, '')), event_date) DO UPDATE SET
                 amount = EXCLUDED.amount, confirmed = EXCLUDED.confirmed,
                 source = EXCLUDED.source, url = EXCLUDED.url, origin = EXCLUDED.origin
             WHERE events.origin = EXCLUDED.origin OR EXCLUDED.origin = 'yahoo'",
        )
        .bind(event.kind.as_str())
        .bind(&event.symbol)
        .bind(event.date)
        .bind(event.amount)
        .bind(event.confirmed)
        .bind(&event.source)
        .bind(&event.url)
        .bind(origin.as_str())
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await
}

/// Events in a date range, oldest first.
pub async fn between(
    pool: &PgPool,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<Stored>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, origin, reminded_at, kind, symbol, event_date, amount, confirmed, source, url
         FROM events WHERE event_date BETWEEN $1 AND $2 ORDER BY event_date, kind, symbol",
    )
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await
}

/// Which years have at least one event of each kind.
pub async fn known_years(pool: &PgPool) -> Result<Vec<(Kind, i32)>, sqlx::Error> {
    let rows: Vec<(String, i32)> =
        sqlx::query_as("SELECT DISTINCT kind, EXTRACT(YEAR FROM event_date)::integer FROM events")
            .fetch_all(pool)
            .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(kind, year)| Some((Kind::try_from(kind).ok()?, year)))
        .collect())
}

/// Adds a date entered by the owner.
pub async fn add(pool: &PgPool, event: &Event) -> Result<Added, sqlx::Error> {
    let own: i64 = sqlx::query_scalar("SELECT count(*) FROM events WHERE origin = 'owner'")
        .fetch_one(pool)
        .await?;
    if own >= MAX_OWN {
        return Ok(Added::Full);
    }
    let result = sqlx::query(
        "INSERT INTO events (kind, symbol, event_date, amount, confirmed, source, origin)
         VALUES ($1, $2, $3, $4, $5, $6, 'owner') ON CONFLICT DO NOTHING",
    )
    .bind(event.kind.as_str())
    .bind(&event.symbol)
    .bind(event.date)
    .bind(event.amount)
    .bind(event.confirmed)
    .bind(&event.source)
    .execute(pool)
    .await?;
    Ok(if result.rows_affected() > 0 { Added::Yes } else { Added::AlreadyListed })
}

/// Deletes a date the owner entered. Other dates would only come back.
pub async fn delete(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM events WHERE id = $1 AND origin = 'owner'")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Marks an event as reminded and queues its message together, or does neither.
pub async fn remind(
    pool: &PgPool,
    id: i64,
    message: &str,
    deliver: bool,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "WITH reminded AS (
             UPDATE events SET reminded_at = now()
             WHERE id = $1 AND reminded_at IS NULL RETURNING symbol
         )
         INSERT INTO alert_events (symbol, message, delivery)
         SELECT symbol, $2, $3 FROM reminded",
    )
    .bind(id)
    .bind(message)
    .bind(if deliver { "pending" } else { "skipped" })
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}
