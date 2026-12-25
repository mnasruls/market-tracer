//! Standard technical indicators.
//!
//! These are statistics derived from prices, so they use `f64`. Prices
//! themselves stay `Decimal` everywhere else. Every function returns one value
//! per input, `None` until enough history exists, and never looks ahead.

pub type Series = Vec<Option<f64>>;

pub struct Bars {
    pub high: Vec<f64>,
    pub low: Vec<f64>,
    pub close: Vec<f64>,
    pub volume: Vec<f64>,
}

pub fn sma(values: &[f64], period: usize) -> Series {
    (0..values.len())
        .map(|i| (i + 1 >= period).then(|| mean(&values[i + 1 - period..=i])))
        .collect()
}

/// Exponential average with weight `alpha`, seeded with a simple average.
fn smooth(values: &[f64], period: usize, alpha: f64) -> Series {
    let mut current = None;
    (0..values.len())
        .map(|i| {
            current = match current {
                Some(previous) => Some(previous + alpha * (values[i] - previous)),
                None if i + 1 == period => Some(mean(&values[..=i])),
                None => None,
            };
            current
        })
        .collect()
}

pub fn ema(values: &[f64], period: usize) -> Series {
    smooth(values, period, 2.0 / (period as f64 + 1.0))
}

/// Wilder's smoothing, used by RSI and ADX.
fn wilder(values: &[f64], period: usize) -> Series {
    smooth(values, period, 1.0 / period as f64)
}

/// Shifts a series right, for indicators built on day-to-day differences.
fn delay(series: Series, by: usize) -> Series {
    std::iter::repeat_n(None, by).chain(series).collect()
}

/// Relative strength index, 0 to 100.
pub fn rsi(close: &[f64], period: usize) -> Series {
    let moves: Vec<f64> = close.windows(2).map(|pair| pair[1] - pair[0]).collect();
    let gains: Vec<f64> = moves.iter().map(|change| change.max(0.0)).collect();
    let losses: Vec<f64> = moves.iter().map(|change| (-change).max(0.0)).collect();
    let series = wilder(&gains, period)
        .into_iter()
        .zip(wilder(&losses, period))
        .map(|(gain, loss)| {
            let (gain, loss) = (gain?, loss?);
            let total = gain + loss;
            Some(if total == 0.0 { 50.0 } else { 100.0 * gain / total })
        })
        .collect();
    fit(delay(series, 1), close.len())
}

/// MACD histogram (12, 26, 9): positive while momentum is building upwards.
pub fn macd_histogram(close: &[f64]) -> Series {
    let line: Series = ema(close, 12)
        .into_iter()
        .zip(ema(close, 26))
        .map(|(fast, slow)| Some(fast? - slow?))
        .collect();
    let start = line.iter().take_while(|value| value.is_none()).count();
    let known: Vec<f64> = line.iter().copied().flatten().collect();
    let signal = delay(ema(&known, 9), start);
    line.into_iter().zip(signal).map(|(line, signal)| Some(line? - signal?)).collect()
}

/// Position within the Bollinger bands (20, 2): 0 is the lower band, 1 the upper.
pub fn bollinger_position(close: &[f64]) -> Series {
    const PERIOD: usize = 20;
    (0..close.len())
        .map(|i| {
            let window = close.get((i + 1).checked_sub(PERIOD)?..=i)?;
            let width = 4.0 * deviation(window);
            (width > 0.0).then(|| (close[i] - mean(window)) / width + 0.5)
        })
        .collect()
}

/// On-balance volume: volume added on up days and removed on down days.
pub fn on_balance_volume(bars: &Bars) -> Vec<f64> {
    let mut total = 0.0;
    (0..bars.close.len())
        .map(|i| {
            if i > 0 {
                let change = bars.close[i] - bars.close[i - 1];
                if change != 0.0 {
                    total += bars.volume[i] * change.signum();
                }
            }
            total
        })
        .collect()
}

/// Average directional index: trend strength, and whether buyers lead.
pub fn adx(bars: &Bars, period: usize) -> Vec<Option<(f64, bool)>> {
    let count = bars.close.len();
    let (mut ranges, mut ups, mut downs) = (Vec::new(), Vec::new(), Vec::new());
    for i in 1..count {
        let previous = bars.close[i - 1];
        ranges.push(bars.high[i].max(previous) - bars.low[i].min(previous));
        let up = bars.high[i] - bars.high[i - 1];
        let down = bars.low[i - 1] - bars.low[i];
        ups.push(if up > down { up.max(0.0) } else { 0.0 });
        downs.push(if down > up { down.max(0.0) } else { 0.0 });
    }
    let directional: Vec<Option<(f64, bool)>> = wilder(&ranges, period)
        .into_iter()
        .zip(wilder(&ups, period).into_iter().zip(wilder(&downs, period)))
        .map(|(range, (up, down))| {
            let (_, up, down) = (range?, up?, down?);
            let total = up + down;
            Some((if total == 0.0 { 0.0 } else { 100.0 * (up - down).abs() / total }, up > down))
        })
        .collect();
    let start = directional.iter().take_while(|value| value.is_none()).count();
    let strength: Vec<f64> = directional.iter().flatten().map(|(value, _)| *value).collect();
    let smoothed = delay(wilder(&strength, period), start);
    let series = smoothed
        .into_iter()
        .zip(directional)
        .map(|(strength, direction)| Some((strength?, direction?.1)));
    std::iter::once(None).chain(series).take(count).collect()
}

