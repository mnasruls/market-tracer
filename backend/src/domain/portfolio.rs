//! Holdings, cost, and profit, calculated from recorded trades.
//!
//! Average cost is the method. Every amount is tracked in Rupiah and in the
//! asset's own currency, which separates price gains from currency gains.

use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::{
    instrument::Instrument,
    market::Market,
    quote::{GRAMS_PER_OUNCE, Quote, Status},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Buy,
    Sell,
}

impl Side {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
        }
    }
}

impl TryFrom<String> for Side {
    type Error = String;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "buy" => Ok(Self::Buy),
            "sell" => Ok(Self::Sell),
            _ => Err(format!("unknown side: {value}")),
        }
    }
}

/// One purchase or sale. Decimals compare by value, so `1.0` equals `1`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::FromRow)]
#[serde(deny_unknown_fields)]
pub struct Trade {
    pub symbol: String,
    #[sqlx(try_from = "String")]
    pub side: Side,
    /// Shares, coins, or grams of gold.
    pub quantity: Decimal,
    /// Per share, coin, or gram, in `currency`.
    pub price: Decimal,
    pub currency: String,
    #[serde(default)]
    pub fee: Decimal,
    /// Rupiah per dollar on the trade date, for assets not priced in Rupiah.
    pub usd_idr: Option<Decimal>,
    pub traded_on: NaiveDate,
}

const MAX_QUANTITY: Decimal = Decimal::from_parts(1_000_000_000, 0, 0, false, 0);
/// 10^15, as its low and high halves. Limits on amounts keep every later
/// calculation far from overflowing.
const MAX_AMOUNT: Decimal = Decimal::from_parts(0xA4C6_8000, 0x0003_8D7E, 0, false, 0);
const MIN_RATE: Decimal = Decimal::ONE_THOUSAND;
const MAX_RATE: Decimal = Decimal::from_parts(1_000_000, 0, 0, false, 0);
const MAX_SCALE: u32 = 8;

impl Trade {
    pub fn validate(&self, item: &Instrument, today: NaiveDate) -> Result<(), &'static str> {
        let too_fine = |value: Decimal| value.normalize().scale() > MAX_SCALE;
        let earliest = NaiveDate::from_ymd_opt(2000, 1, 1).unwrap_or_default();
        if self.quantity <= Decimal::ZERO || self.quantity > MAX_QUANTITY || too_fine(self.quantity)
        {
            return Err("quantity is out of range");
        }
        if item.market == Market::Idx && !self.quantity.fract().is_zero() {
            return Err("IDX shares must be a whole number");
        }
        if self.price <= Decimal::ZERO || self.price > MAX_AMOUNT || too_fine(self.price) {
            return Err("price is out of range");
        }
        if self.fee < Decimal::ZERO || self.fee > MAX_AMOUNT || too_fine(self.fee) {
            return Err("fee is out of range");
        }
        if self.quantity * self.price > MAX_AMOUNT {
            return Err("the total amount is too large");
        }
        if self.currency != "IDR" && self.currency != item.currency {
            return Err("this asset cannot be recorded in that currency");
        }
        match self.usd_idr {
            None if item.currency != "IDR" => return Err("the USD/IDR rate is missing"),
            Some(_) if item.currency == "IDR" => return Err("this asset needs no USD/IDR rate"),
            Some(rate) if rate < MIN_RATE || rate > MAX_RATE || too_fine(rate) => {
                return Err("the USD/IDR rate is out of range");
            }
            _ => {}
        }
        if self.traded_on < earliest || self.traded_on > today {
            return Err("the date must be between 2000 and today");
        }
        Ok(())
    }

    /// Money paid or received, after the fee, in the trade's currency.
    pub fn amount(&self) -> Decimal {
        let gross = self.quantity * self.price;
        match self.side {
            Side::Buy => gross + self.fee,
            Side::Sell => gross - self.fee,
        }
    }

    fn money(&self) -> Money {
        let amount = self.amount();
        match self.usd_idr {
            None => Money { idr: amount, native: amount },
            Some(rate) if self.currency == "IDR" => Money { idr: amount, native: amount / rate },
            Some(rate) => Money { idr: amount * rate, native: amount },
        }
    }
}

/// The same amount in Rupiah and in the asset's own currency.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Money {
    idr: Decimal,
    native: Decimal,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Position {
    pub quantity: Decimal,
    cost: Money,
    realized_idr: Decimal,
}

#[derive(Debug, PartialEq)]
pub struct Oversold;

/// Replays one asset's trades in date order. Trades have no time of day, so
/// purchases count before sales made on the same date.
pub fn replay<'a>(trades: impl IntoIterator<Item = &'a Trade>) -> Result<Position, Oversold> {
    let mut trades: Vec<&Trade> = trades.into_iter().collect();
    trades.sort_by_key(|trade| (trade.traded_on, trade.side));
    let mut position = Position::default();
    for trade in trades {
        let money = trade.money();
        match trade.side {
            Side::Buy => {
                position.quantity += trade.quantity;
                position.cost.idr += money.idr;
                position.cost.native += money.native;
            }
            Side::Sell if trade.quantity > position.quantity => return Err(Oversold),
            Side::Sell if trade.quantity == position.quantity => {
                position.realized_idr += money.idr - position.cost.idr;
                position.quantity = Decimal::ZERO;
                position.cost = Money::default();
            }
            Side::Sell => {
                let part = trade.quantity / position.quantity;
                let sold =
                    Money { idr: position.cost.idr * part, native: position.cost.native * part };
                position.realized_idr += money.idr - sold.idr;
                position.quantity -= trade.quantity;
                position.cost.idr -= sold.idr;
                position.cost.native -= sold.native;
            }
        }
    }
    Ok(position)
}

