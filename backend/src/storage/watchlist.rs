use sqlx::{PgConnection, PgPool};

use crate::domain::{instrument::Instrument, listing::suffix};

/// Each asset costs regular calls to free sources, so the list stays small.
pub const MAX_ASSETS: i64 = 30;

#[derive(Debug, PartialEq, Eq)]
pub enum Added {
    /// The symbol it is stored under, which has a suffix when another asset
    /// already used the ticker.
    Yes(String),
    AlreadyListed,
    Full,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Removed {
    Yes,
    Unknown,
    /// Gold, because its price job also supplies the exchange rate.
    Needed,
    HasTrades,
}

/// Starts tracking an asset. One that was removed earlier comes back with its
/// old symbol, settings, and history.
pub async fn add(pool: &PgPool, item: &Instrument) -> Result<Added, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    lock(&mut transaction).await?;
    let known: Option<(String, bool)> = sqlx::query_as(
        "SELECT symbol, active FROM instruments WHERE quote_source = $1 AND quote_symbol = $2",
    )
    .bind(&item.quote_source)
    .bind(&item.quote_symbol)
    .fetch_optional(&mut *transaction)
    .await?;
    if matches!(known, Some((_, true))) {
        return Ok(Added::AlreadyListed);
    }
    let active: i64 = sqlx::query_scalar("SELECT count(*) FROM instruments WHERE active")
        .fetch_one(&mut *transaction)
        .await?;
    if active >= MAX_ASSETS {
        return Ok(Added::Full);
    }
    let symbol = match known {
        Some((symbol, _)) => {
            sqlx::query("UPDATE instruments SET active = TRUE WHERE symbol = $1")
                .bind(&symbol)
                .execute(&mut *transaction)
                .await?;
            symbol
        }
        None => insert(&mut transaction, item).await?,
    };
    transaction.commit().await?;
    Ok(Added::Yes(symbol))
}

async fn insert(connection: &mut PgConnection, item: &Instrument) -> Result<String, sqlx::Error> {
    sqlx::query_scalar(
        "INSERT INTO instruments
             (symbol, name, asset_class, market, currency, unit, price_decimals,
              quote_source, quote_symbol, history_source, history_symbol, history_basis,
              news_language, news_query, news_keywords, sort_order)
         SELECT CASE WHEN EXISTS (SELECT 1 FROM instruments WHERE symbol = $1)
                     THEN $1 || '-' || $2 ELSE $1 END,
                $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16,
                COALESCE(MAX(sort_order), 0) + 10
         FROM instruments
         RETURNING symbol",
    )
    .bind(&item.symbol)
    .bind(suffix(item.market))
    .bind(&item.name)
    .bind(&item.asset_class)
    .bind(item.market.as_str())
    .bind(&item.currency)
    .bind(&item.unit)
    .bind(item.price_decimals)
    .bind(&item.quote_source)
    .bind(&item.quote_symbol)
    .bind(&item.history_source)
    .bind(&item.history_symbol)
    .bind(&item.history_basis)
    .bind(&item.news_language)
    .bind(&item.news_query)
    .bind(&item.news_keywords)
    .fetch_one(connection)
    .await
}

/// Stops tracking an asset and deletes its alerts. Prices and news are kept
/// for when it returns.
pub async fn remove(pool: &PgPool, symbol: &str) -> Result<Removed, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    lock(&mut transaction).await?;
    let found: Option<(String, bool)> = sqlx::query_as(
        "SELECT asset_class, EXISTS (SELECT 1 FROM transactions WHERE symbol = $1)
         FROM instruments WHERE symbol = $1 AND active",
    )
    .bind(symbol)
    .fetch_optional(&mut *transaction)
    .await?;
    match found {
        None => return Ok(Removed::Unknown),
        Some((class, _)) if class == "gold" => return Ok(Removed::Needed),
        Some((_, true)) => return Ok(Removed::HasTrades),
        Some(_) => {}
    }
    sqlx::query("DELETE FROM alerts WHERE symbol = $1")
        .bind(symbol)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("UPDATE instruments SET active = FALSE WHERE symbol = $1")
        .bind(symbol)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(Removed::Yes)
}

/// The same lock as for trades, so that none is recorded during a removal.
async fn lock(connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock(4001)").execute(connection).await?;
    Ok(())
}
