//! Port of CoreAccounting/Accounts/DepositSchedule.swift.

use core_kit::kit::date_only::civil;
use core_kit::model::{DepositTerms, InterestPeriod};
use core_kit::{DateOnly, MonthKey};

/// One period of a deposit's interest: the days after `start` through `pay_date` earn what is
/// paid on `pay_date`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DepositPeriod {
    pub start: DateOnly,
    pub pay_date: DateOnly,
}

/// When a deposit or a savings account pays its interest.
pub struct DepositSchedule;

impl DepositSchedule {
    /// The pay dates after `after` through `through`, in order: monthly on the day of the terms
    /// (else the day it was opened, else the last day), quarterly from the month of opening (or
    /// at the ends of calendar quarters), or once at the end; a deposit that ends pays its last,
    /// shorter period on its last day.
    pub fn pay_dates(terms: &DepositTerms, after: DateOnly, through: DateOnly) -> Vec<DateOnly> {
        let mut upper = through;
        if let Some(ends) = terms.ends_on
            && ends < upper
        {
            upper = ends;
        }
        if after >= upper {
            return Vec::new();
        }
        let mut dates: Vec<DateOnly> = Vec::new();
        let take = |day: DateOnly, dates: &mut Vec<DateOnly>| {
            if day <= after || day > upper {
                return;
            }
            if terms.opened_on.is_some_and(|opened| day <= opened) {
                return;
            }
            dates.push(day);
        };
        match terms.period {
            InterestPeriod::AtEnd => {
                if let Some(ends) = terms.ends_on {
                    take(ends, &mut dates);
                }
            }
            InterestPeriod::Monthly => {
                let day = terms.day.or(terms.opened_on.map(|o| o.day)).unwrap_or(31);
                let mut month = after.month_key();
                while month <= upper.month_key() {
                    take(DepositDays::day(day, month), &mut dates);
                    month = DepositDays::adding_months(1, month);
                }
            }
            InterestPeriod::Quarterly => {
                let day = terms.day.or(terms.opened_on.map(|o| o.day)).unwrap_or(31);
                let anchor = terms.opened_on.map(|o| o.month_key()).unwrap_or(MonthKey::new(1970, 3));
                let mut month = after.month_key();
                let offset = DepositDays::month_index(month) - DepositDays::month_index(anchor);
                let remainder = ((offset % 3) + 3) % 3;
                if remainder != 0 {
                    month = DepositDays::adding_months(3 - remainder, month);
                }
                while month <= upper.month_key() {
                    take(DepositDays::day(day, month), &mut dates);
                    month = DepositDays::adding_months(3, month);
                }
            }
        }
        // The last period of a deposit that ends between two pay dates is paid on its last day.
        if terms.period != InterestPeriod::AtEnd
            && let Some(ends) = terms.ends_on
            && ends > after
            && ends <= upper
            && dates.last() != Some(&ends)
        {
            take(ends, &mut dates);
        }
        dates
    }

    /// The period the day `day` earns in; `None` when it earns in none.
    pub fn period(terms: &DepositTerms, day: DateOnly, first_count: Option<DateOnly>) -> Option<DepositPeriod> {
        if terms.ends_on.is_some_and(|ends| day > ends) {
            return None;
        }
        if terms.opened_on.is_some_and(|opened| day <= opened) {
            return None;
        }
        let horizon = terms.ends_on.unwrap_or(DepositDays::adding_days(400, day));
        let pay_date = *Self::pay_dates(terms, DepositDays::adding_days(-1, day), horizon).first()?;
        let previous =
            Self::pay_dates(terms, DepositDays::adding_days(-400, pay_date), DepositDays::adding_days(-1, pay_date))
                .last()
                .copied();
        let start = previous.or(terms.opened_on).or(first_count)?;
        if start >= day {
            return None;
        }
        Some(DepositPeriod { start, pay_date })
    }
}

/// Plain day arithmetic for the deposits, independent of any time zone.
pub struct DepositDays;

impl DepositDays {
    /// Days since 1970-01-01 in the proleptic Gregorian calendar.
    pub fn serial(day: DateOnly) -> i64 {
        civil::day_number(day)
    }

    pub fn civil(serial: i64) -> DateOnly {
        civil::date(serial)
    }

    pub fn adding_days(days: i64, day: DateOnly) -> DateOnly {
        Self::civil(Self::serial(day) + days)
    }

    pub fn month_index(month: MonthKey) -> i64 {
        month.year * 12 + month.month - 1
    }

    pub fn adding_months(months: i64, month: MonthKey) -> MonthKey {
        let index = Self::month_index(month) + months;
        let year = if index >= 0 { index / 12 } else { (index - 11) / 12 };
        MonthKey::new(year, index - year * 12 + 1)
    }

    pub fn length(month: MonthKey) -> i64 {
        match month.month {
            2 => {
                let year = month.year;
                if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 { 29 } else { 28 }
            }
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// Day `day` of `month`, or its last day when the month is shorter.
    pub fn day(day: i64, month: MonthKey) -> DateOnly {
        DateOnly::new(month.year, month.month, day.clamp(1, Self::length(month)).min(Self::length(month)).max(1))
    }
}
