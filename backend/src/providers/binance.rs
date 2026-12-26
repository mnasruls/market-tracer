use std::{collections::HashMap, time::Duration};

use chrono::{DateTime, TimeZone, Utc};
use futures_util::{Stream, StreamExt};
use reqwest::Client;
use rust_decimal::Decimal;
use serde::Deserialize;
use tokio::time::timeout;
use tokio_tungstenite::{
    connect_async_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

use super::{ProviderError, http::fetch_json};
use crate::domain::{
    candle::{Candle, Interval},
    market::Market,
    quote::{ChangeBasis, PriceBasis, Quote, Source},
};

// The market-data-only hosts. The main binance.com hosts are blocked on some networks.
const REST_URL: &str = "https://data-api.binance.vision/api/v3/klines";
const PRICES_URL: &str = "https://data-api.binance.vision/api/v3/ticker/price";
const PAIR_URL: &str = "https://data-api.binance.vision/api/v3/exchangeInfo";
const STREAM_URL: &str = "wss://data-stream.binance.vision/stream?streams=";
const KLINE_LIMIT: usize = 1000;
const MAX_MESSAGE_BYTES: usize = 64 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const SILENCE_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Deserialize)]
struct Envelope {
    data: Ticker,
}

/// The subset of a 24-hour rolling ticker that we use.
#[derive(Debug, Deserialize)]
pub struct Ticker {
    #[serde(rename = "E")]
    event_time: i64,
    #[serde(rename = "s")]
    pub pair: String,
    #[serde(rename = "c")]
    price: Decimal,
    #[serde(rename = "p")]
    change: Decimal,
    #[serde(rename = "P")]
    change_pct: Decimal,
    #[serde(rename = "h")]
    high: Decimal,
    #[serde(rename = "l")]
    low: Decimal,
    #[serde(rename = "v")]
    volume: Decimal,
}

impl Ticker {
    pub fn quote(&self, symbol: &str, now: DateTime<Utc>) -> Result<Quote, ProviderError> {
        Ok(Quote {
            symbol: symbol.into(),
            market: Market::Crypto,
            price: self.price.normalize(),
            change: Some(self.change.normalize()),
            change_pct: Some(self.change_pct.normalize()),
            change_basis: ChangeBasis::Rolling24h,
            day_high: Some(self.high.normalize()),
            day_low: Some(self.low.normalize()),
            volume: Some(self.volume.normalize()),
            converted: None,
            source: Source::Binance,
            price_basis: PriceBasis::Spot,
            delayed: false,
            as_of: millis(self.event_time)?,
            received_at: now,
        })
    }
}

fn millis(value: i64) -> Result<DateTime<Utc>, ProviderError> {
    Utc.timestamp_millis_opt(value).single().ok_or(ProviderError::Data("invalid timestamp"))
}

fn parse_ticker(text: &str) -> Result<Ticker, ProviderError> {
    Ok(serde_json::from_str::<Envelope>(text)?.data)
}

/// Opens one connection for all pairs. The stream ends on any failure or when
/// the source goes silent; the caller reconnects.
pub async fn ticker_stream(
    pairs: &[String],
) -> Result<impl Stream<Item = Result<Ticker, ProviderError>> + use<>, ProviderError> {
    let streams: Vec<String> =
        pairs.iter().map(|pair| format!("{}@ticker", pair.to_lowercase())).collect();
    let url = format!("{STREAM_URL}{}", streams.join("/"));
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_MESSAGE_BYTES));
    let (socket, _) = timeout(CONNECT_TIMEOUT, connect_async_with_config(url, Some(config), false))
        .await
        .map_err(|_| ProviderError::Data("connection timed out"))?
        .map_err(Box::new)?;

    Ok(futures_util::stream::unfold(Some(socket), |socket| async move {
        let mut socket = socket?;
        loop {
            let message = match timeout(SILENCE_TIMEOUT, socket.next()).await {
                Err(_) => return Some((Err(ProviderError::Data("stream went silent")), None)),
                Ok(None) => return None,
                Ok(Some(Err(error))) => return Some((Err(Box::new(error).into()), None)),
                Ok(Some(Ok(message))) => message,
            };
            match message {
                Message::Text(text) => return Some((parse_ticker(&text), Some(socket))),
                Message::Close(_) => return None,
                // Tungstenite answers pings on its own.
                _ => {}
            }
        }
    }))
}

/// open time, open, high, low, close, volume, then fields we ignore.
type Kline = (
    i64,
    Decimal,
    Decimal,
    Decimal,
    Decimal,
    Decimal,
    serde::de::IgnoredAny,
    serde::de::IgnoredAny,
    serde::de::IgnoredAny,
    serde::de::IgnoredAny,
    serde::de::IgnoredAny,
    serde::de::IgnoredAny,
);

