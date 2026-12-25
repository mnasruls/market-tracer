use serde::Serialize;
use sqlx::FromRow;

use super::market::Market;

/// A tracked asset. Provider mappings are internal and never serialized.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Instrument {
    pub symbol: String,
    pub name: String,
    pub asset_class: String,
    #[sqlx(try_from = "String")]
    pub market: Market,
    pub currency: String,
    pub unit: String,
    pub price_decimals: i16,
    #[serde(skip)]
    pub quote_source: String,
    #[serde(skip)]
    pub quote_symbol: String,
    #[serde(skip)]
    pub history_source: String,
    #[serde(skip)]
    pub history_symbol: String,
    pub history_basis: String,
    #[serde(skip)]
    pub news_language: String,
    #[serde(skip)]
    pub news_query: String,
    #[serde(skip)]
    pub news_keywords: Vec<String>,
}
