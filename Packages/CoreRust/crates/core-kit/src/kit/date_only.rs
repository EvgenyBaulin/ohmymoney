//! A calendar day without a time zone attached, and a calendar month. Day and month boundaries
//! are resolved by `CalendarContext`, which carries the time zone explicitly — the core never
//! reads the system time zone on its own.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::kit::core_error::CoreError;

/// A calendar day. The parts are kept as given: a day the calendar does not have (the 30th of
/// February) is resolved by `CalendarContext`, which rolls it over the way a calendar does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct DateOnly {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}

/// The integer of a part of an ISO date, as Swift's `Int(_:)` reads one: ASCII digits after an
/// optional sign, nothing else.
pub(crate) fn swift_int(text: &str) -> Option<i64> {
    text.parse::<i64>().ok()
}

/// The pieces of `text` between the dashes, the empty ones dropped (Swift's `split`).
fn dash_pieces(text: &str) -> Vec<&str> {
    text.split('-').filter(|piece| !piece.is_empty()).collect()
}

impl DateOnly {
    pub const fn new(year: i64, month: i64, day: i64) -> Self {
        DateOnly { year, month, day }
    }

    /// Parses an ISO 8601 calendar date (`2026-09-17`).
    pub fn from_iso(iso: &str) -> Option<Self> {
        let parts = dash_pieces(iso);
        if parts.len() != 3 {
            return None;
        }
        let year = swift_int(parts[0])?;
        let month = swift_int(parts[1])?;
        let day = swift_int(parts[2])?;
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        Some(DateOnly::new(year, month, day))
    }

    pub fn iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn month_key(&self) -> MonthKey {
        MonthKey::new(self.year, self.month)
    }
}

impl fmt::Display for DateOnly {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.iso())
    }
}

impl Serialize for DateOnly {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.iso())
    }
}

impl<'de> Deserialize<'de> for DateOnly {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        DateOnly::from_iso(&text).ok_or_else(|| serde::de::Error::custom(CoreError::InvalidDate))
    }
}

/// A calendar month. Months always start on the 1st.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct MonthKey {
    pub year: i64,
    pub month: i64,
}

impl MonthKey {
    pub const fn new(year: i64, month: i64) -> Self {
        MonthKey { year, month }
    }

    pub fn from_iso(iso: &str) -> Option<Self> {
        let parts = dash_pieces(iso);
        if parts.len() < 2 {
            return None;
        }
        let year = swift_int(parts[0])?;
        let month = swift_int(parts[1])?;
        if !(1..=12).contains(&month) {
            return None;
        }
        Some(MonthKey::new(year, month))
    }

    pub fn iso(&self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }

    pub fn first_day(&self) -> DateOnly {
        DateOnly::new(self.year, self.month, 1)
    }

    pub fn previous(&self) -> MonthKey {
        if self.month == 1 { MonthKey::new(self.year - 1, 12) } else { MonthKey::new(self.year, self.month - 1) }
    }

    pub fn next(&self) -> MonthKey {
        if self.month == 12 { MonthKey::new(self.year + 1, 1) } else { MonthKey::new(self.year, self.month + 1) }
    }
}

impl fmt::Display for MonthKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.iso())
    }
}

impl Serialize for MonthKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.iso())
    }
}

impl<'de> Deserialize<'de> for MonthKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        MonthKey::from_iso(&text).ok_or_else(|| serde::de::Error::custom(CoreError::InvalidDate))
    }
}

/// Day arithmetic of the proleptic Gregorian calendar (H. Hinnant's `days_from_civil` and
/// `civil_from_days`): days since 1970-01-01.
pub mod civil {
    use super::{DateOnly, MonthKey};

    pub fn day_number(date: DateOnly) -> i64 {
        let shifted_year = if date.month <= 2 { date.year - 1 } else { date.year };
        let era = (if shifted_year >= 0 { shifted_year } else { shifted_year - 399 }) / 400;
        let year_of_era = shifted_year - era * 400;
        let shifted_month = if date.month > 2 { date.month - 3 } else { date.month + 9 };
        let day_of_year = (153 * shifted_month + 2) / 5 + date.day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }

    pub fn date(day_number: i64) -> DateOnly {
        let shifted = day_number + 719_468;
        let era = (if shifted >= 0 { shifted } else { shifted - 146_096 }) / 146_097;
        let day_of_era = shifted - era * 146_097;
        let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
        let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
        let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
        DateOnly::new(year, month, day)
    }

    pub fn shift(date: DateOnly, days: i64) -> DateOnly {
        self::date(day_number(date) + days)
    }

    pub fn is_leap(year: i64) -> bool {
        (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
    }

    pub fn days_in_year(year: i64) -> i64 {
        if is_leap(year) { 366 } else { 365 }
    }

    pub fn days_in_month(year: i64, month: i64) -> i64 {
        match month {
            2 => {
                if is_leap(year) {
                    29
                } else {
                    28
                }
            }
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    /// The month `count` months after `month` (before it for a negative count).
    pub fn months(month: MonthKey, count: i64) -> MonthKey {
        let index = month.year * 12 + (month.month - 1) + count;
        let year = if index >= 0 { index / 12 } else { (index - 11) / 12 };
        MonthKey::new(year, index - year * 12 + 1)
    }

    /// The day a calendar makes of parts that may lie outside their range — the 30th of
    /// February is the 2nd of March, the 13th month is January of the next year, day 0 is the
    /// last day of the month before — the way Foundation's lenient calendar reads them.
    pub fn normalized(date: DateOnly) -> DateOnly {
        let month = months(MonthKey::new(date.year, 1), date.month - 1);
        shift(month.first_day(), date.day - 1)
    }

    /// 1 = Monday … 7 = Sunday of a valid day. 1970-01-01 was a Thursday.
    pub fn weekday_index(date: DateOnly) -> i64 {
        (day_number(date) + 3).rem_euclid(7) + 1
    }
}
