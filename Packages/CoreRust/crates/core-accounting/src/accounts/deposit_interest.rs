//! Port of CoreAccounting/Accounts/DepositInterest.swift.

use std::collections::{BTreeMap, BTreeSet};

use core_kit::kit::interest_math::InterestMath;
use core_kit::model::{BalanceKey, DepositTerms, InterestBase};
use core_kit::{AmountE4, DateOnly, Decimal, Instant};

use crate::accounts::account_balances::AccountBalances;
use crate::accounts::deposit_schedule::{DepositDays, DepositPeriod, DepositSchedule};

/// A balance from a day on.
pub type Segment = (DateOnly, AmountE4);

/// The interest a deposit or a savings account earns, worked out on the balance at the end of
/// each day, never stored.
pub struct DepositInterest;

impl DepositInterest {
    /// The balance of the pair `key` in steps from `from` through `through`: the balance at the
    /// end of each day. `None` while the pair was never counted, and when `through` is before
    /// `from`.
    pub fn segments(
        key: &BalanceKey,
        balances: &AccountBalances,
        from: DateOnly,
        through: DateOnly,
        today: DateOnly,
    ) -> Option<Vec<Segment>> {
        if balances.anchors(key).is_empty() || from > through {
            return None;
        }
        // After the later of today and the last movement written ahead, nothing changes.
        let mut last = balances.day(balances.moment_ahead(key));
        if today > last {
            last = today;
        }
        if through < last {
            last = through;
        }
        let mut ends = DayEnds::new(balances);
        let mut steps: Vec<Segment> = Vec::new();
        let mut serial = DepositDays::serial(from);
        let last_serial = DepositDays::serial(last).max(serial);
        while serial <= last_serial {
            let day = DepositDays::civil(serial);
            let amount = balances.balance(key, ends.end(day)).unwrap_or_default();
            if steps.last().map(|s| s.1) != Some(amount) {
                steps.push((day, amount));
            }
            serial += 1;
        }
        Some(steps)
    }

    /// The interest of `period` earned through `through`, not rounded: on the balance of each day
    /// or on the lowest balance of each month, at the rate that holds on each day.
    pub fn accrued(terms: &DepositTerms, segments: &[Segment], period: DepositPeriod, through: DateOnly) -> Decimal {
        let end = through.min(period.pay_date);
        if end <= period.start {
            return Decimal::ZERO;
        }
        let steps: Vec<Segment> = if terms.base == InterestBase::MinBalance {
            Self::monthly_minimum(segments, period.start, end)
        } else {
            segments.to_vec()
        };
        let (Some(next), Some(on)) =
            (terms.next_rate.filter(|n| *n > Decimal::ZERO), terms.next_rate_on.filter(|o| *o <= end))
        else {
            return InterestMath::accrue(&steps, terms.rate, period.start, end);
        };
        // A day earns at the rate that holds on it: the days before `on` at the current one.
        let last_old = DepositDays::adding_days(-1, on);
        if last_old <= period.start {
            return InterestMath::accrue(&steps, next, period.start, end);
        }
        InterestMath::accrue(&steps, terms.rate, period.start, last_old)
            + InterestMath::accrue(&steps, next, last_old, end)
    }

    /// `segments` with each calendar month held at the lowest balance any of its days earns on.
    pub fn monthly_minimum(segments: &[Segment], after: DateOnly, through: DateOnly) -> Vec<Segment> {
        let mut by_day: BTreeMap<i64, AmountE4> = BTreeMap::new();
        for segment in segments {
            by_day.insert(DepositDays::serial(segment.0), segment.1);
        }
        let steps: Vec<(i64, AmountE4)> = by_day.into_iter().collect();
        let last = DepositDays::serial(through);
        let mut month_start = DepositDays::serial(after) + 1;
        let mut result: Vec<Segment> = Vec::new();
        let mut balance = AmountE4::ZERO;
        let mut index = 0;
        while month_start <= last {
            let first = DepositDays::civil(month_start);
            let month_end =
                DepositDays::serial(DateOnly::new(first.year, first.month, DepositDays::length(first.month_key())))
                    .min(last);
            let mut lowest: Option<AmountE4> = None;
            for day in month_start..=month_end {
                // A day earns on the balance at the end of the day before it.
                while index < steps.len() && steps[index].0 < day {
                    balance = steps[index].1;
                    index += 1;
                }
                lowest = Some(lowest.map_or(balance, |l| l.min(balance)));
            }
            result.push((DepositDays::civil(month_start - 1), lowest.unwrap_or_default()));
            month_start = month_end + 1;
        }
        result
    }

