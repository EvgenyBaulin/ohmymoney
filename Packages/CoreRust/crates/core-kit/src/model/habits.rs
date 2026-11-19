//! Port of CoreKit/Model/Habits.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// What a badge is for. A streak of days with an entry, a month with a count of the accounts, and a
    /// series of such months in a row. No badge compares the owner with anybody: each is about his own
    /// habit. A kind a newer build writes is kept as text and shown as nothing (`HabitBadge.kind`).
    pub enum HabitBadgeKind {
        /// 7 days of entry in a row.
        Entry7 = "entry7",
        /// 30 days of entry in a row.
        Entry30 = "entry30",
        /// 100 days of entry in a row.
        Entry100 = "entry100",
        /// A month in which the accounts were counted at least once.
        CountMonth = "countMonth",
        /// Three months in a row with a count.
        Count3 = "count3",
        /// Twelve months in a row with a count.
        Count12 = "count12",
    }
}

/// A badge the owner earned (`habit_badges`). Once written it stays: an edit of the past that
/// would no longer earn it never takes it back. Keyed by what it is about, so the same badge
/// earned on two devices is one row.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HabitBadge {
    /// The kind as stored; `kind` reads it.
    pub kind_text: String,
    /// The first day of the streak (`YYYY-MM-DD`) or the month of the count (`YYYY-MM`); for a
    /// series of months, its first month.
    pub period: String,
    /// The owner's day the badge was earned on.
    pub earned_on: DateOnly,
    /// The instant it was written.
    pub earned_at: Instant,
}

impl Default for HabitBadge {
    fn default() -> Self {
        HabitBadge {
            kind_text: Default::default(),
            period: Default::default(),
            earned_on: Default::default(),
            earned_at: Default::default(),
        }
    }
}

/// «Сегодня трат не было»: the owner said nothing was spent on a day (`no_spend_days`). The day
/// counts in the streak as a day with an entry.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoSpendDay {
    pub day: DateOnly,
    pub marked_at: Instant,
}

impl Default for NoSpendDay {
    fn default() -> Self {
        NoSpendDay { day: Default::default(), marked_at: Default::default() }
    }
}

/// The settings of the habits kept as keys of the `settings` table: they travel with the archive
/// and between devices. An absent key reads as its default.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HabitSettings {
    /// After how many days without an operation typed by hand «Стоит посмотреть» offers to restore
    /// them.
    pub missed_days_after: i64,
}

impl Default for HabitSettings {
    fn default() -> Self {
        HabitSettings { missed_days_after: HabitSettings::DEFAULT_MISSED_DAYS_AFTER }
    }
}

/// «Зачем коплю»: why the owner saves for a goal, in his words.
pub struct GoalWhy;

impl GoalWhy {
    pub const MAX_LENGTH: usize = 300;

    pub fn clean(value: Option<&str>) -> Option<String> {
        let trimmed = text::trimmed(value?);
        if trimmed.is_empty() {
            return None;
        }
        Some(text::prefix(trimmed, Self::MAX_LENGTH))
    }
}

/// Where the habits are kept: their tables and their files of the export.
pub struct HabitStorage;

impl HabitStorage {
    pub const BADGES_TABLE: &'static str = "habit_badges";
    pub const BADGES_CSV: &'static str = "habit_badges.csv";
    pub const NO_SPEND_TABLE: &'static str = "no_spend_days";
    pub const NO_SPEND_CSV: &'static str = "no_spend_days.csv";
}

impl HabitBadgeKind {
    pub fn streak_days(self) -> Option<i64> {
        match self {
            Self::Entry7 => Some(7),
            Self::Entry30 => Some(30),
            Self::Entry100 => Some(100),
            _ => None,
        }
    }

    pub fn count_months(self) -> Option<i64> {
        match self {
            Self::CountMonth => Some(1),
            Self::Count3 => Some(3),
            Self::Count12 => Some(12),
            _ => None,
        }
    }

    pub const STREAKS: [HabitBadgeKind; 3] = [Self::Entry7, Self::Entry30, Self::Entry100];
    pub const COUNTS: [HabitBadgeKind; 3] = [Self::CountMonth, Self::Count3, Self::Count12];
}

impl HabitBadge {
    pub fn new(kind: HabitBadgeKind, period: &str, earned_on: DateOnly, earned_at: Instant) -> Self {
        HabitBadge { kind_text: kind.raw_value().to_string(), period: period.to_string(), earned_on, earned_at }
    }

    pub fn kind(&self) -> Option<HabitBadgeKind> {
        HabitBadgeKind::from_raw_value(&self.kind_text)
    }

    pub fn key(&self) -> String {
        Self::key_of(&self.kind_text, &self.period)
    }

    pub fn id(&self) -> String {
        self.key()
    }

    pub fn key_of(kind: &str, period: &str) -> String {
        format!("{kind}:{period}")
    }
}

impl HabitSettings {
    pub const MISSED_DAYS_AFTER_KEY: &'static str = "habits.missedDaysAfter";
    pub const STORAGE_KEYS: [&'static str; 1] = [Self::MISSED_DAYS_AFTER_KEY];
    pub const DEFAULT_MISSED_DAYS_AFTER: i64 = 3;
    pub const MISSED_DAYS_RANGE: std::ops::RangeInclusive<i64> = 2..=14;

    pub fn new(missed_days_after: i64) -> Self {
        HabitSettings { missed_days_after: missed_days_after.clamp(2, 14) }
    }

    pub fn from_stored_values(values: &BTreeMap<String, String>) -> Self {
        Self::new(
            values
                .get(Self::MISSED_DAYS_AFTER_KEY)
                .and_then(|v| text::trimmed_spaces(v).parse::<i64>().ok())
                .unwrap_or(Self::DEFAULT_MISSED_DAYS_AFTER),
        )
    }

    pub fn stored_values(&self) -> BTreeMap<String, String> {
        BTreeMap::from([(Self::MISSED_DAYS_AFTER_KEY.to_string(), self.missed_days_after.to_string())])
    }
}
