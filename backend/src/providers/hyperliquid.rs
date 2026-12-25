//! Fallback crypto prices. These are perpetual futures, not spot.

use chrono::{DateTime, Utc};
use reqwest::Client;
use rust_decimal::Decimal;
use serde::Deserialize;

use super::{ProviderError, http::fetch_json};
use crate::domain::{
    market::Market,
    quote::{ChangeBasis, PriceBasis, Quote, Source, change_from},
};

const INFO_URL: &str = "https://api.hyperliquid.xyz/info";

#[derive(Deserialize)]
struct Meta {
    universe: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Context {
    mark_px: Decimal,
    prev_day_px: Decimal,
    day_base_vlm: Option<Decimal>,
}

pub async fn fetch_quotes(
    client: &Client,
    symbols: &[String],
) -> Result<Vec<Quote>, ProviderError> {
    let body = serde_json::json!({ "type": "metaAndAssetCtxs" });
    let response = fetch_json(client.post(INFO_URL).json(&body)).await?;
    Ok(to_quotes(response, symbols, Utc::now()))
}

fn to_quotes(
    (meta, contexts): (Meta, Vec<Context>),
    symbols: &[String],
    now: DateTime<Utc>,
) -> Vec<Quote> {
    meta.universe
        .into_iter()
        .zip(contexts)
        .filter(|(asset, _)| symbols.contains(&asset.name))
        .map(|(asset, context)| {
            let change = change_from(context.mark_px, context.prev_day_px);
            Quote {
                symbol: asset.name,
                market: Market::Crypto,
                price: context.mark_px,
                change: change.map(|(value, _)| value),
                change_pct: change.map(|(_, pct)| pct),
                change_basis: ChangeBasis::Rolling24h,
                day_high: None,
                day_low: None,
                volume: context.day_base_vlm,
                converted: None,
                source: Source::Hyperliquid,
                price_basis: PriceBasis::Perpetual,
                delayed: false,
                as_of: now,
                received_at: now,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_only_requested_symbols() {
        let json = include_str!("../../tests/fixtures/hyperliquid_ctxs.json");
        let symbols = ["BTC".to_owned(), "HYPE".to_owned()];
        let quotes = to_quotes(serde_json::from_str(json).unwrap(), &symbols, Utc::now());
        let mut names: Vec<&str> = quotes.iter().map(|quote| quote.symbol.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["BTC", "HYPE"]);
        assert!(quotes.iter().all(|quote| quote.is_valid()));
        assert!(quotes.iter().all(|quote| quote.price_basis == PriceBasis::Perpetual));
    }
}
