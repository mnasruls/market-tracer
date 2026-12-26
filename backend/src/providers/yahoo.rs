use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, TimeDelta, TimeZone, Utc};
use reqwest::Client;
use rust_decimal::{Decimal, prelude::FromPrimitive};
use serde::Deserialize;

use super::{ProviderError, decimal, http::fetch_json};
use crate::domain::{
    candle::{Candle, Interval},
    instrument::Instrument,
    listing::Listing,
    quote::{ChangeBasis, PriceBasis, Quote, Source, change_from},
};

const BASE_URL: &str = "https://query1.finance.yahoo.com/v8/finance/chart/";

#[derive(Deserialize)]
struct Response {
    chart: ChartEnvelope,
}

#[derive(Deserialize)]
struct ChartEnvelope {
    result: Option<Vec<Chart>>,
}

#[derive(Debug, Deserialize)]
pub struct Chart {
    meta: Meta,
    #[serde(default)]
    timestamp: Vec<i64>,
    indicators: Indicators,
    #[serde(default)]
    events: Events,
}

#[derive(Debug, Default, Deserialize)]
struct Events {
    #[serde(default)]
    dividends: BTreeMap<String, Dividend>,
}

#[derive(Debug, Deserialize)]
struct Dividend {
    amount: f64,
    date: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    regular_market_price: f64,
    regular_market_time: i64,
    regular_market_change_percent: Option<f64>,
    regular_market_day_high: Option<f64>,
    regular_market_day_low: Option<f64>,
    regular_market_volume: Option<u64>,
    chart_previous_close: Option<f64>,
    gmtoffset: i64,
    symbol: Option<String>,
    exchange_name: Option<String>,
    instrument_type: Option<String>,
    long_name: Option<String>,
    short_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Indicators {
    quote: Vec<Bars>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Bars {
    open: Vec<Option<f64>>,
    high: Vec<Option<f64>>,
    low: Vec<Option<f64>>,
    close: Vec<Option<f64>>,
    volume: Vec<Option<u64>>,
}

/// `range` is a Yahoo range such as `1d`, `1mo`, or `5y`.
pub async fn fetch_chart(
    client: &Client,
    symbol: &str,
    interval: Interval,
    range: &str,
) -> Result<Chart, ProviderError> {
    let url = format!("{BASE_URL}{symbol}");
    let request = client.get(url).query(&[("interval", interval.as_str()), ("range", range)]);
    first_chart(fetch_json(request).await?)
}

/// Rupiah per dollar at the close of a date, or of the last trading day before.
/// Rounded to whole Rupiah.
pub async fn usd_idr_on(client: &Client, date: NaiveDate) -> Result<Decimal, ProviderError> {
    let midnight = date.and_time(chrono::NaiveTime::MIN).and_utc();
    // Two weeks covers the longest gap between trading days.
    let start = (midnight - TimeDelta::days(14)).timestamp().to_string();
    let end = (midnight + TimeDelta::days(1)).timestamp().to_string();
    let request = client.get(format!("{BASE_URL}IDR=X")).query(&[
        ("interval", "1d"),
        ("period1", &start),
        ("period2", &end),
    ]);
    first_chart(fetch_json(request).await?)?
        .close_on(date)
        .map(|rate| rate.round())
        .filter(|rate| *rate > Decimal::ZERO)
        .ok_or(ProviderError::Data("no rate near that date"))
}

/// Ex-dates and amounts per share over five years. Yahoo lists a dividend only
/// once its ex-date has arrived.
pub async fn dividends(
    client: &Client,
    symbol: &str,
) -> Result<Vec<(NaiveDate, Decimal)>, ProviderError> {
    let request = client.get(format!("{BASE_URL}{symbol}")).query(&[
        ("interval", "1d"),
        ("range", "5y"),
        ("events", "div"),
    ]);
    Ok(first_chart(fetch_json(request).await?)?.dividends())
}

fn first_chart(response: Response) -> Result<Chart, ProviderError> {
    response
        .chart
        .result
        .and_then(|charts| charts.into_iter().next())
        .ok_or(ProviderError::Data("Yahoo returned no chart"))
}

impl Chart {
    /// What the chart is about.
    pub fn listing(&self) -> Option<Listing> {
        Some(Listing {
            id: self.meta.symbol.clone()?,
            exchange: self.meta.exchange_name.clone()?,
            kind: self.meta.instrument_type.clone()?,
            long_name: self.meta.long_name.clone(),
            short_name: self.meta.short_name.clone(),
        })
    }

    /// The price without rounding. Some coins cost far less than a cent.
    pub fn exact_price(&self) -> Option<Decimal> {
        Decimal::from_f64(self.meta.regular_market_price)
    }

    pub fn price(&self) -> Option<Decimal> {
        decimal(self.meta.regular_market_price)
    }

    pub fn change_pct(&self) -> Option<Decimal> {
        self.meta.regular_market_change_percent.and_then(decimal)
    }

    /// Absolute and percentage change since the previous close.
    ///
    /// `chartPreviousClose` is only yesterday's close for a one-day range, and
    /// even then it can already have rolled over to today's. The percentage
    /// field is reliable, so the close is used only when both agree.
    fn change(&self, price: Decimal) -> Option<(Decimal, Decimal)> {
        let from_close = self
            .meta
            .chart_previous_close
            .and_then(decimal)
            .and_then(|close| change_from(price, close));
        let Some(pct) = self.change_pct() else {
            return from_close;
        };
        if let Some((change, close_pct)) = from_close
            && (close_pct - pct).abs() <= Decimal::new(2, 2)
        {
            return Some((change, close_pct));
        }
        let previous = price.checked_div(Decimal::ONE + pct / Decimal::ONE_HUNDRED)?;
        Some(((price - previous).round_dp(2), pct))
    }

    fn dividends(&self) -> Vec<(NaiveDate, Decimal)> {
        let read = |paid: &Dividend| {
            let local = unix(paid.date + self.meta.gmtoffset).ok()?;
            Some((
                local.date_naive(),
                decimal(paid.amount).filter(|amount| *amount > Decimal::ZERO)?,
            ))
        };
        self.events.dividends.values().filter_map(read).collect()
    }

    /// The last daily close on or before a date, for a currency pair.
    fn close_on(&self, date: NaiveDate) -> Option<Decimal> {
        let closes = &self.indicators.quote.first()?.close;
        let mut days = self.timestamp.iter().zip(closes).filter_map(|(&time, close)| {
            // Days start at midnight in London, which is 23:00 UTC in summer.
            let day = (unix(time).ok()? + TimeDelta::hours(12)).date_naive();
            (day <= date).then_some((*close)?)
        });
        days.next_back().and_then(decimal)
    }

    /// Builds a quote. The chart must have been fetched with a one-day range.
    pub fn quote(
        &self,
        instrument: &Instrument,
        now: DateTime<Utc>,
    ) -> Result<Quote, ProviderError> {
        let meta = &self.meta;
        let price = self.price().ok_or(ProviderError::Data("Yahoo price is not a number"))?;
        let change = self.change(price);
        Ok(Quote {
            symbol: instrument.symbol.clone(),
            market: instrument.market,
            price,
            change: change.map(|(value, _)| value),
            change_pct: change.map(|(_, pct)| pct),
            change_basis: ChangeBasis::PreviousClose,
            day_high: meta.regular_market_day_high.and_then(decimal),
            day_low: meta.regular_market_day_low.and_then(decimal),
            volume: meta.regular_market_volume.map(Decimal::from),
            converted: None,
            source: Source::Yahoo,
            price_basis: PriceBasis::Spot,
            delayed: true,
            as_of: unix(meta.regular_market_time)?,
            received_at: now,
        })
    }

    /// Candles on clean time boundaries.
    ///
    /// Yahoo stamps the newest bar with the last trade time, which would
    /// otherwise create a duplicate of the same period on every fetch.
    pub fn candles(&self, interval: Interval) -> Vec<Candle> {
        let Some(bars) = self.indicators.quote.first() else {
            return Vec::new();
        };
        let mut candles: BTreeMap<i64, Candle> = BTreeMap::new();
        for (index, &timestamp) in self.timestamp.iter().enumerate() {
            let open_time = match interval {
                Interval::FiveMinutes => timestamp - timestamp.rem_euclid(300),
                Interval::Day => {
                    let local = timestamp + self.meta.gmtoffset;
                    local - local.rem_euclid(86_400)
                }
            };
            let Some(candle) = bars.candle(index, open_time) else { continue };
            let newest = index + 1 == self.timestamp.len();
            if interval == Interval::FiveMinutes && newest && candle.volume.is_zero() {
                // A placeholder, sometimes holding an after-hours price.
                continue;
            }
            candles
                .entry(open_time)
                .and_modify(|existing| {
                    existing.high = existing.high.max(candle.high);
                    existing.low = existing.low.min(candle.low);
                    existing.close = candle.close;
                    existing.volume = existing.volume.max(candle.volume);
                })
                .or_insert(candle);
        }
        candles.into_values().collect()
    }
}

impl Bars {
    /// Yahoo uses nulls for periods without trades; those are skipped.
    fn candle(&self, index: usize, open_time: i64) -> Option<Candle> {
        let read = |values: &[Option<f64>]| values.get(index).copied().flatten().and_then(decimal);
        let candle = Candle {
            open_time: unix(open_time).ok()?,
            open: read(&self.open)?,
            high: read(&self.high)?,
            low: read(&self.low)?,
            close: read(&self.close)?,
            volume: self.volume.get(index).copied().flatten().unwrap_or(0).into(),
        };
        candle.is_valid().then_some(candle)
    }
}

fn unix(seconds: i64) -> Result<DateTime<Utc>, ProviderError> {
    Utc.timestamp_opt(seconds, 0).single().ok_or(ProviderError::Data("invalid timestamp"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::instrument::tests::bbri;

    fn chart(json: &str) -> Chart {
        first_chart(serde_json::from_str(json).unwrap()).unwrap()
    }

    #[test]
    fn parses_a_stock_quote() {
        let chart = chart(include_str!("../../tests/fixtures/yahoo_bbri_5m.json"));
        let quote = chart.quote(&bbri(), Utc::now()).unwrap();
        assert_eq!(quote.price, 2990.into());
        assert_eq!(quote.change, Some(20.into()));
        assert_eq!(quote.change_pct, Some(Decimal::new(673, 3)));
        assert_eq!(quote.volume, Some(143_867_200.into()));
        assert!(quote.delayed);
    }

    #[test]
    fn describes_the_listing() {
        let telkom = chart(include_str!("../../tests/fixtures/yahoo_tlkm.json"));
        let listing = telkom.listing().unwrap();
        assert_eq!((listing.id.as_str(), listing.exchange.as_str()), ("TLKM.JK", "JKT"));
        assert_eq!(listing.name(), "Telkom Indonesia");
        let pepe = chart(include_str!("../../tests/fixtures/yahoo_pepe.json"));
        assert_eq!(pepe.exact_price().unwrap().to_string(), "0.00000389");
    }

    #[test]
    fn ignores_a_previous_close_from_a_longer_range() {
        // The five-day fixture carries 2860, the close before the range.
        let chart = chart(include_str!("../../tests/fixtures/yahoo_bbri_1d.json"));
        let (change, pct) = chart.change(2990.into()).unwrap();
        assert_eq!(pct, Decimal::new(673, 3));
        assert_eq!(change.round(), 20.into());
    }

    #[test]
    fn ignores_a_previous_close_that_already_rolled_over() {
        let chart = chart(include_str!("../../tests/fixtures/yahoo_gold_futures.json"));
        assert_eq!(chart.meta.chart_previous_close, Some(chart.meta.regular_market_price));
        let (_, pct) = chart.change(chart.price().unwrap()).unwrap();
        assert_eq!(pct, Decimal::new(777, 3));
    }

    #[test]
    fn daily_candles_use_the_local_trading_date() {
        let chart = chart(include_str!("../../tests/fixtures/yahoo_bbri_1d.json"));
        let candles = chart.candles(Interval::Day);
        assert_eq!(candles.len(), 5);
        let last = candles.last().unwrap();
        assert_eq!(last.open_time.to_rfc3339(), "2026-12-23T00:00:00+00:00");
        assert_eq!(last.close, 2990.into());
    }

    #[test]
    fn merges_the_live_bar_and_skips_nulls() {
        let chart = chart(
            r#"{"chart":{"result":[{
                "meta":{"regularMarketPrice":12.0,"regularMarketTime":700,"gmtoffset":0},
                "timestamp":[300,600,700],
                "indicators":{"quote":[{
                    "open":[null,10.0,11.0],"high":[null,11.0,13.0],"low":[null,9.0,11.0],
                    "close":[null,11.0,12.0],"volume":[null,5,7]}]}}]}}"#,
        );
        let candles = chart.candles(Interval::FiveMinutes);
        assert_eq!(candles.len(), 1);
        assert_eq!(candles[0].open_time.timestamp(), 600);
        assert_eq!(candles[0].open, 10.into());
        assert_eq!(candles[0].high, 13.into());
        assert_eq!(candles[0].close, 12.into());
    }

