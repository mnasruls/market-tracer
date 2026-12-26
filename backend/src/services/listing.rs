//! Looks up assets that could be added, and checks them before they are.

use std::collections::HashMap;

use chrono::Utc;
use reqwest::Client;
use rust_decimal::Decimal;
use tracing::warn;

use crate::{
    domain::{
        candle::Interval,
        instrument::Instrument,
        listing::{Listing, is_listing_id},
        market::Market,
        quote::Quote,
    },
    providers::{ProviderError, binance, yahoo, yahoo_search},
};

/// How far Yahoo's and Binance's price of one coin may be apart.
const MAX_PRICE_GAP: Decimal = Decimal::from_parts(5, 0, 0, false, 2);

/// A search result that can be tracked.
#[derive(Debug, PartialEq, Eq)]
pub struct Match {
    pub listing: Listing,
    pub ticker: String,
}

/// Why an asset cannot be tracked.
#[derive(Debug)]
pub enum Refused {
    Unknown,
    NotOnBinance,
    /// Several coins share a ticker, and Binance trades a different one.
    OtherCoin,
    Source(ProviderError),
}

impl From<ProviderError> for Refused {
    fn from(error: ProviderError) -> Self {
        Self::Source(error)
    }
}

pub async fn search(client: &Client, text: &str) -> Result<Vec<Match>, ProviderError> {
    let listings = yahoo_search::search(client, text).await?;
    let coins = if listings.iter().any(|item| item.market() == Some(Market::Crypto)) {
        // Stocks can still be found while Binance is down.
        binance::usdt_prices(client).await.unwrap_or_else(|error| {
            warn!(%error, "listing Binance pairs failed");
            HashMap::new()
        })
    } else {
        HashMap::new()
    };
    Ok(matches(listings, &coins))
}

fn matches(listings: Vec<Listing>, coins: &HashMap<String, Decimal>) -> Vec<Match> {
    listings
        .into_iter()
        .filter_map(|listing| {
            let ticker = listing.ticker(|name| coins.contains_key(name))?;
            Some(Match { listing, ticker })
        })
        .collect()
}

/// Everything needed to start tracking a listing. Stocks come with their first
/// price; coins get theirs from the stream within seconds.
pub async fn resolve(client: &Client, id: &str) -> Result<(Instrument, Option<Quote>), Refused> {
    if !is_listing_id(id) {
        return Err(Refused::Unknown);
    }
    let chart = match yahoo::fetch_chart(client, id, Interval::FiveMinutes, "1d").await {
        Ok(chart) => chart,
        // Delisted assets have no chart, or one without a price.
        Err(
            ProviderError::Status(400 | 404) | ProviderError::Parse(_) | ProviderError::Data(_),
        ) => {
            return Err(Refused::Unknown);
        }
        Err(error) => return Err(error.into()),
    };
    let listing = chart.listing().filter(|listing| listing.id == id).ok_or(Refused::Unknown)?;
    let price = chart.exact_price().ok_or(Refused::Unknown)?;
    match listing.market().ok_or(Refused::Unknown)? {
        Market::Crypto => {
            let coins = binance::usdt_prices(client).await?;
            let ticker = coin(&listing, price, &coins)?;
            let decimals = binance::price_decimals(client, &format!("{ticker}USDT"))
                .await?
                .ok_or(Refused::NotOnBinance)?;
            let item = listing.instrument(&ticker, decimals).ok_or(Refused::Unknown)?;
            Ok((item, None))
        }
        market => {
            let ticker = listing.ticker(|_| false).ok_or(Refused::Unknown)?;
            let decimals = stock_decimals(market, price);
            let item = listing.instrument(&ticker, decimals).ok_or(Refused::Unknown)?;
            let quote = chart.quote(&item, Utc::now())?;
            Ok((item, Some(quote)))
        }
    }
}

/// The Binance ticker of a coin, checked by comparing prices.
fn coin(
    listing: &Listing,
    price: Decimal,
    coins: &HashMap<String, Decimal>,
) -> Result<String, Refused> {
    let ticker = listing.ticker(|name| coins.contains_key(name)).ok_or(Refused::NotOnBinance)?;
    let traded = coins.get(&ticker).copied().unwrap_or_default();
    if (traded - price).abs() > price * MAX_PRICE_GAP {
        return Err(Refused::OtherCoin);
    }
    Ok(ticker)
}

/// Rupiah prices are whole. US stocks below a dollar need more than cents.
fn stock_decimals(market: Market, price: Decimal) -> i16 {
    match market {
        Market::Idx => 0,
        _ if price < Decimal::ONE => 4,
        _ => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(id: &str, exchange: &str, kind: &str) -> Listing {
        Listing {
            id: id.into(),
            exchange: exchange.into(),
            kind: kind.into(),
            long_name: None,
            short_name: None,
        }
    }

    fn pepe() -> Listing {
        listing("PEPE24478-USD", "CCC", "CRYPTOCURRENCY")
    }

    fn coins() -> HashMap<String, Decimal> {
        HashMap::from([("PEPE".into(), Decimal::new(388, 8))])
    }

    #[test]
    fn search_leaves_out_coins_binance_does_not_trade() {
        let found = matches(
            vec![
                pepe(),
                listing("PURPE-USD", "CCC", "CRYPTOCURRENCY"),
                listing("TLKM.JK", "JKT", "EQUITY"),
            ],
            &coins(),
        );
        let tickers: Vec<&str> = found.iter().map(|item| item.ticker.as_str()).collect();
        assert_eq!(tickers, ["PEPE", "TLKM"]);
    }

    #[test]
    fn a_coin_with_the_same_ticker_but_another_price_is_refused() {
        assert_eq!(coin(&pepe(), Decimal::new(389, 8), &coins()).unwrap(), "PEPE");
        let other = coin(&pepe(), Decimal::new(2, 2), &coins());
        assert!(matches!(other, Err(Refused::OtherCoin)));
        let missing = coin(&pepe(), Decimal::ONE, &HashMap::new());
        assert!(matches!(missing, Err(Refused::NotOnBinance)));
    }

    #[test]
    fn decimals_follow_the_price() {
        assert_eq!(stock_decimals(Market::Idx, 50.into()), 0);
        assert_eq!(stock_decimals(Market::Nasdaq, 94.into()), 2);
        assert_eq!(stock_decimals(Market::Nasdaq, Decimal::new(5, 1)), 4);
    }
}
