//! Decides when a price alert fires, and what the message says.

use chrono::{DateTime, Utc};
use chrono_tz::Asia::Jakarta;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::{
    instrument::Instrument,
    quote::{ChangeBasis, PriceBasis, Quote, Status},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Condition {
    Above,
    Below,
    /// A percentage move in either direction against the asset's usual baseline.
    Move,
}

impl Condition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Above => "above",
            Self::Below => "below",
            Self::Move => "move",
        }
    }
}

impl TryFrom<String> for Condition {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "above" => Ok(Self::Above),
            "below" => Ok(Self::Below),
            "move" => Ok(Self::Move),
            _ => Err(format!("unknown condition: {value}")),
        }
    }
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Alert {
    pub id: i64,
    pub symbol: String,
    #[sqlx(try_from = "String")]
    pub condition: Condition,
    pub target: Decimal,
    pub note: String,
    pub paused: bool,
    /// Price time at which the condition was last reported or already true.
    pub disarmed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Fire,
    /// The price moved far enough back for the alert to fire again.
    Rearm,
    Nothing,
}

/// How far a price must retreat before an alert can repeat, as a fraction.
const PRICE_MARGIN: Decimal = Decimal::from_parts(5, 0, 0, false, 3);
/// The same for percentage moves, in percentage points.
const MOVE_MARGIN: Decimal = Decimal::from_parts(5, 0, 0, false, 1);

/// How far the condition is exceeded, and the margin that counts as clear.
/// Positive or zero excess means the condition is met.
fn excess(condition: Condition, target: Decimal, quote: &Quote) -> Option<(Decimal, Decimal)> {
    Some(match condition {
        Condition::Above => (quote.price - target, target * PRICE_MARGIN),
        Condition::Below => (target - quote.price, target * PRICE_MARGIN),
        Condition::Move => {
            let margin = MOVE_MARGIN.min(target / Decimal::TWO);
            (quote.change_pct?.abs() - target, margin)
        }
    })
}

/// Whether the condition holds now. A fallback price on another basis has to
/// clear the margin too, so the switch between sources cannot look like a move.
pub fn is_met(condition: Condition, target: Decimal, quote: &Quote) -> bool {
    excess(condition, target, quote).is_some_and(|(excess, margin)| {
        let required = if quote.price_basis == PriceBasis::Spot { Decimal::ZERO } else { margin };
        excess >= required
    })
}

pub fn evaluate(alert: &Alert, quote: &Quote, status: Status) -> Action {
    if alert.paused || status == Status::Stale {
        return Action::Nothing;
    }
    let met = is_met(alert.condition, alert.target, quote);
    let Some(disarmed_at) = alert.disarmed_at else {
        return if met { Action::Fire } else { Action::Nothing };
    };
    // A daily move starts over with each trading day.
    let zone = quote.market.timezone();
    let day = |time: DateTime<Utc>| time.with_timezone(&zone).date_naive();
    let new_day = alert.condition == Condition::Move
        && quote.change_basis != ChangeBasis::Rolling24h
        && day(quote.as_of) > day(disarmed_at);
    if new_day && met {
        return Action::Fire;
    }
    let retreated = excess(alert.condition, alert.target, quote)
        .is_some_and(|(excess, margin)| excess < -margin);
    if retreated || new_day { Action::Rearm } else { Action::Nothing }
}

/// Plain text. Telegram shows it as is, so notes cannot inject formatting.
pub fn message(alert: &Alert, quote: &Quote, item: &Instrument) -> String {
    let price = |value| format_price(value, &item.currency, item.price_decimals);
    let change = quote.change_pct.map(|pct| format!("{:+}%", pct.round_dp(2)));
    let baseline = match quote.change_basis {
        ChangeBasis::PreviousClose => "vs previous close",
        ChangeBasis::Rolling24h => "past 24 hours",
        ChangeBasis::FuturesPreviousClose => "COMEX futures vs previous close",
    };
    let headline = match alert.condition {
        Condition::Above => format!("rose to {} or higher", price(alert.target)),
        Condition::Below => format!("fell to {} or lower", price(alert.target)),
        Condition::Move => format!("moved {}% or more", alert.target.normalize()),
    };
    let mut lines = vec![format!("{} ({}) {headline}", item.name, item.symbol)];
    let change = change.map(|change| format!(" ({change} {baseline})")).unwrap_or_default();
    lines.push(format!("Price: {}{change}", price(quote.price)));
    let time = quote.as_of.with_timezone(&Jakarta).format("%-d %b %H:%M WIB");
    let delay = if quote.delayed { ", from a delayed source" } else { "" };
    lines.push(format!("Price time: {time}{delay}"));
    if quote.price_basis == PriceBasis::Perpetual {
        lines.push("From perpetual futures, because the spot source is unavailable".into());
    }
    if !alert.note.is_empty() {
        lines.push(format!("Note: {}", alert.note));
    }
    lines.push("Information only, not financial advice.".into());
    lines.join("\n")
}