    #[test]
    fn drops_a_trailing_bar_without_volume() {
        let chart = chart(
            r#"{"chart":{"result":[{
                "meta":{"regularMarketPrice":11.0,"regularMarketTime":600,"gmtoffset":0},
                "timestamp":[300,600],
                "indicators":{"quote":[{
                    "open":[10.0,11.0],"high":[11.0,12.0],"low":[9.0,11.0],
                    "close":[11.0,12.0],"volume":[5,0]}]}}]}}"#,
        );
        let candles = chart.candles(Interval::FiveMinutes);
        assert_eq!(candles.len(), 1);
        assert_eq!(candles[0].close, 11.into());
    }

    #[test]
    fn reports_unknown_symbols_as_errors() {
        let json = include_str!("../../tests/fixtures/yahoo_error.json");
        assert!(first_chart(serde_json::from_str(json).unwrap()).is_err());
    }

    #[test]
    fn finds_the_rate_on_or_before_a_date_in_summer() {
        let json = include_str!("../../tests/fixtures/yahoo_usd_idr_july.json");
        let chart = first_chart(serde_json::from_str(json).unwrap()).unwrap();
        let on = |date: &str| chart.close_on(date.parse().unwrap());
        let friday = Some(18_125.into());
        assert_eq!(on("2026-07-10"), friday);
        assert_eq!(on("2026-07-12"), friday, "Sunday uses Friday");
        assert_eq!(on("2026-07-13"), Some(18_065.into()));
        assert_eq!(on("2026-07-15"), Some(18_157.into()));
        assert_eq!(on("2020-01-01"), None);
    }

    #[test]
    fn reads_dividends() {
        let json = include_str!("../../tests/fixtures/yahoo_nvda_dividends.json");
        let chart = first_chart(serde_json::from_str(json).unwrap()).unwrap();
        let paid = chart.dividends();
        assert_eq!(paid.len(), 3);
        assert_eq!(paid[2], ("2026-12-02".parse().unwrap(), Decimal::new(25, 2)));
    }
}
