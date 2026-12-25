use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{FromRow, PgPool};

use crate::domain::news::{Article, title_key};

/// One story, with every asset it was found for.
#[derive(Debug, Serialize, FromRow)]
pub struct Story {
    pub title: String,
    pub url: String,
    pub publisher: String,
    pub topics: Vec<String>,
    pub symbols: Vec<String>,
    pub published_at: DateTime<Utc>,
}

/// Saves a story once per asset. Returns whether it was new.
pub async fn save(
    pool: &PgPool,
    symbol: &str,
    article: &Article,
    topics: &[&str],
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO news (symbol, title_key, title, url, publisher, topics, published_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING",
    )
    .bind(symbol)
    .bind(title_key(&article.title))
    .bind(&article.title)
    .bind(&article.url)
    .bind(&article.publisher)
    .bind(topics)
    .bind(article.published_at)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Newest stories about any of the given assets.
pub async fn latest(
    pool: &PgPool,
    symbols: &[&str],
    limit: i64,
) -> Result<Vec<Story>, sqlx::Error> {
    sqlx::query_as(
        "SELECT MIN(title) AS title, MIN(url) AS url, MIN(publisher) AS publisher,
                MIN(topics) AS topics, array_agg(symbol ORDER BY symbol) AS symbols,
                MAX(published_at) AS published_at
         FROM news WHERE symbol = ANY($1)
         GROUP BY title_key ORDER BY published_at DESC, title LIMIT $2",
    )
    .bind(symbols)
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn prune(pool: &PgPool, before: DateTime<Utc>) -> Result<u64, sqlx::Error> {
    let result =
        sqlx::query("DELETE FROM news WHERE published_at < $1").bind(before).execute(pool).await?;
    Ok(result.rows_affected())
}