    /// The interest `period` is expected to pay on its pay date, to the cent.
    pub fn expected(terms: &DepositTerms, segments: &[Segment], period: DepositPeriod) -> AmountE4 {
        InterestMath::cents(Self::accrued(terms, segments, period, period.pay_date))
    }

    /// What the deposit is still expected to pay from `today` to the day it ends, to the cent.
    /// `None` for a savings account; zero for a deposit that has ended.
    pub fn projection_to_end(terms: &DepositTerms, segments: &[Segment], today: DateOnly) -> Option<AmountE4> {
        let ends = terms.ends_on?;
        let dates = DepositSchedule::pay_dates(terms, today, ends);
        let Some(first) = dates.first() else { return Some(AmountE4::ZERO) };
        let Some(opening) = DepositSchedule::period(terms, *first, segments.iter().map(|s| s.0).min()) else {
            return Some(AmountE4::ZERO);
        };
        let mut steps = segments.to_vec();
        let mut start = opening.start;
        let mut total = AmountE4::ZERO;
        for pay_date in dates {
            let amount = Self::expected(terms, &steps, DepositPeriod { start, pay_date });
            total += amount;
            if terms.capitalizes() && !amount.is_zero() {
                steps = Self::compounded(&steps, &[(pay_date, amount)]);
            }
            start = pay_date;
        }
        Some(total)
    }

    /// `segments` with money joining the balance from the end of its day on.
    pub fn compounded(segments: &[Segment], extras: &[(DateOnly, AmountE4)]) -> Vec<Segment> {
        if extras.is_empty() {
            return segments.to_vec();
        }
        let mut by_day: BTreeMap<DateOnly, AmountE4> = BTreeMap::new();
        for segment in segments {
            by_day.insert(segment.0, segment.1);
        }
        let original: Vec<(DateOnly, AmountE4)> = by_day.into_iter().collect();
        let mut days: BTreeSet<DateOnly> = original.iter().map(|o| o.0).collect();
        for extra in extras {
            days.insert(extra.0);
        }
        let mut result = Vec::new();
        let mut index = 0;
        let mut base = AmountE4::ZERO;
        for day in days {
            while index < original.len() && original[index].0 <= day {
                base = original[index].1;
                index += 1;
            }
            let added = AmountE4::sum(extras.iter().filter(|e| e.0 <= day).map(|e| e.1));
            result.push((day, base + added));
        }
        result
    }
}

/// The last instant of a day in the calendar of the balances, found once and then reused as long
/// as the offset of the time zone holds.
pub struct DayEnds<'a> {
    balances: &'a AccountBalances,
    offset: Option<i64>,
}

impl<'a> DayEnds<'a> {
    pub fn new(balances: &'a AccountBalances) -> Self {
        DayEnds { balances, offset: None }
    }

    /// The last millisecond of `day`: moments are kept to the millisecond.
    pub fn end(&mut self, day: DateOnly) -> Instant {
        let utc_next = (DepositDays::serial(day) + 1) * 86_400_000;
        if let Some(offset) = self.offset {
            let start = Instant::from_millis(utc_next + offset);
            if self.is_start_of_the_next_day(start, day) {
                return start.adding_millis(-1);
            }
        }
        // The next day starts within fifteen hours of midnight UTC in every time zone.
        let mut low = utc_next - 15 * 3_600_000;
        let mut high = utc_next + 15 * 3_600_000;
        while low < high {
            let middle = low + (high - low) / 2;
            if self.balances.day(Instant::from_millis(middle)) > day {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        self.offset = Some(low - utc_next);
        Instant::from_millis(low).adding_millis(-1)
    }

    fn is_start_of_the_next_day(&self, instant: Instant, day: DateOnly) -> bool {
        self.balances.day(instant) > day && self.balances.day(instant.adding_millis(-1)) <= day
    }
}
