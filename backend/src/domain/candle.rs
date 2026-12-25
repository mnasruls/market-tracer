use std::time::Duration;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize, Serializer};

use super::market::Market;

#[derive(Debug, Clone, PartialEq, sqlx::FromRow, Serialize)]
pub struct Candle {
    #[serde(rename = "time", serialize_with = "unix_seconds")]
    pub open_time: DateTime<Utc>,
    pub open: Decimal,
    pub high: Decimal,
    pub low: Decimal,
    pub close: Decimal,
    pub volume: Decimal,
}

fn unix_seconds<S: Serializer>(time: &DateTime<Utc>, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_i64(time.timestamp())
}

impl Candle {
    /// Rejects rows that would break charts or violate table constraints.
    pub fn is_valid(&self) -> bool {
        let zero = Decimal::ZERO;
        self.low > zero
            && self.low <= self.open.min(self.close)
            && self.high >= self.open.max(self.close)
            && self.volume >= zero
    }
}

/// Stored candle resolutions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interval {
    FiveMinutes,
    Day,
}

impl Interval {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FiveMinutes => "5m",
            Self::Day => "1d",
        }
    }
}

/// Chart ranges accepted by the API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Range {
    #[serde(rename = "1d")]
    Day,
    #[serde(rename = "1w")]
    Week,
    #[serde(rename = "1m")]
    Month,
    #[serde(rename = "1y")]
    Year,
    #[serde(rename = "5y")]
    FiveYears,
}

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

impl Range {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day => "1d",
            Self::Week => "1w",
            Self::Month => "1m",
            Self::Year => "1y",
            Self::FiveYears => "5y",
        }
    }

    pub fn source_interval(self) -> Interval {
        match self {
            Self::Day | Self::Week | Self::Month => Interval::FiveMinutes,
            Self::Year | Self::FiveYears => Interval::Day,
        }
    }

    /// Width of each returned candle.
    pub fn bin(self) -> Duration {
        Duration::from_secs(match self {
            Self::Day => 5 * MINUTE,
            Self::Week => 30 * MINUTE,
            Self::Month => HOUR,
            Self::Year => DAY,
            Self::FiveYears => 7 * DAY,
        })
    }

    /// How far back to look from the newest candle.
    ///
    /// For stock exchanges a one-day chart means "the latest session". Twelve
    /// hours covers a full session but never reaches the previous close.
    pub fn window(self, market: Market) -> Duration {
        Duration::from_secs(match self {
            Self::Day if matches!(market, Market::Idx | Market::Nasdaq) => 12 * HOUR,
            Self::Day => DAY,
            Self::Week => 7 * DAY,
            Self::Month => 30 * DAY,
            Self::Year => 365 * DAY,
            Self::FiveYears => 5 * 365 * DAY,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candle(open: i64, high: i64, low: i64, close: i64) -> Candle {
        Candle {
            open_time: DateTime::UNIX_EPOCH,
            open: open.into(),
            high: high.into(),
            low: low.into(),
            close: close.into(),
            volume: 1.into(),
        }
    }

    #[test]
    fn validates_price_bounds() {
        assert!(candle(10, 12, 9, 11).is_valid());
        assert!(!candle(10, 10, 9, 11).is_valid(), "high below close");
        assert!(!candle(10, 12, 11, 11).is_valid(), "low above open");
        assert!(!candle(0, 1, 0, 1).is_valid(), "zero price");
    }

    #[test]
    fn serializes_time_as_unix_and_prices_as_strings() {
        let json = serde_json::to_value(candle(10, 12, 9, 11)).unwrap();
        assert_eq!(json["time"], 0);
        assert_eq!(json["open"], "10");
    }

    #[test]
    fn range_names_round_trip() {
        for range in [Range::Day, Range::Week, Range::Month, Range::Year, Range::FiveYears] {
            let json = serde_json::to_string(&range).unwrap();
            assert_eq!(json, format!("\"{}\"", range.as_str()));
        }
        assert!(serde_json::from_str::<Range>("\"10y\"").is_err());
    }

    #[test]
    fn stock_day_window_excludes_the_previous_session() {
        assert_eq!(Range::Day.window(Market::Idx).as_secs(), 12 * HOUR);
        assert_eq!(Range::Day.window(Market::Crypto).as_secs(), DAY);
    }
}
