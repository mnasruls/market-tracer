use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc, Weekday};
use chrono_tz::{America::New_York, Asia::Jakarta, Tz};
use serde::{Deserialize, Serialize};

use super::holidays;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Market {
    Idx,
    Nasdaq,
    Crypto,
    Gold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Session {
    pub open: DateTime<Utc>,
    pub close: DateTime<Utc>,
}

impl TryFrom<String> for Market {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "idx" => Ok(Self::Idx),
            "nasdaq" => Ok(Self::Nasdaq),
            "crypto" => Ok(Self::Crypto),
            "gold" => Ok(Self::Gold),
            _ => Err(format!("unknown market: {value}")),
        }
    }
}

impl Market {
    pub const ALL: [Self; 4] = [Self::Idx, Self::Nasdaq, Self::Gold, Self::Crypto];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idx => "idx",
            Self::Nasdaq => "nasdaq",
            Self::Crypto => "crypto",
            Self::Gold => "gold",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Idx => "Indonesia Stock Exchange",
            // NYSE and the other US exchanges keep the same hours and holidays.
            Self::Nasdaq => "US stock exchanges",
            Self::Crypto => "Crypto",
            Self::Gold => "Gold",
        }
    }

    pub fn timezone(self) -> Tz {
        match self {
            Self::Idx => Jakarta,
            Self::Nasdaq | Self::Gold => New_York,
            Self::Crypto => Tz::UTC,
        }
    }

    /// Trading sessions belonging to one local trade date.
    fn sessions_on(self, date: NaiveDate) -> Vec<Session> {
        let weekend = matches!(date.weekday(), Weekday::Sat | Weekday::Sun);
        let friday = date.weekday() == Weekday::Fri;
        match self {
            Self::Crypto => self.session(date, (0, 0), date.succ_opt().unwrap_or(date), (0, 0)),
            _ if weekend => None,
            Self::Idx if holidays::is_idx_holiday(date) => None,
            Self::Idx => {
                let (pause, resume) =
                    if friday { ((11, 30), (14, 0)) } else { ((12, 0), (13, 30)) };
                return [
                    self.session(date, (9, 0), date, pause),
                    self.session(date, resume, date, (16, 0)),
                ]
                .into_iter()
                .flatten()
                .collect();
            }
            Self::Nasdaq if holidays::is_nasdaq_holiday(date) => None,
            Self::Nasdaq => {
                let close = if holidays::is_nasdaq_early_close(date) { (13, 0) } else { (16, 0) };
                self.session(date, (9, 30), date, close)
            }
            Self::Gold if holidays::is_gold_holiday(date) => None,
            // Trades from the previous evening, with a one-hour daily break.
            Self::Gold => self.session(date.pred_opt().unwrap_or(date), (18, 0), date, (17, 0)),
        }
        .into_iter()
        .collect()
    }

    fn session(
        self,
        open_date: NaiveDate,
        open: (u32, u32),
        close_date: NaiveDate,
        close: (u32, u32),
    ) -> Option<Session> {
        let to_utc = |date: NaiveDate, (hour, minute): (u32, u32)| {
            let local = date.and_time(NaiveTime::from_hms_opt(hour, minute, 0)?);
            Some(self.timezone().from_local_datetime(&local).earliest()?.to_utc())
        };
        Some(Session { open: to_utc(open_date, open)?, close: to_utc(close_date, close)? })
    }

    pub fn trades_on(self, date: NaiveDate) -> bool {
        !self.sessions_on(date).is_empty()
    }

    /// Sessions overlapping `[from, to)`, with back-to-back sessions merged.
    pub fn sessions_between(self, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<Session> {
        let first = from.with_timezone(&self.timezone()).date_naive() - TimeDelta::days(1);
        let last = to.with_timezone(&self.timezone()).date_naive() + TimeDelta::days(1);
        let mut merged: Vec<Session> = Vec::new();
        for session in first
            .iter_days()
            .take_while(|date| *date <= last)
            .flat_map(|date| self.sessions_on(date))
            .filter(|session| session.close > from && session.open < to)
        {
            match merged.last_mut() {
                Some(previous) if previous.close == session.open => previous.close = session.close,
                _ => merged.push(session),
            }
        }
        merged
    }

    pub fn current_session(self, now: DateTime<Utc>) -> Option<Session> {
        self.sessions_between(now, now + TimeDelta::seconds(1))
            .into_iter()
            .find(|session| session.open <= now && now < session.close)
    }

    /// True during a session and shortly after it, so that delayed closing
    /// prices are still collected at full speed.
    pub fn is_active(self, now: DateTime<Utc>) -> bool {
        !self.sessions_between(now - TimeDelta::minutes(30), now + TimeDelta::seconds(1)).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utc(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    fn is_open(market: Market, at: &str) -> bool {
        market.current_session(utc(at)).is_some()
    }

    #[test]
    fn idx_observes_the_midday_break() {
        // Monday 28 December 2026, WIB is UTC+7.
        assert!(!is_open(Market::Idx, "2026-12-28T01:59:59Z"));
        assert!(is_open(Market::Idx, "2026-12-28T02:00:00Z"));
        assert!(!is_open(Market::Idx, "2026-12-28T05:30:00Z"));
        assert!(is_open(Market::Idx, "2026-12-28T06:30:00Z"));
        assert!(!is_open(Market::Idx, "2026-12-28T09:00:00Z"));
    }

    #[test]
    fn idx_has_a_longer_break_on_friday() {
        // Friday 8 January 2027.
        assert!(!is_open(Market::Idx, "2027-01-08T04:30:00Z"));
        assert!(!is_open(Market::Idx, "2027-01-08T06:45:00Z"));
        assert!(is_open(Market::Idx, "2027-01-08T07:00:00Z"));
    }

    #[test]
    fn exchanges_close_on_holidays_and_weekends() {
        assert!(!is_open(Market::Idx, "2026-12-25T03:00:00Z"));
        assert!(!is_open(Market::Idx, "2026-12-26T03:00:00Z"));
        assert!(!is_open(Market::Nasdaq, "2026-12-25T16:00:00Z"));
        assert!(!is_open(Market::Gold, "2026-12-25T16:00:00Z"));
        assert!(is_open(Market::Crypto, "2026-12-25T16:00:00Z"));
    }

    #[test]
    fn nasdaq_follows_daylight_saving_and_early_closes() {
        assert!(!is_open(Market::Nasdaq, "2027-01-04T14:00:00Z"));
        assert!(is_open(Market::Nasdaq, "2027-07-06T14:00:00Z"));
        assert!(is_open(Market::Nasdaq, "2026-12-24T17:59:00Z"));
        assert!(!is_open(Market::Nasdaq, "2026-12-24T18:00:00Z"));
    }

    #[test]
    fn gold_opens_sunday_evening_and_breaks_daily() {
        // 17:00 to 18:00 New York is 22:00 to 23:00 UTC in winter.
        assert!(!is_open(Market::Gold, "2026-12-27T22:30:00Z"));
        assert!(is_open(Market::Gold, "2026-12-27T23:00:00Z"));
        assert!(!is_open(Market::Gold, "2026-12-28T22:30:00Z"));
    }

    #[test]
    fn crypto_sessions_merge_into_one() {
        let sessions = Market::Crypto
            .sessions_between(utc("2026-12-25T17:00:00Z"), utc("2026-12-26T17:00:00Z"));
        assert_eq!(sessions.len(), 1);
    }

    #[test]
    fn market_stays_active_just_after_the_close() {
        assert!(Market::Idx.is_active(utc("2026-12-28T09:20:00Z")));
        assert!(!Market::Idx.is_active(utc("2026-12-28T09:31:00Z")));
    }
}
