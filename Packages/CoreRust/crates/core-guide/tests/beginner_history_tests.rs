//! Port of CoreGuideTests/BeginnerHistoryTests.swift.
#![allow(non_snake_case)]

use core_guide::*;
use core_kit::DateOnly;

#[test]
fn importedDaysUnlockAnalysisWithoutChangingTheHabitCount() {
    let facts = BeginnerFacts::with(
        0,
        None,
        0,
        0,
        Some(false),
        DateOnly::new(2026, 11, 17),
        Some(30),
        Some(DateOnly::new(2026, 1, 1)),
    );
    assert_eq!(BeginnerMode::unlock(BeginnerSection::Analytics, &facts), None);
    assert_eq!(BeginnerMode::unlock(BeginnerSection::Reports, &facts), None);
    assert_eq!(
        BeginnerMode::unlock(BeginnerSection::Debts, &facts),
        Some(BeginnerUnlock::EntryDays { needed: 7, have: 0 })
    );
    assert_eq!(BeginnerMode::unlock(BeginnerSection::Capital, &facts), Some(BeginnerUnlock::FirstCount));
}

#[test]
fn onlyAnEmptyBookStartsInBeginnerMode() {
    assert!(BeginnerMode::starts_enabled(false));
    assert!(!BeginnerMode::starts_enabled(true));
}
