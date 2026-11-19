//! Port of CoreAnalytics/Period.swift.

use std::fmt;

use core_kit::kit::date_only::civil;
use core_kit::{DateOnly, MonthKey};

/// Day arithmetic of `DateOnly` the analytics use: days since 1970-01-01, weekdays, months.
pub trait DayArithmetic {
    fn day_number(&self) -> i64;
    fn from_day_number(day_number: i64) -> DateOnly;
    fn adding_days(&self, days: i64) -> DateOnly;
    /// Days from `self` to `other`: positive when `other` is later.
    fn days_to(&self, other: DateOnly) -> i64;
    /// 1 = Monday … 7 = Sunday.
    fn weekday(&self) -> i64;
    /// The Monday that starts the week of this day.
    fn week_start(&self) -> DateOnly;
    /// The same day `months` months later, clipped to the length of that month.
    fn adding_months(&self, months: i64) -> DateOnly;
}

impl DayArithmetic for DateOnly {
    fn day_number(&self) -> i64 {
        civil::day_number(*self)
    }

    fn from_day_number(day_number: i64) -> DateOnly {
        civil::date(day_number)
    }

    fn adding_days(&self, days: i64) -> DateOnly {
        civil::date(self.day_number() + days)
    }

    fn days_to(&self, other: DateOnly) -> i64 {
        other.day_number() - self.day_number()
    }

    fn weekday(&self) -> i64 {
        let index = (self.day_number() + 3) % 7;
        (if index < 0 { index + 7 } else { index }) + 1
    }

    fn week_start(&self) -> DateOnly {
        self.adding_days(1 - self.weekday())
    }

    fn adding_months(&self, months: i64) -> DateOnly {
        let target = self.month_key().adding_months(months);
        DateOnly::new(target.year, target.month, self.day.min(target.day_count()))
    }
}

/// Month arithmetic the analytics use.
pub trait MonthArithmetic {
    fn day_count(&self) -> i64;
    fn last_day(&self) -> DateOnly;
    fn adding_months(&self, months: i64) -> MonthKey;
    /// Whole months from `self` to `other`: positive when `other` is later.
    fn months_to(&self, other: MonthKey) -> i64;
    /// Every month from `first` through `last`, both included; empty when `last` is earlier.
    fn range(first: MonthKey, last: MonthKey) -> Vec<MonthKey>;
}

impl MonthArithmetic for MonthKey {
    fn day_count(&self) -> i64 {
        match self.month {
            2 => {
                let leap = (self.year % 4 == 0 && self.year % 100 != 0) || self.year % 400 == 0;
                if leap { 29 } else { 28 }
            }
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    fn last_day(&self) -> DateOnly {
        DateOnly::new(self.year, self.month, self.day_count())
    }

    fn adding_months(&self, months: i64) -> MonthKey {
        let index = self.year * 12 + (self.month - 1) + months;
        let year = if index >= 0 { index / 12 } else { (index - 11) / 12 };
        MonthKey::new(year, index - year * 12 + 1)
    }

    fn months_to(&self, other: MonthKey) -> i64 {
        (other.year * 12 + other.month) - (self.year * 12 + self.month)
    }

    fn range(first: MonthKey, last: MonthKey) -> Vec<MonthKey> {
        let count = first.months_to(last);
        if count < 0 {
            return Vec::new();
        }
        (0..=count).map(|m| first.adding_months(m)).collect()
    }
}

/// An inclusive span of days. Empty when `end` is before `start`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DayRange {
    pub start: DateOnly,
    pub end: DateOnly,
}

impl DayRange {
    pub fn new(start: DateOnly, end: DateOnly) -> Self {
        DayRange { start, end }
    }

    pub fn is_empty(&self) -> bool {
        self.end < self.start
    }

    pub fn day_count(&self) -> i64 {
        (self.start.days_to(self.end) + 1).max(0)
    }

    pub fn contains(&self, day: DateOnly) -> bool {
        day >= self.start && day <= self.end
    }

    /// The overlap of two spans; empty when they do not meet.
    pub fn clamped(&self, other: DayRange) -> DayRange {
        DayRange::new(self.start.max(other.start), self.end.min(other.end))
    }

    /// Every calendar month the span touches, in order.
    pub fn months(&self) -> Vec<MonthKey> {
        if self.is_empty() { Vec::new() } else { MonthKey::range(self.start.month_key(), self.end.month_key()) }
    }

