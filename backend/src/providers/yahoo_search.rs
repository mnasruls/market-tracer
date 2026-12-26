//! Finds assets by name or ticker. Yahoo also knows coin names, which Binance
//! does not publish.

use reqwest::Client;
use serde::Deserialize;

use super::{ProviderError, http::fetch_json};
use crate::domain::listing::{Listing, is_listing_id};

const URL: &str = "https://query1.finance.yahoo.com/v1/finance/search";

#[derive(Deserialize)]
struct Response {
    #[serde(default)]
    quotes: Vec<Entry>,
}

/// Fields are optional because results also include news and private companies.
#[derive(Deserialize)]
struct Entry {
    symbol: Option<String>,
    exchange: Option<String>,
    #[serde(rename = "quoteType")]
    kind: Option<String>,
    longname: Option<String>,
    shortname: Option<String>,
}

pub async fn search(client: &Client, text: &str) -> Result<Vec<Listing>, ProviderError> {
    let request = client.get(URL).query(&[("q", text), ("quotesCount", "20"), ("newsCount", "0")]);
    Ok(supported(fetch_json(request).await?))
}

fn supported(response: Response) -> Vec<Listing> {
    response
        .quotes
        .into_iter()
        .filter_map(|entry| {
            Some(Listing {
                id: entry.symbol.filter(|id| is_listing_id(id))?,
                exchange: entry.exchange?,
                kind: entry.kind?,
                long_name: entry.longname,
                short_name: entry.shortname,
            })
        })
        .filter(|listing| listing.market().is_some())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(json: &str) -> Vec<String> {
        supported(serde_json::from_str(json).unwrap()).into_iter().map(|item| item.id).collect()
    }

    #[test]
    fn keeps_only_markets_we_can_track() {
        let telkom = include_str!("../../tests/fixtures/yahoo_search_telkom.json");
        assert_eq!(ids(telkom), ["TLKM.JK"], "not the listings in Europe or South Africa");
        let sui = include_str!("../../tests/fixtures/yahoo_search_sui.json");
        assert_eq!(ids(sui), ["SUI", "SUI20947-USD", "SUIG", "DHY"], "a stock and a coin");
    }

    #[test]
    fn survives_incomplete_entries() {
        assert!(ids(r#"{"quotes":[{"name":"Private company"},{"symbol":"AAPL"}]}"#).is_empty());
        assert!(ids("{}").is_empty());
    }
}