pub fn format_price(value: Decimal, currency: &str, decimals: i16) -> String {
    let decimals = usize::try_from(decimals).unwrap_or(0);
    let text = format!("{:.decimals$}", value.round_dp(decimals as u32));
    let (whole, fraction) = text.split_once('.').unwrap_or((text.as_str(), ""));
    let mut grouped = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if !fraction.is_empty() {
        grouped = format!("{grouped}.{fraction}");
    }
    match currency {
        "IDR" => format!("Rp{grouped}"),
        "USD" => format!("${grouped}"),
        other => format!("{grouped} {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{instrument::tests::bbri, market::Market, quote::tests::sample};

    fn alert(condition: Condition, target: i64) -> Alert {
        Alert {
            id: 1,
            symbol: "BBRI".into(),
            condition,
            target: target.into(),
            note: String::new(),
            paused: false,
            disarmed_at: None,
            created_at: Utc::now(),
        }
    }

    fn quote(price: i64) -> Quote {
        let mut quote = sample("BBRI", Market::Idx, true, "2026-12-28T03:32:00Z");
        quote.price = price.into();
        quote
    }

    fn moved(tenths: i64) -> Quote {
        Quote { change_pct: Some(Decimal::new(tenths, 1)), ..quote(100) }
    }

    fn act(alert: &Alert, quote: &Quote) -> Action {
        evaluate(alert, quote, Status::Delayed)
    }

    #[test]
    fn fires_at_the_level_and_not_before() {
        assert_eq!(act(&alert(Condition::Above, 3000), &quote(2999)), Action::Nothing);
        assert_eq!(act(&alert(Condition::Above, 3000), &quote(3000)), Action::Fire);
        assert_eq!(act(&alert(Condition::Below, 3000), &quote(3001)), Action::Nothing);
        assert_eq!(act(&alert(Condition::Below, 3000), &quote(3000)), Action::Fire);
    }

    #[test]
    fn hovering_at_the_level_does_not_repeat() {
        let mut fired = alert(Condition::Above, 1000);
        fired.disarmed_at = Some(quote(0).as_of);
        for price in [1001, 999, 1000, 996, 1005] {
            assert_eq!(act(&fired, &quote(price)), Action::Nothing, "at {price}");
        }
        assert_eq!(act(&fired, &quote(994)), Action::Rearm);
    }

    #[test]
    fn moves_count_in_both_directions() {
        let five = alert(Condition::Move, 5);
        assert_eq!(act(&five, &moved(49)), Action::Nothing);
        assert_eq!(act(&five, &moved(50)), Action::Fire);
        assert_eq!(act(&five, &moved(-61)), Action::Fire);
        assert_eq!(act(&five, &quote(100)), Action::Nothing, "no change data");
    }

    #[test]
    fn daily_moves_start_over_on_the_next_trading_day() {
        let mut five = alert(Condition::Move, 5);
        five.disarmed_at = Some("2026-12-28T02:10:00Z".parse().unwrap());
        assert_eq!(act(&five, &moved(60)), Action::Nothing, "same day");
        let mut next_day = moved(60);
        next_day.as_of = "2026-12-29T02:10:00Z".parse().unwrap();
        assert_eq!(act(&five, &next_day), Action::Fire);
        next_day.change_pct = Some(Decimal::new(48, 1));
        assert_eq!(act(&five, &next_day), Action::Rearm);
        next_day.change_pct = Some(6.into());
        next_day.change_basis = ChangeBasis::Rolling24h;
        assert_eq!(act(&five, &next_day), Action::Nothing, "a rolling window has no days");
    }

    #[test]
    fn stale_prices_and_paused_alerts_never_fire() {
        let mut above = alert(Condition::Above, 10);
        assert_eq!(evaluate(&above, &quote(20), Status::Stale), Action::Nothing);
        above.paused = true;
        assert_eq!(act(&above, &quote(20)), Action::Nothing);
    }

    #[test]
    fn a_fallback_price_must_clear_the_margin() {
        let above = alert(Condition::Above, 1000);
        let perpetual = |price| Quote { price_basis: PriceBasis::Perpetual, ..quote(price) };
        assert_eq!(act(&above, &perpetual(1002)), Action::Nothing);
        assert_eq!(act(&above, &perpetual(1005)), Action::Fire);
    }

    #[test]
    fn message_states_price_time_delay_and_note() {
        let mut below = alert(Condition::Below, 2900);
        below.note = "Buy more?".into();
        let mut quote = quote(2890);
        quote.change_pct = Some(Decimal::new(-2356, 3));
        assert_eq!(
            message(&below, &quote, &bbri()),
            "Bank Rakyat Indonesia (BBRI) fell to Rp2,900 or lower\n\
             Price: Rp2,890 (-2.36% vs previous close)\n\
             Price time: 28 Dec 10:32 WIB, from a delayed source\n\
             Note: Buy more?\n\
             Information only, not financial advice."
        );
    }

    #[test]
    fn formats_prices_per_currency() {
        assert_eq!(format_price(Decimal::new(4_951_194, 2), "USDT", 2), "49,511.94 USDT");
        assert_eq!(format_price(Decimal::new(1418, 1), "USD", 2), "$141.80");
        assert_eq!(format_price(999.into(), "IDR", 0), "Rp999");
        assert_eq!(format_price(1_000_000.into(), "IDR", 0), "Rp1,000,000");
    }
}
