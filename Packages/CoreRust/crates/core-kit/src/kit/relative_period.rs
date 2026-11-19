//! A period named the way people say it: «this month», «last year», «September», «the last 30
//! days». It is kept as the words, not as the days, so a saved report called «last month» means
//! November in December, and a question can be read before any ledger exists.
//!
//! `resolved(today)` turns it into days. Weeks start on Monday, like everywhere else.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::kit::core_error::CoreError;
use crate::kit::date_only::{DateOnly, MonthKey, civil};
use crate::kit::text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RelativePeriod {
    Today,
    Yesterday,
    ThisWeek,
    LastWeek,
    ThisMonth,
    LastMonth,
    ThisQuarter,
    LastQuarter,
    ThisYear,
    LastYear,
    /// The given number of days, ending today and including it.
    LastDays(i64),
    /// The given number of whole months, the last of them the current one.
    LastMonths(i64),
    /// From here on the period no longer moves with the calendar.
    Month(MonthKey),
    Quarter {
        year: i64,
        number: i64,
    },
    Year(i64),
    Range(DateOnly, DateOnly),
}

impl RelativePeriod {
    /// Does the period move with `today`? «This month» does, «September 2026» does not.
    pub fn is_floating(&self) -> bool {
        !matches!(self, Self::Month(_) | Self::Quarter { .. } | Self::Year(_) | Self::Range(..))
    }

    /// The first and the last day, both included.
    pub fn resolved(&self, today: DateOnly) -> (DateOnly, DateOnly) {
        match *self {
            Self::Today => (today, today),
            Self::Yesterday => {
                let day = civil::shift(today, -1);
                (day, day)
            }
            Self::ThisWeek => {
                let start = Self::week_start(today);
                (start, civil::shift(start, 6))
            }
            Self::LastWeek => {
                let start = civil::shift(Self::week_start(today), -7);
                (start, civil::shift(start, 6))
            }
            Self::ThisMonth => Self::span_of_month(today.month_key()),
            Self::LastMonth => Self::span_of_month(today.month_key().previous()),
            Self::ThisQuarter => Self::span_of_quarter((today.month - 1) / 3 + 1, today.year),
            Self::LastQuarter => {
                let number = (today.month - 1) / 3 + 1;
                if number == 1 {
                    Self::span_of_quarter(4, today.year - 1)
                } else {
                    Self::span_of_quarter(number - 1, today.year)
                }
            }
            Self::ThisYear => Self::span_of_year(today.year),
            Self::LastYear => Self::span_of_year(today.year - 1),
            Self::LastDays(count) => (civil::shift(today, -(count.max(1) - 1)), today),
            Self::LastMonths(count) => {
                let first = civil::months(today.month_key(), -(count.max(1) - 1));
                (first.first_day(), Self::span_of_month(today.month_key()).1)
            }
            Self::Month(month) => Self::span_of_month(month),
            Self::Quarter { year, number } => Self::span_of_quarter(number, year),
            Self::Year(year) => Self::span_of_year(year),
            Self::Range(start, end) => (start, end),
        }
    }

    /// The same words with the days fixed: what «last month» meant on `today`.
    pub fn fixed(&self, today: DateOnly) -> RelativePeriod {
        if !self.is_floating() {
            return *self;
        }
        let (start, end) = self.resolved(today);
        match self {
            Self::ThisMonth | Self::LastMonth => Self::Month(start.month_key()),
            Self::ThisYear | Self::LastYear => Self::Year(start.year),
            Self::ThisQuarter | Self::LastQuarter => {
                Self::Quarter { year: start.year, number: (start.month - 1) / 3 + 1 }
            }
            _ => Self::Range(start, end),
        }
    }

    /// The floating period that is «now» for a kind that has a past form: «last year» is
    /// compared with «this year», «last month» with «this month». `None` when there is none.
    pub fn current_counterpart(&self) -> Option<RelativePeriod> {
        match self {
            Self::LastWeek => Some(Self::ThisWeek),
            Self::LastMonth => Some(Self::ThisMonth),
            Self::LastQuarter => Some(Self::ThisQuarter),
            Self::LastYear => Some(Self::ThisYear),
            Self::Yesterday => Some(Self::Today),
            _ => None,
        }
    }

    /// The period right before this one, fixed to its days: the month before a month, the year
    /// before a year, the same number of days before a span of days.
    pub fn previous(&self, today: DateOnly) -> RelativePeriod {
        let (start, end) = self.resolved(today);
        match *self {
            Self::ThisMonth | Self::LastMonth | Self::Month(_) => Self::Month(start.month_key().previous()),
            Self::ThisYear | Self::LastYear | Self::Year(_) => Self::Year(start.year - 1),
            Self::ThisQuarter | Self::LastQuarter | Self::Quarter { .. } => {
                let number = (start.month - 1) / 3 + 1;
                if number == 1 {
                    Self::Quarter { year: start.year - 1, number: 4 }
                } else {
                    Self::Quarter { year: start.year, number: number - 1 }
                }
            }
            Self::LastMonths(count) => {
                let first = civil::months(start.month_key(), -count.max(1));
                Self::Range(first.first_day(), Self::span_of_month(civil::months(first, count.max(1) - 1)).1)
            }
            _ => {
                let length = civil::day_number(end) - civil::day_number(start) + 1;
                Self::Range(civil::shift(start, -length), civil::shift(start, -1))
            }
        }
    }

