//! Full-day exchange closures and early closes.
//!
//! IDX: announcements Peng-00171/BEI.POP/09-2025 and Peng-00169/BEI.POP/09-2026.
//! Extend these lists every year. If a date is missing, the status logic in
//! `quote.rs` still reports `closed` when an exchange has no trades that day.

use chrono::{Datelike, NaiveDate};

type MonthDay = (u32, u32);

const IDX_2026: &[MonthDay] = &[(12, 24), (12, 25), (12, 31)];
const IDX_2027: &[MonthDay] = &[
    (1, 1),
    (1, 5),
    (2, 5),
    (3, 8),
    (3, 9),
    (3, 10),
    (3, 11),
    (3, 12),
    (3, 15),
    (3, 25),
    (3, 26),
    (5, 6),
    (5, 17),
    (5, 18),
    (5, 19),
    (5, 20),
    (6, 1),
    (8, 17),
    (12, 24),
    (12, 31),
];

const NASDAQ_2026: &[MonthDay] =
    &[(1, 1), (1, 19), (2, 16), (4, 3), (5, 25), (6, 19), (7, 3), (9, 7), (11, 26), (12, 25)];
const NASDAQ_2027: &[MonthDay] =
    &[(1, 1), (1, 18), (2, 15), (3, 26), (5, 31), (6, 18), (7, 5), (9, 6), (11, 25), (12, 24)];
const NASDAQ_2028: &[MonthDay] =
    &[(1, 17), (2, 21), (4, 14), (5, 29), (6, 19), (7, 4), (9, 4), (11, 23), (12, 25)];

fn contains(days: &[MonthDay], date: NaiveDate) -> bool {
    days.contains(&(date.month(), date.day()))
}

pub fn is_idx_holiday(date: NaiveDate) -> bool {
    match date.year() {
        2026 => contains(IDX_2026, date),
        2027 => contains(IDX_2027, date),
        _ => false,
    }
}

pub fn is_nasdaq_holiday(date: NaiveDate) -> bool {
    match date.year() {
        2026 => contains(NASDAQ_2026, date),
        2027 => contains(NASDAQ_2027, date),
        2028 => contains(NASDAQ_2028, date),
        _ => false,
    }
}

/// Days when Nasdaq closes at 13:00 New York time.
pub fn is_nasdaq_early_close(date: NaiveDate) -> bool {
    match date.year() {
        2026 => contains(&[(11, 27), (12, 24)], date),
        2027 => contains(&[(11, 26)], date),
        2028 => contains(&[(7, 3), (11, 24)], date),
        _ => false,
    }
}

/// Days when the gold market has no session at all.
pub fn is_gold_holiday(date: NaiveDate) -> bool {
    let good_friday = match date.year() {
        2026 => (4, 3),
        2027 => (3, 26),
        2028 => (4, 14),
        _ => return contains(&[(1, 1), (12, 25)], date),
    };
    contains(&[(1, 1), good_friday, (12, 25)], date)
}
