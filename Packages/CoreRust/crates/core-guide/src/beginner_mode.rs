//! The mode of a beginner: which sections are quiet and until when.

use std::collections::BTreeMap;

use core_kit::DateOnly;

use crate::first_month::FirstMonth;

/// A part of the app the mode of a beginner quiets until it has something to say: it stays
/// visible and opens, only dimmed, with «Откроется, когда…» under its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BeginnerSection {
    /// The window «Аналитика»: its breakdowns say little before a couple of weeks of entries.
    Analytics,
    /// The window «Отчёты»: tables of months want a month of entries.
    Reports,
    /// «Капитал»: net worth wants counted balances.
    Capital,
    /// «Долги»: quiet only for an owner the starter set said has no loans, until the first week of
    /// entries — a loan is never hidden from somebody who has one.
    Debts,
}

impl BeginnerSection {
    pub const ALL_CASES: [BeginnerSection; 4] =
        [BeginnerSection::Analytics, BeginnerSection::Reports, BeginnerSection::Capital, BeginnerSection::Debts];

    pub fn raw_value(self) -> &'static str {
        match self {
            BeginnerSection::Analytics => "analytics",
            BeginnerSection::Reports => "reports",
            BeginnerSection::Capital => "capital",
            BeginnerSection::Debts => "debts",
        }
    }
}

/// What the mode of a beginner reads from the data: counts only.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BeginnerFacts {
    /// Days with entry (`HabitEntryDays`).
    pub entry_days: i64,
    /// The first day something was typed by hand; `None` before.
    pub first_entry: Option<DateOnly>,
    /// Counts of the accounts (the starting balances of the setup are not a count).
    pub counts: i64,
    /// Debts written down, closed ones included.
    pub debts: i64,
    /// The starter set said the owner has loans; `None` when he chose no set.
    pub has_loans: Option<bool>,
    pub today: DateOnly,
    /// Days with any live operations, including imported statements, for analysis and reports.
    pub analysis_entry_days: i64,
    pub analysis_first_entry: Option<DateOnly>,
}

impl BeginnerFacts {
    /// Facts of `today` and nothing else; the days for analysis follow the days of entry unless
    /// given.
    pub fn new(today: DateOnly) -> BeginnerFacts {
        BeginnerFacts {
            entry_days: 0,
            first_entry: None,
            counts: 0,
            debts: 0,
            has_loans: None,
            today,
            analysis_entry_days: 0,
            analysis_first_entry: None,
        }
    }

    /// The facts with the days for analysis taken from the days of entry where not given, as the
    /// Swift initializer fills them.
    #[allow(clippy::too_many_arguments)]
    pub fn with(
        entry_days: i64,
        first_entry: Option<DateOnly>,
        counts: i64,
        debts: i64,
        has_loans: Option<bool>,
        today: DateOnly,
        analysis_entry_days: Option<i64>,
        analysis_first_entry: Option<DateOnly>,
    ) -> BeginnerFacts {
        BeginnerFacts {
            entry_days,
            first_entry,
            counts,
            debts,
            has_loans,
            today,
            analysis_entry_days: analysis_entry_days.unwrap_or(entry_days),
            analysis_first_entry: analysis_first_entry.or(first_entry),
        }
    }
}

/// When a quiet section opens: what «Откроется, когда…» says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BeginnerUnlock {
    /// «Откроется, когда наберётся N дней с записями (сейчас M)».
    EntryDays { needed: i64, have: i64 },
    /// «Откроется через N дней — когда наберётся месяц записей».
    MonthOfEntries { days_left: i64 },
    /// «Откроется после первой сверки».
    FirstCount,
}

/// The mode of a beginner: which sections are quiet and until when. Off, nothing is quiet. The
/// switch itself is a habit of the device, never in the database or the archive.
pub struct BeginnerMode;

impl BeginnerMode {
    /// Days with entry «Аналитика» opens at.
    pub const ANALYTICS_ENTRY_DAYS: i64 = 14;
    /// Days since the first entry «Отчёты» opens at.
    pub const REPORTS_DAYS: i64 = 30;
    /// Days with entry «Долги» opens at for an owner without loans.
    pub const DEBTS_ENTRY_DAYS: i64 = 7;

    pub fn starts_enabled(has_operations: bool) -> bool {
        !has_operations
    }

    /// What a section waits for; `None` when it is open.
    pub fn unlock(section: BeginnerSection, facts: &BeginnerFacts) -> Option<BeginnerUnlock> {
        match section {
            BeginnerSection::Analytics => {
                (facts.analysis_entry_days < Self::ANALYTICS_ENTRY_DAYS).then_some(BeginnerUnlock::EntryDays {
                    needed: Self::ANALYTICS_ENTRY_DAYS,
                    have: facts.analysis_entry_days,
                })
            }
            BeginnerSection::Reports => {
                let Some(first) = facts.analysis_first_entry else {
                    return Some(BeginnerUnlock::MonthOfEntries { days_left: Self::REPORTS_DAYS });
                };
                let passed = FirstMonth::day_number(facts.today) - FirstMonth::day_number(first);
                (passed < Self::REPORTS_DAYS)
                    .then_some(BeginnerUnlock::MonthOfEntries { days_left: Self::REPORTS_DAYS - passed })
            }
            BeginnerSection::Capital => (facts.counts <= 0).then_some(BeginnerUnlock::FirstCount),
            BeginnerSection::Debts => {
                // A loan is never quieted: an owner who has one — or did not say — sees the section
                // open.
                if facts.has_loans != Some(false) || facts.debts != 0 {
                    return None;
                }
                (facts.entry_days < Self::DEBTS_ENTRY_DAYS)
                    .then_some(BeginnerUnlock::EntryDays { needed: Self::DEBTS_ENTRY_DAYS, have: facts.entry_days })
            }
        }
    }

    /// Every quiet section and what it waits for; empty when the mode is off.
    pub fn quiet(enabled: bool, facts: &BeginnerFacts) -> BTreeMap<BeginnerSection, BeginnerUnlock> {
        if !enabled {
            return BTreeMap::new();
        }
        BeginnerSection::ALL_CASES
            .into_iter()
            .filter_map(|section| Self::unlock(section, facts).map(|unlock| (section, unlock)))
            .collect()
    }
}