/// Amounts are in Rupiah unless the name says otherwise.
#[derive(Debug, Serialize)]
pub struct Holding {
    pub symbol: String,
    pub quantity: Decimal,
    pub cost: Decimal,
    /// Per share, coin, or gram, in the asset's own currency.
    pub average_cost_native: Option<Decimal>,
    pub realized: Decimal,
    /// Null while the price or the exchange rate is unknown.
    pub valuation: Option<Valuation>,
}

#[derive(Debug, Serialize)]
pub struct Valuation {
    pub value: Decimal,
    /// Per share, coin, or gram, in the asset's own currency.
    pub price_native: Decimal,
    pub unrealized: Decimal,
    pub unrealized_pct: Option<Decimal>,
    /// The two parts of `unrealized`.
    pub price_gain: Decimal,
    pub currency_gain: Decimal,
    /// From the asset's own baseline: previous close, or 24 hours for crypto.
    pub latest_change: Option<Decimal>,
    /// Share of all priced holdings, in percent.
    pub share_pct: Decimal,
    pub status: Status,
    pub as_of: DateTime<Utc>,
}

#[derive(Debug, Default, Serialize)]
pub struct Totals {
    pub value: Decimal,
    pub cost: Decimal,
    pub unrealized: Decimal,
    pub unrealized_pct: Option<Decimal>,
    pub realized: Decimal,
    pub latest_change: Decimal,
    /// Held but without a price, so missing from every total but `realized`.
    pub unpriced: Vec<String>,
}

fn rounded(value: Decimal, decimals: u32) -> Decimal {
    value.round_dp(decimals).normalize()
}

fn percent(part: Decimal, whole: Decimal) -> Option<Decimal> {
    (whole > Decimal::ZERO).then(|| (part / whole * Decimal::ONE_HUNDRED).round_dp(2))
}

impl Position {
    pub fn holding(
        &self,
        item: &Instrument,
        quote: Option<(&Quote, Status)>,
        usd_idr: Option<Decimal>,
    ) -> Holding {
        let rate = if item.currency == "IDR" { Some(Decimal::ONE) } else { usd_idr };
        let held = !self.quantity.is_zero();
        let valuation = quote
            .zip(rate)
            .filter(|_| held)
            .map(|((quote, status), rate)| self.value(quote, status, rate));
        Holding {
            symbol: item.symbol.clone(),
            quantity: self.quantity.normalize(),
            cost: rounded(self.cost.idr, 2),
            average_cost_native: held.then(|| rounded(self.cost.native / self.quantity, 4)),
            realized: rounded(self.realized_idr, 2),
            valuation,
        }
    }

    fn value(&self, quote: &Quote, status: Status, rate: Decimal) -> Valuation {
        let gold = quote.market == Market::Gold;
        let price = if gold { quote.price / GRAMS_PER_OUNCE } else { quote.price };
        let native = price * self.quantity;
        let value = native * rate;
        let latest_change = quote.change_pct.and_then(|pct| {
            let growth = Decimal::ONE + pct / Decimal::ONE_HUNDRED;
            (growth > Decimal::ZERO).then(|| rounded(value - value / growth, 2))
        });
        let unrealized = value - self.cost.idr;
        Valuation {
            value: rounded(value, 2),
            price_native: rounded(price, 4),
            unrealized: rounded(unrealized, 2),
            unrealized_pct: percent(unrealized, self.cost.idr),
            price_gain: rounded((native - self.cost.native) * rate, 2),
            currency_gain: rounded(self.cost.native * rate - self.cost.idr, 2),
            latest_change,
            share_pct: Decimal::ZERO,
            status,
            as_of: quote.as_of,
        }
    }
}

/// Adds up the holdings, fills in their shares, and puts the largest first.
pub fn summarize(holdings: &mut [Holding]) -> Totals {
    let mut totals = Totals::default();
    for holding in holdings.iter() {
        totals.realized += holding.realized;
        if let Some(valuation) = &holding.valuation {
            totals.value += valuation.value;
            totals.cost += holding.cost;
            totals.unrealized += valuation.unrealized;
            totals.latest_change += valuation.latest_change.unwrap_or_default();
        } else if !holding.quantity.is_zero() {
            totals.unpriced.push(holding.symbol.clone());
        }
    }
    totals.unrealized_pct = percent(totals.unrealized, totals.cost);
    for valuation in holdings.iter_mut().filter_map(|holding| holding.valuation.as_mut()) {
        valuation.share_pct = percent(valuation.value, totals.value).unwrap_or_default();
    }
    holdings.sort_by_key(|holding| {
        let value = holding.valuation.as_ref().map(|valuation| valuation.value);
        std::cmp::Reverse((!holding.quantity.is_zero(), value))
    });
    totals
}

#[cfg(test)]
#[path = "portfolio_tests.rs"]
mod tests;
