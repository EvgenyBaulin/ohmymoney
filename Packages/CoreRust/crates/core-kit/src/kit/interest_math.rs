//! The interest of loans and deposits, in `Decimal` throughout and rounded once, where the bank
//! rounds — at a payment or a payout (`cents`).
//!
//! A day earns on the balance it starts with: the balance of day d is the balance at the end of
//! d − 1, so money that comes on a day earns from the next one, and money that leaves on a day
//! still earns that day. A day earns the yearly rate over the days of its own year: 1/365 of it,
//! 1/366 in a leap year. No day is rounded on its own, so the interest of two stretches one
//! after the other is the interest of both together.

use std::collections::BTreeMap;

use rust_decimal::Decimal;

use crate::kit::amount_e4::AmountE4;
use crate::kit::date_only::{DateOnly, civil};
use crate::kit::decimal_math;

pub struct InterestMath;

const HUNDRED: Decimal = Decimal::ONE_HUNDRED;

impl InterestMath {
    /// The share of the yearly `percent` one day of the year of `day` earns: percent / 100 /
    /// 365, or / 366 in a leap year.
    pub fn day_rate(percent: Decimal, day: DateOnly) -> Decimal {
        percent / HUNDRED / Decimal::from(civil::days_in_year(day.year))
    }

    /// The interest the days after `after` through `through` earn at the yearly `percent`, in
    /// units of the currency (not rounded).
    ///
    /// `segments` is the balance in steps: from the end of the day `from` on, the balance is
    /// `amount`, until the next step; before the first step it is zero. Their order does not
    /// matter; of two steps on the same day the later in the list holds. Nothing when `through`
    /// is not after `after`.
    pub fn accrue(segments: &[(DateOnly, AmountE4)], percent: Decimal, after: DateOnly, through: DateOnly) -> Decimal {
        let first = civil::day_number(after) + 1;
        let last = civil::day_number(through);
        if last < first || percent.is_zero() || segments.is_empty() {
            return Decimal::ZERO;
        }
        let mut by_day: BTreeMap<i64, AmountE4> = BTreeMap::new();
        for (from, amount) in segments {
            by_day.insert(civil::day_number(*from), *amount);
        }
        let steps: Vec<(i64, AmountE4)> = by_day.into_iter().collect();

        let mut balance = AmountE4::ZERO;
        let mut next = 0;
        while next < steps.len() && steps[next].0 < first {
            balance = steps[next].1;
            next += 1;
        }
        let mut weighted: BTreeMap<i64, Decimal> = BTreeMap::new();
        let mut day = first;
        while day <= last {
            let mut end = last;
            if next < steps.len() {
                end = end.min(steps[next].0);
            }
            let year = civil::date(day).year;
            end = end.min(civil::day_number(DateOnly::new(year, 12, 31)));
            if !balance.is_zero() {
                let entry = weighted.entry(civil::days_in_year(year)).or_insert(Decimal::ZERO);
                let days = balance.decimal().checked_mul(Decimal::from(end - day + 1));
                match days.and_then(|value| entry.checked_add(value)) {
                    Some(value) => *entry = value,
                    // Foundation's decimal turns an overflow into NaN, and NaN interest comes
                    // to nothing at the cent; so does this.
                    None => return Decimal::ZERO,
                }
            }
            day = end + 1;
            while next < steps.len() && steps[next].0 < day {
                balance = steps[next].1;
                next += 1;
            }
        }
        let mut total = Decimal::ZERO;
        for (length, sum) in weighted {
            let part = sum
                .checked_mul(percent)
                .map(|value| value / HUNDRED / Decimal::from(length))
                .and_then(|value| total.checked_add(value));
            match part {
                Some(value) => total = value,
                None => return Decimal::ZERO,
            }
        }
        total
    }

    /// `value` to the cent, half away from zero, as stored units.
    pub fn cents(value: Decimal) -> AmountE4 {
        let rounded = decimal_math::round(value, 2);
        AmountE4::from_decimal(rounded).unwrap_or(AmountE4::ZERO)
    }

    /// The monthly payment of an annuity: `principal` repaid in `months` equal payments at the
    /// yearly `percent`, A = P·r / (1 − (1 + r)^−n) with r = percent / 1200, to the cent.
    /// Without interest it is the principal over the months. Zero for nothing to repay or no
    /// months.
    pub fn annuity(principal: AmountE4, percent: Decimal, months: i64) -> AmountE4 {
        if principal.raw <= 0 || months < 1 {
            return AmountE4::ZERO;
        }
        let monthly = percent / Decimal::from(1200);
        if monthly <= Decimal::ZERO {
            return Self::cents(principal.decimal() / Decimal::from(months));
        }
        let mut growth = Decimal::ONE;
        for _ in 0..months {
            match growth.checked_mul(Decimal::ONE + monthly) {
                Some(next) => growth = next,
                None => return AmountE4::ZERO,
            }
        }
        let Some(denominator) = Decimal::ONE.checked_sub(Decimal::ONE / growth) else {
            return AmountE4::ZERO;
        };
        match (principal.decimal() * monthly).checked_div(denominator) {
            Some(payment) => Self::cents(payment),
            None => AmountE4::ZERO,
        }
    }

    pub fn days_in_year(year: i64) -> i64 {
        civil::days_in_year(year)
    }

    /// Days since 1970-01-01 in the proleptic Gregorian calendar.
    pub fn serial(day: DateOnly) -> i64 {
        civil::day_number(day)
    }

    /// The day of a serial number.
    pub fn civil(serial: i64) -> DateOnly {
        civil::date(serial)
    }
}
