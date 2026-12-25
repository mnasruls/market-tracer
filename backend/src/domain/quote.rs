use chrono::{DateTime, TimeDelta, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::market::Market;

/// Grams per troy ounce.
pub const GRAMS_PER_OUNCE: Decimal = Decimal::from_parts(311_034_768, 0, 0, false, 7);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Binance,
    Hyperliquid,
    Yahoo,
    GoldApi,
}

/// What kind of price this is. A fallback source may use another basis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceBasis {
    Spot,
    Perpetual,
}

/// What `change` and `change_pct` are measured against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeBasis {
    PreviousClose,
    Rolling24h,
    /// Percentage move of COMEX futures, used because spot has no free reference.
    FuturesPreviousClose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Live,
    Delayed,
    Closed,
    Stale,
}

/// The price expressed in another currency and unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Converted {
    pub price: Decimal,
    pub currency: String,
    pub unit: String,
    pub rate: Decimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quote {
    pub symbol: String,
    pub market: Market,
    pub price: Decimal,
    pub change: Option<Decimal>,
    pub change_pct: Option<Decimal>,
    pub change_basis: ChangeBasis,
    pub day_high: Option<Decimal>,
    pub day_low: Option<Decimal>,
    pub volume: Option<Decimal>,
    pub converted: Option<Converted>,
    pub source: Source,
    pub price_basis: PriceBasis,
    /// True when the source itself publishes late prices.
    pub delayed: bool,
    pub as_of: DateTime<Utc>,
    pub received_at: DateTime<Utc>,
}

const MAX_CLOCK_SKEW: TimeDelta = TimeDelta::seconds(60);
/// Covers the source delay plus polling, right after a session opens.
const OPENING_GRACE: TimeDelta = TimeDelta::minutes(20);

impl Quote {
    pub fn is_valid(&self) -> bool {
        self.price > Decimal::ZERO && self.as_of <= self.received_at + MAX_CLOCK_SKEW
    }

    pub fn status(&self, now: DateTime<Utc>) -> Status {
        let silence = now - self.received_at;
        let age = now - self.as_of;
        let healthy = if self.delayed { Status::Delayed } else { Status::Live };

        if self.market == Market::Crypto {
            return if age > TimeDelta::seconds(60) { Status::Stale } else { healthy };
        }
        let Some(session) = self.market.current_session(now) else {
            return if silence > TimeDelta::minutes(45) { Status::Stale } else { Status::Closed };
        };
        if silence > TimeDelta::minutes(5) {
            return Status::Stale;
        }
        if now - session.open < OPENING_GRACE {
            return healthy;
        }
        let zone = self.market.timezone();
        let traded_today =
            self.as_of.with_timezone(&zone).date_naive() == now.with_timezone(&zone).date_naive();
        if matches!(self.market, Market::Idx | Market::Nasdaq) && !traded_today {
            // The source answers but nothing traded: a closure missing from our calendar.
            return Status::Closed;
        }
        let limit = if self.delayed { TimeDelta::minutes(30) } else { TimeDelta::minutes(5) };
        if age > limit { Status::Stale } else { healthy }
    }
}

/// Change from `reference` to `price` as an absolute value and a percentage.
pub fn change_from(price: Decimal, reference: Decimal) -> Option<(Decimal, Decimal)> {
    if reference <= Decimal::ZERO {
        return None;
    }
    let change = price - reference;
    Some((change, (change / reference * Decimal::ONE_HUNDRED).round_dp(3)))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn sample(symbol: &str, market: Market, delayed: bool, at: &str) -> Quote {
        let time = at.parse().unwrap();
        Quote {
            symbol: symbol.into(),
            market,
            price: 100.into(),
            change: None,
            change_pct: None,
            change_basis: ChangeBasis::PreviousClose,
            day_high: None,
            day_low: None,
            volume: None,
            converted: None,
            source: if market == Market::Crypto { Source::Binance } else { Source::Yahoo },
            price_basis: PriceBasis::Spot,
            delayed,
            as_of: time,
            received_at: time,
        }
    }

    fn status(quote: &Quote, now: &str) -> Status {
        quote.status(now.parse().unwrap())
    }

    #[test]
    fn delayed_source_is_never_live() {
        let mut quote = sample("BBRI", Market::Idx, true, "2026-12-28T03:00:00Z");
        quote.received_at = "2026-12-28T03:10:00Z".parse().unwrap();
        assert_eq!(status(&quote, "2026-12-28T03:10:10Z"), Status::Delayed);
    }

    #[test]
    fn yesterdays_price_is_not_stale_right_after_the_open() {
        let mut quote = sample("BBRI", Market::Idx, true, "2026-12-28T09:00:00Z");
        quote.received_at = "2026-12-29T02:05:00Z".parse().unwrap();
        assert_eq!(status(&quote, "2026-12-29T02:05:10Z"), Status::Delayed);
    }

    #[test]
    fn no_trades_today_means_closed() {
        let mut quote = sample("BBRI", Market::Idx, true, "2026-12-28T09:00:00Z");
        quote.received_at = "2026-12-29T03:00:00Z".parse().unwrap();
        assert_eq!(status(&quote, "2026-12-29T03:00:10Z"), Status::Closed);
    }

    #[test]
    fn silence_during_a_session_is_stale() {
        let quote = sample("BBRI", Market::Idx, true, "2026-12-28T03:00:00Z");
        assert_eq!(status(&quote, "2026-12-28T03:06:00Z"), Status::Stale);
    }

    #[test]
    fn closed_market_reports_closed_until_the_source_goes_silent() {
        let mut quote = sample("BBRI", Market::Idx, true, "2026-12-23T09:00:00Z");
        quote.received_at = "2026-12-25T05:00:00Z".parse().unwrap();
        assert_eq!(status(&quote, "2026-12-25T05:14:00Z"), Status::Closed);
        assert_eq!(status(&quote, "2026-12-25T06:00:00Z"), Status::Stale);
    }

    #[test]
    fn crypto_goes_stale_after_a_minute() {
        let quote = sample("BTC", Market::Crypto, false, "2026-12-26T03:00:00Z");
        assert_eq!(status(&quote, "2026-12-26T03:00:30Z"), Status::Live);
        assert_eq!(status(&quote, "2026-12-26T03:01:01Z"), Status::Stale);
    }

    #[test]
    fn rejects_impossible_quotes() {
        let mut quote = sample("BTC", Market::Crypto, false, "2026-12-26T03:00:00Z");
        assert!(quote.is_valid());
        quote.price = Decimal::ZERO;
        assert!(!quote.is_valid());
        quote.price = 1.into();
        quote.as_of += TimeDelta::minutes(5);
        assert!(!quote.is_valid());
    }

    #[test]
    fn computes_change() {
        let (change, pct) = change_from(2990.into(), 2970.into()).unwrap();
        assert_eq!(change, 20.into());
        assert_eq!(pct.to_string(), "0.673");
        assert!(change_from(1.into(), Decimal::ZERO).is_none());
    }
}