/// Standard deviation of daily log returns over a trailing window.
pub fn volatility(close: &[f64], period: usize) -> Series {
    let returns: Vec<f64> = close.windows(2).map(|pair| (pair[1] / pair[0]).ln()).collect();
    (0..close.len()).map(|i| Some(deviation(returns.get(i.checked_sub(period)?..i)?))).collect()
}

fn fit(mut series: Series, length: usize) -> Series {
    series.truncate(length);
    series
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn deviation(values: &[f64]) -> f64 {
    let mean = mean(values);
    (values.iter().map(|value| (value - mean).powi(2)).sum::<f64>() / values.len() as f64).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rising(count: usize) -> Vec<f64> {
        (0..count).map(|i| 100.0 + i as f64).collect()
    }

    fn bars(close: Vec<f64>) -> Bars {
        Bars {
            high: close.iter().map(|price| price + 1.0).collect(),
            low: close.iter().map(|price| price - 1.0).collect(),
            volume: vec![10.0; close.len()],
            close,
        }
    }

    #[test]
    fn averages_match_hand_calculations() {
        assert_eq!(sma(&[1.0, 2.0, 3.0, 4.0], 3), [None, None, Some(2.0), Some(3.0)]);
        // Seed 2, then 2 + 0.5 * (4 - 2).
        assert_eq!(ema(&[1.0, 2.0, 3.0, 4.0], 3), [None, None, Some(2.0), Some(3.0)]);
    }

    #[test]
    fn rsi_matches_the_published_example() {
        // Wilder's method on the widely used StockCharts example: about 70.5.
        let close = [
            44.34, 44.09, 44.15, 43.61, 44.33, 44.83, 45.10, 45.42, 45.84, 46.08, 45.89, 46.03,
            45.61, 46.28, 46.28,
        ];
        let series = rsi(&close, 14);
        assert_eq!(series.len(), close.len());
        assert!(series[13].is_none());
        assert!((series[14].unwrap() - 70.5).abs() < 0.2, "{:?}", series[14]);
    }

    #[test]
    fn rsi_handles_one_way_and_flat_prices() {
        assert_eq!(rsi(&rising(20), 14)[19], Some(100.0));
        assert_eq!(rsi(&[5.0; 20], 14)[19], Some(50.0));
    }

    #[test]
    fn macd_needs_34_days_and_turns_positive_when_a_rise_speeds_up() {
        let close: Vec<f64> = (0..60).map(|i| 100.0 + f64::from(i * i) / 50.0).collect();
        let series = macd_histogram(&close);
        assert!(series[32].is_none() && series[33].is_some());
        assert!(series[59].unwrap() > 0.0);
    }

    #[test]
    fn bollinger_position_is_central_for_the_average() {
        let mut close: Vec<f64> = (0..19).map(|i| if i % 2 == 0 { 9.0 } else { 11.0 }).collect();
        close.push(10.0);
        assert!((bollinger_position(&close)[19].unwrap() - 0.5).abs() < 0.05);
        assert_eq!(bollinger_position(&[5.0; 20])[19], None, "flat prices have no bands");
    }

    #[test]
    fn volume_follows_price_direction() {
        let series = on_balance_volume(&bars(vec![10.0, 11.0, 11.0, 9.0]));
        assert_eq!(series, [0.0, 10.0, 10.0, 0.0]);
    }

    #[test]
    fn adx_is_strong_in_a_steady_trend() {
        let up = adx(&bars(rising(60)), 14);
        assert_eq!(up.len(), 60);
        assert!(up[26].is_none() && up[27].is_some());
        let (strength, buyers_lead) = up[59].unwrap();
        assert!(strength > 90.0 && buyers_lead);
        let falling = adx(&bars(rising(60).into_iter().rev().collect()), 14);
        assert!(!falling[59].unwrap().1);
    }

    #[test]
    fn volatility_is_zero_for_steady_growth() {
        let close: Vec<f64> = (0..30).map(|i| 1.01f64.powi(i)).collect();
        let series = volatility(&close, 20);
        assert!(series[19].is_none());
        assert!(series[20].unwrap() < 1e-9);
    }
}
