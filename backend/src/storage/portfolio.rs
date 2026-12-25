use std::collections::HashMap;

use serde::Serialize;
use sqlx::{FromRow, PgConnection, PgPool};

use crate::domain::portfolio::{Trade, replay};

pub const MAX_TRADES: usize = 2000;

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Recorded {
    pub id: i64,
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub trade: Trade,
}

/// Why a change to the trades was refused.
#[derive(Debug)]
pub enum Refused {
    Oversold(String),
    Full,
    Unknown,
    Database(sqlx::Error),
}

impl From<sqlx::Error> for Refused {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

/// Every trade, newest first.
pub async fn all(pool: &PgPool) -> Result<Vec<Recorded>, sqlx::Error> {
    load(&mut *pool.acquire().await?).await
}

async fn load(connection: &mut PgConnection) -> Result<Vec<Recorded>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, symbol, side, quantity, price, currency, fee, usd_idr, traded_on
         FROM transactions ORDER BY traded_on DESC, id DESC",
    )
    .fetch_all(connection)
    .await
}

/// Makes changes wait for each other, so two sales cannot both use the same
/// shares. Released when the transaction ends.
async fn lock(connection: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock(4001)").execute(connection).await?;
    Ok(())
}

fn check<'a>(trades: impl IntoIterator<Item = &'a Trade>) -> Result<(), Refused> {
    let mut by_symbol: HashMap<&str, Vec<&Trade>> = HashMap::new();
    for trade in trades {
        by_symbol.entry(&trade.symbol).or_default().push(trade);
    }
    for (symbol, trades) in by_symbol {
        replay(trades).map_err(|_| Refused::Oversold(symbol.into()))?;
    }
    Ok(())
}

pub async fn add(pool: &PgPool, trade: &Trade) -> Result<(), Refused> {
    let mut transaction = pool.begin().await?;
    lock(&mut transaction).await?;
    let existing = load(&mut transaction).await?;
    insert(&mut transaction, &existing, &[trade]).await?;
    transaction.commit().await?;
    Ok(())
}

/// Adds the trades that are not recorded yet, or none of them when any is
/// refused. Importing the same file twice therefore changes nothing. Returns
/// how many were added.
pub async fn import(pool: &PgPool, trades: &[Trade]) -> Result<usize, Refused> {
    let mut transaction = pool.begin().await?;
    lock(&mut transaction).await?;
    let existing = load(&mut transaction).await?;
    // Counted, because two identical purchases can both be real.
    let mut known: HashMap<&Trade, usize> = HashMap::new();
    for recorded in &existing {
        *known.entry(&recorded.trade).or_default() += 1;
    }
    let new: Vec<&Trade> = trades
        .iter()
        .filter(|trade| match known.get_mut(trade) {
            Some(count) if *count > 0 => {
                *count -= 1;
                false
            }
            _ => true,
        })
        .collect();
    insert(&mut transaction, &existing, &new).await?;
    transaction.commit().await?;
    Ok(new.len())
}

async fn insert(
    connection: &mut PgConnection,
    existing: &[Recorded],
    new: &[&Trade],
) -> Result<(), Refused> {
    if existing.len() + new.len() > MAX_TRADES {
        return Err(Refused::Full);
    }
    check(existing.iter().map(|recorded| &recorded.trade).chain(new.iter().copied()))?;
    for trade in new {
        sqlx::query(
            "INSERT INTO transactions
                 (symbol, side, quantity, price, currency, fee, usd_idr, traded_on)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(&trade.symbol)
        .bind(trade.side.as_str())
        .bind(trade.quantity)
        .bind(trade.price)
        .bind(&trade.currency)
        .bind(trade.fee)
        .bind(trade.usd_idr)
        .bind(trade.traded_on)
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

/// Refuses to remove a purchase that a later sale depends on.
pub async fn delete(pool: &PgPool, id: i64) -> Result<(), Refused> {
    let mut transaction = pool.begin().await?;
    lock(&mut transaction).await?;
    let existing = load(&mut transaction).await?;
    if !existing.iter().any(|recorded| recorded.id == id) {
        return Err(Refused::Unknown);
    }
    check(existing.iter().filter(|recorded| recorded.id != id).map(|recorded| &recorded.trade))?;
    sqlx::query("DELETE FROM transactions WHERE id = $1")
        .bind(id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}