    pub fn days(&self) -> Vec<DateOnly> {
        if self.is_empty() { Vec::new() } else { (0..self.day_count()).map(|d| self.start.adding_days(d)).collect() }
    }
}

impl fmt::Display for DayRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}…{}", self.start.iso(), self.end.iso())
    }
}

/// What a period is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PeriodKind {
    Month(MonthKey),
    Year(i64),
    /// Twelve months, the last of them the given one.
    TwelveMonths(MonthKey),
    Days,
}

/// A period of the Analytics, Reports and Transactions windows. A period made of whole months
/// attributes income by the month it is for; a span of days that cuts a month takes income by
/// date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Period {
    pub kind: PeriodKind,
    pub range: DayRange,
}

impl Period {
    pub fn month(month: MonthKey) -> Period {
        Period { kind: PeriodKind::Month(month), range: DayRange::new(month.first_day(), month.last_day()) }
    }

    pub fn year(year: i64) -> Period {
        Period {
            kind: PeriodKind::Year(year),
            range: DayRange::new(DateOnly::new(year, 1, 1), DateOnly::new(year, 12, 31)),
        }
    }

    pub fn twelve_months(last: MonthKey) -> Period {
        Period {
            kind: PeriodKind::TwelveMonths(last),
            range: DayRange::new(last.adding_months(-11).first_day(), last.last_day()),
        }
    }

    pub fn days(range: DayRange) -> Period {
        Period { kind: PeriodKind::Days, range }
    }

    /// From the 1st of the current month through today.
    pub fn month_to_date(today: DateOnly) -> Period {
        Period::days(DayRange::new(today.month_key().first_day(), today))
    }

    /// From the 1st of the previous month through the same day number, clipped to that month.
    pub fn same_span_of_previous_month(today: DateOnly) -> Period {
        let previous = today.month_key().previous();
        Period::days(DayRange::new(
            previous.first_day(),
            DateOnly::new(previous.year, previous.month, today.day.min(previous.day_count())),
        ))
    }

    /// Days missing from the previous month's comparison, without scaling either sum.
    pub fn previous_month_shorter_by(today: DateOnly) -> i64 {
        (Self::month_to_date(today).range.day_count() - Self::same_span_of_previous_month(today).range.day_count())
            .max(0)
    }

    pub fn start(&self) -> DateOnly {
        self.range.start
    }

    pub fn end(&self) -> DateOnly {
        self.range.end
    }

    pub fn months(&self) -> Vec<MonthKey> {
        self.range.months()
    }

    /// Starts on the 1st of a month and ends on the last day of a month.
    pub fn is_whole_months(&self) -> bool {
        !self.range.is_empty() && self.start().day == 1 && self.end() == self.end().month_key().last_day()
    }

    fn months_per_step(&self) -> Option<i64> {
        match self.kind {
            PeriodKind::Month(_) => Some(1),
            PeriodKind::Year(_) | PeriodKind::TwelveMonths(_) => Some(12),
            PeriodKind::Days => None,
        }
    }

    /// The period just before. A span of days moves back by its own length.
    pub fn previous(&self) -> Period {
        match self.kind {
            PeriodKind::Month(month) => Period::month(month.previous()),
            PeriodKind::Year(year) => Period::year(year - 1),
            PeriodKind::TwelveMonths(last) => Period::twelve_months(last.adding_months(-12)),
            PeriodKind::Days => {
                let length = self.range.day_count();
                Period::days(DayRange::new(self.start().adding_days(-length), self.start().adding_days(-1)))
            }
        }
    }

    /// Has the period ended by `today`?
    pub fn is_complete(&self, today: DateOnly) -> bool {
        self.end() < today
    }

    /// The part of the period up to `today`, and the same part of the previous period.
    pub fn comparison_spans(&self, today: DateOnly) -> (DayRange, DayRange) {
        let before = self.previous();
        if self.is_complete(today) {
            return (self.range, before.range);
        }
        let current = DayRange::new(self.start(), self.end().min(today));
        if current.is_empty() {
            return (current, DayRange::new(before.start(), before.start().adding_days(-1)));
        }
        let shifted_end = match self.months_per_step() {
            Some(step) => current.end.adding_months(-step),
            None => current.end.adding_days(-self.range.day_count()),
        };
        (current, DayRange::new(before.start(), shifted_end.min(before.end())))
    }
}