fn to_candle(kline: Kline) -> Result<Candle, ProviderError> {
    Ok(Candle {
        open_time: millis(kline.0)?,
        open: kline.1.normalize(),
        high: kline.2.normalize(),
        low: kline.3.normalize(),
        close: kline.4.normalize(),
        volume: kline.5.normalize(),
    })
}

#[derive(Deserialize)]
struct PairPrice {
    symbol: String,
    price: Decimal,
}

/// The latest price of every coin that trades against USDT.
pub async fn usdt_prices(client: &Client) -> Result<HashMap<String, Decimal>, ProviderError> {
    let prices: Vec<PairPrice> = fetch_json(client.get(PRICES_URL)).await?;
    Ok(prices
        .into_iter()
        .filter_map(|item| Some((item.symbol.strip_suffix("USDT")?.to_owned(), item.price)))
        .collect())
}

#[derive(Deserialize)]
struct ExchangeInfo {
    symbols: Vec<Pair>,
}

#[derive(Deserialize)]
struct Pair {
    status: String,
    filters: Vec<Filter>,
}

#[derive(Deserialize)]
struct Filter {
    #[serde(rename = "tickSize")]
    tick_size: Option<Decimal>,
}

/// How many decimals a pair is priced in, or none when it is not trading.
pub async fn price_decimals(client: &Client, pair: &str) -> Result<Option<i16>, ProviderError> {
    let info = fetch_json(client.get(PAIR_URL).query(&[("symbol", pair)])).await?;
    Ok(trading_decimals(info))
}

fn trading_decimals(info: ExchangeInfo) -> Option<i16> {
    let pair = info.symbols.into_iter().find(|pair| pair.status == "TRADING")?;
    let tick = pair.filters.into_iter().find_map(|filter| filter.tick_size)?;
    i16::try_from(tick.normalize().scale().min(8)).ok()
}

/// Fetches every candle since `since`, following pages.
pub async fn fetch_candles(
    client: &Client,
    pair: &str,
    interval: Interval,
    since: DateTime<Utc>,
) -> Result<Vec<Candle>, ProviderError> {
    let mut candles: Vec<Candle> = Vec::new();
    let mut start = since.timestamp_millis();
    loop {
        let request = client.get(REST_URL).query(&[
            ("symbol", pair),
            ("interval", interval.as_str()),
            ("limit", &KLINE_LIMIT.to_string()),
            ("startTime", &start.to_string()),
        ]);
        let page: Vec<Kline> = fetch_json(request).await?;
        let complete = page.len() < KLINE_LIMIT;
        let next = page.last().map(|kline| kline.0 + 1);
        for kline in page {
            let candle = to_candle(kline)?;
            if candle.is_valid() {
                candles.push(candle);
            }
        }
        match next {
            Some(next) if !complete && next > start => start = next,
            _ => return Ok(candles),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_ticker() {
        let ticker =
            parse_ticker(include_str!("../../tests/fixtures/binance_ticker.json")).unwrap();
        assert_eq!(ticker.pair, "BTCUSDT");
        let quote = ticker.quote("BTC", Utc::now()).unwrap();
        assert_eq!(quote.price.to_string(), "49491.94");
        assert_eq!(quote.change_pct.unwrap().to_string(), "-0.475");
        assert_eq!(quote.as_of.timestamp_millis(), 1_798_218_055_017);
        assert!(!quote.delayed);
    }

    #[test]
    fn rejects_unrelated_messages() {
        assert!(parse_ticker(r#"{"result":null,"id":1}"#).is_err());
    }

    #[test]
    fn reads_the_decimals_of_a_trading_pair() {
        let json = include_str!("../../tests/fixtures/binance_exchange_info.json");
        assert_eq!(trading_decimals(serde_json::from_str(json).unwrap()), Some(8));
        let halted = json.replace("\"TRADING\"", "\"BREAK\"");
        assert_eq!(trading_decimals(serde_json::from_str(&halted).unwrap()), None);
    }

    #[test]
    fn parses_klines() {
        let json = include_str!("../../tests/fixtures/binance_klines.json");
        let klines: Vec<Kline> = serde_json::from_str(json).unwrap();
        let candles: Vec<Candle> = klines.into_iter().map(|k| to_candle(k).unwrap()).collect();
        assert_eq!(candles.len(), 3);
        assert!(candles.iter().all(Candle::is_valid));
        assert_eq!((candles[1].open_time - candles[0].open_time).num_minutes(), 5);
    }
}