    /// The form kept in a saved report and handed to a language model: `this_month`,
    /// `month:2026-09`, `quarter:2026-Q3`, `year:2025`, `last_days:30`,
    /// `range:2026-09-01..2026-09-30`.
    pub fn token(&self) -> String {
        match self {
            Self::Today => "today".into(),
            Self::Yesterday => "yesterday".into(),
            Self::ThisWeek => "this_week".into(),
            Self::LastWeek => "last_week".into(),
            Self::ThisMonth => "this_month".into(),
            Self::LastMonth => "last_month".into(),
            Self::ThisQuarter => "this_quarter".into(),
            Self::LastQuarter => "last_quarter".into(),
            Self::ThisYear => "this_year".into(),
            Self::LastYear => "last_year".into(),
            Self::LastDays(count) => format!("last_days:{count}"),
            Self::LastMonths(count) => format!("last_months:{count}"),
            Self::Month(month) => format!("month:{}", month.iso()),
            Self::Quarter { year, number } => format!("quarter:{year}-Q{number}"),
            Self::Year(year) => format!("year:{year}"),
            Self::Range(start, end) => format!("range:{}..{}", start.iso(), end.iso()),
        }
    }

    pub fn from_token(token: &str) -> Option<RelativePeriod> {
        let text = text::lowercased(text::trimmed_spaces(token));
        let simple = match text.as_str() {
            "today" => Some(Self::Today),
            "yesterday" => Some(Self::Yesterday),
            "this_week" => Some(Self::ThisWeek),
            "last_week" => Some(Self::LastWeek),
            "this_month" => Some(Self::ThisMonth),
            "last_month" => Some(Self::LastMonth),
            "this_quarter" => Some(Self::ThisQuarter),
            "last_quarter" => Some(Self::LastQuarter),
            "this_year" => Some(Self::ThisYear),
            "last_year" => Some(Self::LastYear),
            _ => None,
        };
        if simple.is_some() {
            return simple;
        }
        let (kind, value) = text.split_once(':')?;
        // Swift's `split(maxSplits: 1)` drops an empty first piece: «:x» is one piece, refused.
        if kind.is_empty() || value.is_empty() {
            return None;
        }
        match kind {
            "last_days" => {
                let count = value.parse::<i64>().ok()?;
                (1..=3_660).contains(&count).then_some(Self::LastDays(count))
            }
            "last_months" => {
                let count = value.parse::<i64>().ok()?;
                (1..=120).contains(&count).then_some(Self::LastMonths(count))
            }
            "month" => {
                let month = MonthKey::from_iso(value)?;
                (text::count(value) == 7).then_some(Self::Month(month))
            }
            "quarter" => {
                let pieces: Vec<&str> = value.split('-').filter(|p| !p.is_empty()).collect();
                if pieces.len() != 2 {
                    return None;
                }
                let year = pieces[0].parse::<i64>().ok()?;
                let number = pieces[1].strip_prefix('q')?.parse::<i64>().ok()?;
                (1..=4).contains(&number).then_some(Self::Quarter { year, number })
            }
            "year" => {
                let year = value.parse::<i64>().ok()?;
                (1900..=2200).contains(&year).then_some(Self::Year(year))
            }
            "range" => {
                let pieces: Vec<&str> = value.split("..").collect();
                if pieces.len() != 2 {
                    return None;
                }
                let start = DateOnly::from_iso(pieces[0])?;
                let end = DateOnly::from_iso(pieces[1])?;
                (start <= end).then_some(Self::Range(start, end))
            }
            _ => None,
        }
    }

    fn week_start(date: DateOnly) -> DateOnly {
        // 1970-01-01 was a Thursday: day 0 has Monday-based index 3.
        let index = (civil::day_number(date) + 3).rem_euclid(7);
        civil::shift(date, -index)
    }

    pub fn last_day(month: MonthKey) -> DateOnly {
        DateOnly::new(month.year, month.month, civil::days_in_month(month.year, month.month))
    }

    fn span_of_month(month: MonthKey) -> (DateOnly, DateOnly) {
        (month.first_day(), Self::last_day(month))
    }

    fn span_of_quarter(number: i64, year: i64) -> (DateOnly, DateOnly) {
        let first = MonthKey::new(year, (number.clamp(1, 4) - 1) * 3 + 1);
        (first.first_day(), Self::last_day(civil::months(first, 2)))
    }

    fn span_of_year(year: i64) -> (DateOnly, DateOnly) {
        (DateOnly::new(year, 1, 1), DateOnly::new(year, 12, 31))
    }
}

impl Serialize for RelativePeriod {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.token())
    }
}

impl<'de> Deserialize<'de> for RelativePeriod {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        RelativePeriod::from_token(&text).ok_or_else(|| serde::de::Error::custom(CoreError::InvalidDate))
    }
}
