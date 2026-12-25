//! Scheduled dates that often move prices, and when to be reminded of them.

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};
use chrono_tz::{America::New_York, Asia::Jakarta};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::{alert::format_price, instrument::Instrument, market::Market};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Fed,
    BankIndonesia,
    /// The ex-date: shares bought from this day on miss the dividend.
    Dividend,
    Earnings,
}

impl Kind {
    /// Published a year ahead, so a year without them means missing data.
    pub const YEARLY: [Self; 2] = [Self::Fed, Self::BankIndonesia];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fed => "fed",
            Self::BankIndonesia => "bank_indonesia",
            Self::Dividend => "dividend",
            Self::Earnings => "earnings",
        }
    }

    /// Whether a market-wide event matters for assets on this market.
    pub fn concerns(self, market: Market) -> bool {
        self != Self::BankIndonesia || market == Market::Idx
    }
}

impl TryFrom<String> for Kind {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "fed" => Ok(Self::Fed),
            "bank_indonesia" => Ok(Self::BankIndonesia),
            "dividend" => Ok(Self::Dividend),
            "earnings" => Ok(Self::Earnings),
            _ => Err(format!("unknown event kind: {value}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct Event {
    #[sqlx(try_from = "String")]
    pub kind: Kind,
    pub symbol: Option<String>,
    /// The date where the event takes place.
    #[sqlx(rename = "event_date")]
    pub date: NaiveDate,
    pub amount: Option<Decimal>,
    pub confirmed: bool,
    pub source: String,
    pub url: Option<String>,
}

impl Event {
    /// The exact time, where it is fixed. The Fed publishes at 14:00 in
    /// Washington, which is already the next day in Indonesia.
    pub fn at(&self) -> Option<DateTime<Utc>> {
        let time = NaiveTime::from_hms_opt(14, 0, 0)?;
        (self.kind == Kind::Fed)
            .then(|| New_York.from_local_datetime(&self.date.and_time(time)).earliest())?
            .map(|time| time.to_utc())
    }

    pub fn is_upcoming(&self, now: DateTime<Utc>) -> bool {
        self.at().map_or(self.date >= jakarta_date(now), |at| at > now)
    }

    /// For dividends, the last trading day before the ex-date.
    pub fn last_day_to_buy(&self, market: Market) -> Option<NaiveDate> {
        if self.kind != Kind::Dividend {
            return None;
        }
        std::iter::successors(self.date.pred_opt(), NaiveDate::pred_opt)
            .take(30)
            .find(|day| market.trades_on(*day))
    }

    /// Reminders go out from 09:00 in Jakarta on the day before, or on the last
    /// day to buy before a dividend, until the event has begun. The window lets
    /// a computer that was asleep catch up.
    pub fn is_reminder_due(&self, market: Option<Market>, now: DateTime<Utc>) -> bool {
        let day = self.at().map_or(self.date, jakarta_date);
        let from = match market.and_then(|market| self.last_day_to_buy(market)) {
            Some(last_day) => last_day,
            None => day - TimeDelta::days(1),
        };
        let morning = NaiveTime::from_hms_opt(9, 0, 0).unwrap_or_default();
        let local = now.with_timezone(&Jakarta).naive_local();
        let begun = match self.kind {
            Kind::Dividend => local.date() >= self.date,
            _ => !self.is_upcoming(now),
        };
        local >= from.and_time(morning) && !begun
    }

    /// What happens and when, such as "Bank Indonesia interest rate decision"
    /// and "Wed 20 Jan".
    pub fn describe(&self, item: Option<&Instrument>) -> (String, String) {
        let name = item.map(|item| format!("{} ({})", item.name, item.symbol)).unwrap_or_default();
        let what = match self.kind {
            Kind::Fed => "US Federal Reserve interest rate decision".into(),
            Kind::BankIndonesia => "Bank Indonesia interest rate decision".into(),
            Kind::Dividend => format!("{name} goes ex-dividend"),
            Kind::Earnings => format!("{name} reports earnings"),
        };
        let mut when = match self.at() {
            Some(at) => at.with_timezone(&Jakarta).format("%a %-d %b, %H:%M WIB").to_string(),
            None => self.date.format("%a %-d %b").to_string(),
        };
        if item.is_some_and(|item| item.market == Market::Nasdaq) {
            when += " in New York";
        }
        if !self.confirmed {
            when += " (estimated date)";
        }
        (what, when)
    }

    /// Plain text for Telegram.
    pub fn reminder(&self, item: Option<&Instrument>) -> String {
        let (what, when) = self.describe(item);
        let mut lines = vec![format!("Coming up: {what}"), when];
        if let (Some(amount), Some(item)) = (self.amount, item) {
            let decimals = item.price_decimals.max(amount.normalize().scale() as i16);
            lines.push(format!(
                "Dividend: {} a share",
                format_price(amount, &item.currency, decimals)
            ));
        }
        if let Some(day) = item.and_then(|item| self.last_day_to_buy(item.market)) {
            lines.push(format!("Last trading day that includes it: {}", day.format("%a %-d %b")));
        }
        lines.push(format!("Source: {}", self.source));
        lines.push("Information only, not financial advice.".into());
        lines.join("\n")
    }
}

pub fn jakarta_date(time: DateTime<Utc>) -> NaiveDate {
    time.with_timezone(&Jakarta).date_naive()
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Missing {
    pub kind: Kind,
    pub year: i32,
}

/// Yearly calendars that hold nothing for the year one or two months from now.
/// Next year is thus reported from November, and a year that is almost over no
/// longer matters.
pub fn missing_years(known: &[(Kind, i32)], today: NaiveDate) -> Vec<Missing> {
    let mut years = [30, 60].map(|days| (today + TimeDelta::days(days)).year()).to_vec();
    years.dedup();
    years
        .into_iter()
        .flat_map(|year| Kind::YEARLY.map(|kind| Missing { kind, year }))
        .filter(|missing| !known.contains(&(missing.kind, missing.year)))
        .collect()
}

/// Dates kept by hand in `data/events.csv`. Fields cannot contain commas.
pub fn from_file(text: &str) -> Result<Vec<Event>, String> {
    text.lines()
        .enumerate()
        .skip(1)
        .filter(|(_, line)| !line.is_empty())
        .map(|(index, line)| {
            parse(line).ok_or_else(|| format!("events.csv line {} is invalid", index + 1))
        })
        .collect()
}

fn parse(line: &str) -> Option<Event> {
    let fields: Vec<&str> = line.split(',').collect();
    let [date, kind, symbol, amount, confirmed, source, url] = fields[..] else { return None };
    let filled = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    Some(Event {
        kind: Kind::try_from(kind.to_owned()).ok()?,
        symbol: filled(symbol),
        date: date.parse().ok()?,
        amount: if amount.is_empty() { None } else { Some(amount.parse().ok()?) },
        confirmed: match confirmed {
            "yes" => true,
            "no" => false,
            _ => return None,
        },
        source: filled(source)?,
        url: Some(url.to_owned()).filter(|url| url.starts_with("https://")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::instrument::tests::bbri;

    pub const FILE: &str = include_str!("../data/events.csv");

    fn event(kind: Kind, symbol: Option<&str>, date: &str) -> Event {
        Event {
            kind,
            symbol: symbol.map(Into::into),
            date: date.parse().unwrap(),
            amount: None,
            confirmed: true,
            source: "Test".into(),
            url: None,
        }
    }

    fn at(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text).unwrap().to_utc()
    }

    #[test]
    fn our_file_is_valid_and_covers_bank_indonesia_in_2027() {
        let events = from_file(FILE).unwrap();
        let meetings: Vec<u32> = events
            .iter()
            .filter(|event| event.kind == Kind::BankIndonesia && event.date.year() == 2027)
            .map(|event| event.date.month())
            .collect();
        assert_eq!(meetings, (1..=12).collect::<Vec<_>>());
        for event in &events {
            assert_eq!(event.symbol.is_none(), Kind::YEARLY.contains(&event.kind));
            assert!(event.url.is_some());
        }
    }

    #[test]
    fn rejects_bad_lines() {
        for line in ["2027-13-01,fed,,,yes,X,", "2027-01-01,party,,,yes,X,", "2027-01-01,fed"] {
            assert!(from_file(&format!("header\n{line}")).is_err(), "{line}");
        }
    }

    #[test]
    fn fed_decisions_fall_on_the_next_day_in_jakarta() {
        let winter = event(Kind::Fed, None, "2027-01-27");
        assert_eq!(winter.at(), Some(at("2027-01-28T02:00:00+07:00")));
        let summer = event(Kind::Fed, None, "2027-06-09");
        assert_eq!(summer.at(), Some(at("2027-06-10T01:00:00+07:00")));
        assert!(winter.is_upcoming(at("2027-01-28T01:59:00+07:00")));
        assert!(!winter.is_upcoming(at("2027-01-28T02:00:00+07:00")));

        let due = |time| winter.is_reminder_due(None, at(time));
        assert!(!due("2027-01-27T08:59:00+07:00"));
        assert!(due("2027-01-27T09:00:00+07:00"));
        assert!(due("2027-01-28T01:00:00+07:00"));
        assert!(!due("2027-01-28T02:00:00+07:00"));
    }

    #[test]
    fn dividend_reminders_skip_weekends_and_holidays() {
        // 31 December and 1 January are holidays, then comes a weekend.
        let dividend = event(Kind::Dividend, Some("BBRI"), "2027-01-04");
        assert_eq!(dividend.last_day_to_buy(Market::Idx), "2026-12-30".parse().ok());
        let due = |time| dividend.is_reminder_due(Some(Market::Idx), at(time));
        assert!(!due("2026-12-29T20:00:00+07:00"));
        assert!(due("2026-12-30T09:00:00+07:00"));
        assert!(!due("2027-01-04T00:00:00+07:00"));
    }

    #[test]
    fn reminder_text_names_the_last_day_and_the_source() {
        let mut dividend = event(Kind::Dividend, Some("BBRI"), "2027-01-04");
        dividend.amount = Some(140.into());
        assert_eq!(
            dividend.reminder(Some(&bbri())),
            "Coming up: Bank Rakyat Indonesia (BBRI) goes ex-dividend\n\
             Mon 4 Jan\n\
             Dividend: Rp140 a share\n\
             Last trading day that includes it: Wed 30 Dec\n\
             Source: Test\n\
             Information only, not financial advice."
        );
        let mut earnings = event(Kind::Earnings, Some("NVDA"), "2027-02-24");
        earnings.confirmed = false;
        let nvidia = Instrument { market: Market::Nasdaq, ..bbri() };
        let text = earnings.reminder(Some(&nvidia));
        assert!(text.contains("Wed 24 Feb in New York (estimated date)"), "{text}");
    }

    #[test]
    fn reports_missing_years_in_time() {
        let known = [(Kind::Fed, 2026), (Kind::BankIndonesia, 2026), (Kind::Fed, 2027)];
        let on = |date: &str| missing_years(&known, date.parse().unwrap());
        assert_eq!(on("2026-10-01"), []);
        let gap = Missing { kind: Kind::BankIndonesia, year: 2027 };
        assert_eq!(on("2026-11-10"), [gap]);
        let known = [(Kind::Fed, 2027), (Kind::BankIndonesia, 2027)];
        assert_eq!(missing_years(&known, "2026-12-26".parse().unwrap()), []);
        assert_eq!(on("2028-02-01").len(), 2);
    }
}
