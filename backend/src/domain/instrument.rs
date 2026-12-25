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

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn bbri() -> Instrument {
        Instrument {
            symbol: "BBRI".into(),
            name: "Bank Rakyat Indonesia".into(),
            asset_class: "id_bank".into(),
            market: Market::Idx,
            currency: "IDR".into(),
            unit: "share".into(),
            price_decimals: 0,
            quote_source: "yahoo".into(),
            quote_symbol: "BBRI.JK".into(),
            history_source: "yahoo".into(),
            history_symbol: "BBRI.JK".into(),
            history_basis: "spot".into(),
            news_language: "id".into(),
            news_query: String::new(),
            news_keywords: Vec::new(),
        }
    }
}
