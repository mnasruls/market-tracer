use chrono::{DateTime, Utc};
use reqwest::Client;
use rust_decimal::Decimal;
use serde::Deserialize;

use super::{ProviderError, decimal, http::fetch_json};
use crate::domain::{
    market::Market,
    quote::{ChangeBasis, Converted, PriceBasis, Quote, Source},
};

const BASE_URL: &str = "https://api.gold-api.com/price/";
/// Grams per troy ounce.
const GRAMS_PER_OUNCE: Decimal = Decimal::from_parts(311_034_768, 0, 0, false, 7);

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotPrice {
    price: f64,
    updated_at: DateTime<Utc>,
}

/// Values taken from other sources to complete a gold quote.
#[derive(Debug, Clone, Copy, Default)]
pub struct GoldContext {
    pub usd_idr: Option<Decimal>,
    pub futures_change_pct: Option<Decimal>,
}

pub async fn fetch_spot(client: &Client, metal: &str) -> Result<SpotPrice, ProviderError> {
    fetch_json(client.get(format!("{BASE_URL}{metal}"))).await
}

impl SpotPrice {
    pub fn quote(
        &self,
        symbol: &str,
        context: GoldContext,
        now: DateTime<Utc>,
    ) -> Result<Quote, ProviderError> {
        let price = decimal(self.price).ok_or(ProviderError::Data("gold price is not a number"))?;
        Ok(Quote {
            symbol: symbol.into(),
            market: Market::Gold,
            price,
            change: None,
            change_pct: context.futures_change_pct,
            change_basis: ChangeBasis::FuturesPreviousClose,
            day_high: None,
            day_low: None,
            volume: None,
            converted: context.usd_idr.map(|rate| Converted {
                price: idr_per_gram(price, rate),
                currency: "IDR".into(),
                unit: "gram".into(),
                rate,
            }),
            source: Source::GoldApi,
            price_basis: PriceBasis::Spot,
            delayed: false,
            as_of: self.updated_at,
            received_at: now,
        })
    }
}

fn idr_per_gram(usd_per_ounce: Decimal, usd_idr: Decimal) -> Decimal {
    (usd_per_ounce / GRAMS_PER_OUNCE * usd_idr).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_ounces_to_rupiah_per_gram() {
        // 3110.34768 USD per ounce is exactly 100 USD per gram.
        let price = Decimal::new(311_034_768, 5);
        assert_eq!(idr_per_gram(price, 18_000.into()), 1_800_000.into());
    }

    #[test]
    fn builds_a_quote_with_and_without_context() {
        let json = include_str!("../../tests/fixtures/gold_api_xau.json");
        let spot: SpotPrice = serde_json::from_str(json).unwrap();
        let bare = spot.quote("XAU", GoldContext::default(), Utc::now()).unwrap();
        assert!(bare.price > 1000.into());
        assert!(bare.converted.is_none() && bare.change_pct.is_none());

        let context = GoldContext { usd_idr: Some(18_425.into()), futures_change_pct: None };
        let converted = spot.quote("XAU", context, Utc::now()).unwrap().converted.unwrap();
        assert_eq!(converted.unit, "gram");
        assert!(converted.price > 1_000_000.into());
    }
}
