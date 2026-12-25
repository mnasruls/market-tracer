//! Combines indicators into a directional lean, and measures how such leans
//! worked out in the past.

use chrono::{DateTime, NaiveTime, TimeDelta, Utc};
use rust_decimal::{Decimal, prelude::*};
use serde::Serialize;

use super::{
    candle::Candle,
    indicators::{self as ta, Bars, Series},
    market::Market,
};

/// How many daily candles ahead the outlook speaks about.
pub const HORIZON: usize = 5;
/// Enough for every indicator except the 200-day average.
const MIN_CANDLES: usize = 60;
const VOLATILITY_PERIOD: usize = 30;
/// Below this many past cases a success rate says nothing.
const MIN_CASES: usize = 30;
/// Net share of agreeing signals needed to call a direction.
const LEAN_THRESHOLD: f64 = 1.0 / 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Lean {
    Up,
    Down,
    Mixed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Signal {
    pub name: &'static str,
    pub vote: Lean,
    pub reason: String,
}

/// Past results on days with the same lean as today.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TrackRecord {
    pub cases: usize,
    /// Percent of those days after which the price was higher.
    pub rose_pct: f64,
    /// The same percentage over all days, for comparison.
    pub usual_rose_pct: f64,
    /// Percent of all days on which the price ended inside the typical range.
    pub range_held_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outlook {
    pub lean: Lean,
    pub horizon_days: usize,
    /// Date of the last completed daily candle used.
    pub as_of: DateTime<Utc>,
    pub close: Decimal,
    pub signals: Vec<Signal>,
    /// One standard deviation either side of the close at the horizon.
    pub range_low: Decimal,
    pub range_high: Decimal,
    /// Lowest and highest price of the last 20 candles.
    pub support: Decimal,
    pub resistance: Decimal,
    /// Missing when there is too little history to judge.
    pub track_record: Option<TrackRecord>,
}

/// Removes today's candle while its trading day can still change it.
pub fn completed(mut candles: Vec<Candle>, market: Market, now: DateTime<Utc>) -> Vec<Candle> {
    let zone = market.timezone();
    let today = now.with_timezone(&zone).date_naive();
    let tomorrow = (today + TimeDelta::days(1)).and_time(NaiveTime::MIN);
    let day_end = tomorrow.and_local_timezone(zone).earliest().map_or(now, |end| end.to_utc());
    let still_trading = !market.sessions_between(now, day_end).is_empty();
    candles.retain(|candle| {
        let date = candle.open_time.date_naive();
        date < today || (date == today && !still_trading)
    });
    candles
}

struct Study {
    bars: Bars,
    sma200: Series,
    ema20: Series,
    ema50: Series,
    macd: Series,
    rsi: Series,
    bollinger: Series,
    obv: Vec<f64>,
    obv_average: Series,
    adx: Vec<Option<(f64, bool)>>,
    volatility: Series,
}

impl Study {
    fn new(candles: &[Candle]) -> Self {
        let column = |pick: fn(&Candle) -> Decimal| -> Vec<f64> {
            candles.iter().map(|candle| pick(candle).to_f64().unwrap_or(0.0)).collect()
        };
        let bars = Bars {
            high: column(|candle| candle.high),
            low: column(|candle| candle.low),
            close: column(|candle| candle.close),
            volume: column(|candle| candle.volume),
        };
        let obv = ta::on_balance_volume(&bars);
        Self {
            sma200: ta::sma(&bars.close, 200),
            ema20: ta::ema(&bars.close, 20),
            ema50: ta::ema(&bars.close, 50),
            macd: ta::macd_histogram(&bars.close),
            rsi: ta::rsi(&bars.close, 14),
            bollinger: ta::bollinger_position(&bars.close),
            obv_average: ta::ema(&obv, 20),
            adx: ta::adx(&bars, 14),
            volatility: ta::volatility(&bars.close, VOLATILITY_PERIOD),
            obv,
            bars,
        }
    }

    /// Votes for day `i`, using only data up to that day.
    fn signals(&self, i: usize) -> Vec<Signal> {
        let close = self.bars.close[i];
        let mut signals = Vec::new();
        let mut add = |name, vote, reason: String| signals.push(Signal { name, vote, reason });

        if let Some(average) = self.sma200[i] {
            let gap = (close / average - 1.0) * 100.0;
            let side = if gap >= 0.0 { "above" } else { "below" };
            let reason = format!("Price is {:.1}% {side} its 200-day average", gap.abs());
            add("Long-term trend", sign(gap), reason);
        }
        if let (Some(fast), Some(slow)) = (self.ema20[i], self.ema50[i]) {
            let side = if fast >= slow { "above" } else { "below" };
            let reason = format!("The 20-day average is {side} the 50-day average");
            add("Medium-term trend", sign(fast - slow), reason);
        }
        if let Some(histogram) = self.macd[i] {
            let state = if histogram >= 0.0 { "building upwards" } else { "fading or falling" };
            add("Momentum (MACD)", sign(histogram), format!("Momentum is {state}"));
        }
        if let Some(rsi) = self.rsi[i] {
            let (vote, meaning) = match rsi {
                _ if rsi >= 70.0 => (Lean::Down, "overbought, so a pullback is more common"),
                _ if rsi <= 30.0 => (Lean::Up, "oversold, so a rebound is more common"),
                _ => (Lean::Mixed, "neither overbought nor oversold"),
            };
            add("RSI (14)", vote, format!("RSI is {rsi:.0}: {meaning}"));
        }
        if let Some(position) = self.bollinger[i] {
            let (vote, meaning) = match position {
                _ if position > 1.0 => (Lean::Down, "stretched above its upper band"),
                _ if position < 0.0 => (Lean::Up, "stretched below its lower band"),
                _ => (Lean::Mixed, "inside its usual bands"),
            };
            add("Bollinger bands", vote, format!("Price is {meaning}"));
        }
        if let Some((strength, buyers_lead)) = self.adx[i] {
            let (vote, meaning) = match (strength >= 25.0, buyers_lead) {
                (true, true) => (Lean::Up, "a strong trend led by buyers"),
                (true, false) => (Lean::Down, "a strong trend led by sellers"),
                (false, _) => (Lean::Mixed, "no strong trend"),
            };
            add("Trend strength (ADX)", vote, format!("ADX is {strength:.0}: {meaning}"));
        }
        if let Some(average) = self.obv_average[i] {
            let gap = self.obv[i] - average;
            let side = if gap >= 0.0 { "rising" } else { "falling" };
            add("Volume (OBV)", sign(gap), format!("Recent volume favors {side} days"));
        }
        signals
    }

    fn range(&self, i: usize) -> Option<(f64, f64)> {
        let spread = (self.volatility[i]? * (HORIZON as f64).sqrt()).exp();
        Some((self.bars.close[i] / spread, self.bars.close[i] * spread))
    }

    fn track_record(&self, today: Lean) -> Option<TrackRecord> {
        let close = &self.bars.close;
        let (mut days, mut rose, mut cases, mut case_rose, mut held) = (0, 0, 0, 0, 0);
        for i in MIN_CANDLES..close.len().saturating_sub(HORIZON) {
            let Some((low, high)) = self.range(i) else { continue };
            let later = close[i + HORIZON];
            let up = usize::from(later > close[i]);
            days += 1;
            rose += up;
            held += usize::from((low..=high).contains(&later));
            if lean(&self.signals(i)) == today {
                cases += 1;
                case_rose += up;
            }
        }
        (cases >= MIN_CASES).then(|| TrackRecord {
            cases,
            rose_pct: percent(case_rose, cases),
            usual_rose_pct: percent(rose, days),
            range_held_pct: percent(held, days),
        })
    }
}

fn sign(value: f64) -> Lean {
    if value > 0.0 {
        Lean::Up
    } else if value < 0.0 {
        Lean::Down
    } else {
        Lean::Mixed
    }
}

fn lean(signals: &[Signal]) -> Lean {
    let count = |vote| signals.iter().filter(|signal| signal.vote == vote).count() as f64;
    let balance = (count(Lean::Up) - count(Lean::Down)) / signals.len().max(1) as f64;
    if balance.abs() < LEAN_THRESHOLD { Lean::Mixed } else { sign(balance) }
}

fn percent(part: usize, whole: usize) -> f64 {
    (part as f64 / whole as f64 * 1000.0).round() / 10.0
}

/// Returns `None` when there is too little history. `candles` must be daily,
/// oldest first, and completed.
pub fn analyze(candles: &[Candle], decimals: u32) -> Option<Outlook> {
    if candles.len() < MIN_CANDLES {
        return None;
    }
    let study = Study::new(candles);
    let last = candles.len() - 1;
    let signals = study.signals(last);
    let lean = lean(&signals);
    let (low, high) = study.range(last)?;
    let recent = &candles[candles.len() - 20..];
    let price = |value: f64| Some(Decimal::from_f64(value)?.round_dp(decimals));
    Some(Outlook {
        lean,
        horizon_days: HORIZON,
        as_of: candles[last].open_time,
        close: candles[last].close,
        range_low: price(low)?,
        range_high: price(high)?,
        support: recent.iter().map(|candle| candle.low).min()?,
        resistance: recent.iter().map(|candle| candle.high).max()?,
        track_record: study.track_record(lean),
        signals,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candles(closes: impl IntoIterator<Item = f64>) -> Vec<Candle> {
        let start: DateTime<Utc> = "2025-01-01T00:00:00Z".parse().unwrap();
        closes
            .into_iter()
            .enumerate()
            .map(|(i, close)| {
                let close = Decimal::from_f64(close).unwrap().round_dp(4);
                Candle {
                    open_time: start + TimeDelta::days(i as i64),
                    open: close,
                    high: close + Decimal::ONE,
                    low: close - Decimal::ONE,
                    close,
                    volume: 10.into(),
                }
            })
            .collect()
    }

    /// A trend that slowly speeds up, with small pullbacks early on.
    /// Every five days end further along in `direction`.
    fn trending(count: usize, direction: f64) -> Vec<Candle> {
        let mut price = 1000.0;
        candles((0..count).map(move |i| {
            price += direction * ([2.0, -2.5, 2.5, -2.0, 3.0][i % 5] + i as f64 / 200.0);
            price
        }))
    }

    #[test]
    fn leans_with_a_clear_trend() {
        let up = analyze(&trending(300, 1.0), 2).unwrap();
        assert_eq!(up.lean, Lean::Up, "{:#?}", up.signals);
        assert_eq!(up.signals.len(), 7);
        let down = analyze(&trending(300, -1.0), 2).unwrap();
        assert_eq!(down.lean, Lean::Down, "{:#?}", down.signals);
    }

    #[test]
    fn range_surrounds_the_close_and_levels_come_from_recent_candles() {
        let outlook = analyze(&trending(300, 1.0), 2).unwrap();
        assert!(outlook.range_low < outlook.close && outlook.close < outlook.range_high);
        assert!(outlook.support < outlook.close && outlook.resistance >= outlook.close);
    }

    #[test]
    fn short_history_drops_signals_and_the_track_record() {
        assert!(analyze(&trending(59, 1.0), 2).is_none());
        let outlook = analyze(&trending(70, 1.0), 2).unwrap();
        assert_eq!(outlook.signals.len(), 6, "no 200-day average yet");
        assert!(outlook.track_record.is_none());
    }

    #[test]
    fn past_signals_do_not_change_when_new_days_arrive() {
        let all = trending(300, 1.0);
        let short = Study::new(&all[..250]);
        let long = Study::new(&all);
        for i in 60..250 {
            assert_eq!(short.signals(i), long.signals(i), "day {i} looked ahead");
            assert_eq!(short.range(i), long.range(i));
        }
    }

    #[test]
    fn track_record_counts_outcomes() {
        let record = analyze(&trending(300, 1.0), 2).unwrap().track_record.unwrap();
        // Any five days in a row add up to a rise.
        assert_eq!(record.rose_pct, 100.0);
        assert_eq!(record.usual_rose_pct, 100.0);
        assert!(record.cases <= 300 - HORIZON - MIN_CANDLES);
    }

    #[test]
    fn signals_need_a_clear_majority() {
        let vote = |vote| Signal { name: "", vote, reason: String::new() };
        let (up, down, mixed) = (vote(Lean::Up), vote(Lean::Down), vote(Lean::Mixed));
        assert_eq!(lean(&[up.clone(), up.clone(), down.clone()]), Lean::Up);
        assert_eq!(lean(&[up.clone(), down.clone(), mixed.clone()]), Lean::Mixed);
        assert_eq!(lean(&[down, mixed.clone(), mixed]), Lean::Down);
        assert_eq!(lean(&[]), Lean::Mixed);
    }

    #[test]
    fn unfinished_days_are_left_out() {
        let day = |text: &str| {
            let mut candle = candles([100.0]).remove(0);
            candle.open_time = text.parse().unwrap();
            candle
        };
        let two_days = || vec![day("2026-12-28T00:00:00Z"), day("2026-12-29T00:00:00Z")];
        let count = |market, now: &str| completed(two_days(), market, now.parse().unwrap()).len();
        // IDX on 29 December: midday break, then after the close.
        assert_eq!(count(Market::Idx, "2026-12-29T05:30:00Z"), 1);
        assert_eq!(count(Market::Idx, "2026-12-29T09:30:00Z"), 2);
        assert_eq!(count(Market::Crypto, "2026-12-29T23:59:00Z"), 1);
        assert_eq!(count(Market::Crypto, "2026-12-30T00:01:00Z"), 2);
    }
}
