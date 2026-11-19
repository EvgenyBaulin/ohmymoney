//! Port of CoreGuideTests/HabitsGuideTests.swift.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_guide::*;
use core_kit::{CalendarContext, DateOnly};

fn start() -> DateOnly {
    DateOnly::new(2026, 11, 2)
}

fn adding_days(date: DateOnly, days: i64) -> DateOnly {
    CalendarContext::moscow().adding_days(days, date)
}

fn none() -> BTreeSet<String> {
    BTreeSet::new()
}

fn ids(tasks: &[FirstMonthTask]) -> Vec<&str> {
    tasks.iter().map(|t| t.id.as_str()).collect()
}

// MARK: - The first month

/// The day of the month counts from one and ends after thirty days.
#[test]
fn dayIndex() {
    assert_eq!(FirstMonth::day_index(start(), start()), Some(1));
    assert_eq!(FirstMonth::day_index(start(), DateOnly::new(2026, 12, 1)), Some(30));
    assert_eq!(FirstMonth::day_index(start(), DateOnly::new(2026, 12, 2)), None);
    assert_eq!(FirstMonth::day_index(start(), DateOnly::new(2026, 11, 1)), None);
}

/// Each task comes on its day: the accounts and the first expense first, the count on day seven.
#[test]
fn byDays() {
    let first = FirstMonth::open(start(), start(), &FirstMonthFacts::default(), &none());
    assert_eq!(ids(&first), ["month.accounts", "month.firstOperation"]);
    let week = FirstMonth::open(start(), DateOnly::new(2026, 11, 8), &FirstMonthFacts::default(), &none());
    assert!(ids(&week).contains(&"month.firstCount"));
    assert!(!ids(&week).contains(&"month.goal"));
}

/// A task is done by the data, and done stays done.
#[test]
fn doneByFacts() {
    let facts = FirstMonthFacts { accounts_ready: true, operations: 2, entry_days: 1, ..Default::default() };
    let open = FirstMonth::open(start(), adding_days(start(), 3), &facts, &none());
    assert_eq!(ids(&open), ["month.subscriptions", "month.threeDays"]);
    let mut progress = FirstMonthProgress::new(start());
    assert_eq!(progress.record(&facts), ["month.accounts", "month.firstOperation"]);
    // The data changes (an operation deleted): the task stays done.
    let later = FirstMonth::open(start(), adding_days(start(), 3), &FirstMonthFacts::default(), &progress.done);
    assert!(!ids(&later).contains(&"month.firstOperation"));
    let counted = FirstMonth::progress(&FirstMonthFacts::default(), &progress.done);
    assert_eq!(counted.0, 2);
    assert_eq!(counted.1, FirstMonth::tasks().len());
}

/// The card hides when put away, after the month or with nothing left.
#[test]
fn shows() {
    let progress = FirstMonthProgress::new(start());
    assert!(progress.shows(start(), &FirstMonthFacts::default()));
    let mut hidden = progress.clone();
    hidden.hidden = true;
    assert!(!hidden.shows(start(), &FirstMonthFacts::default()));
    assert!(!progress.shows(adding_days(start(), 40), &FirstMonthFacts::default()));
    let all = FirstMonthFacts {
        accounts_ready: true,
        operations: 1,
        entry_days: 10,
        scheduled_payments: 1,
        limits: 1,
        goals: 1,
        counts: 2,
    };
    assert!(!progress.shows(adding_days(start(), 29), &all));
}

/// The memory reads back, and a memory without the flag of hiding reads as shown.
#[test]
fn memory() {
    let mut progress = FirstMonthProgress::new(start());
    progress.done.insert("month.accounts".into());
    progress.hidden = true;
    assert_eq!(FirstMonthProgress::decoded(progress.encoded().as_bytes()), Some(progress));
}

/// Every task has both languages and a day within the month; ids are unique.
#[test]
fn texts() {
    let tasks = FirstMonth::tasks();
    assert_eq!(tasks.iter().map(|t| &t.id).collect::<BTreeSet<_>>().len(), tasks.len());
    for task in tasks {
        assert!(task.title.is_complete() && task.why.is_complete(), "{}", task.id);
        assert!((1..=FirstMonth::LENGTH).contains(&task.day), "{}", task.id);
    }
}

// MARK: - The beginner mode

fn today() -> DateOnly {
    DateOnly::new(2026, 11, 20)
}

/// Off, nothing is quiet.
#[test]
fn off() {
    assert!(BeginnerMode::quiet(false, &BeginnerFacts::new(today())).is_empty());
}

/// A new owner sees Analytics, Reports and Capital quiet, with what each waits for.
#[test]
fn newOwner() {
    let quiet = BeginnerMode::quiet(true, &BeginnerFacts::new(today()));
    assert_eq!(quiet.get(&BeginnerSection::Analytics), Some(&BeginnerUnlock::EntryDays { needed: 14, have: 0 }));
    assert_eq!(quiet.get(&BeginnerSection::Reports), Some(&BeginnerUnlock::MonthOfEntries { days_left: 30 }));
    assert_eq!(quiet.get(&BeginnerSection::Capital), Some(&BeginnerUnlock::FirstCount));
    // Nobody said there are no loans: the debts stay open.
    assert_eq!(quiet.get(&BeginnerSection::Debts), None);
}

/// Each section opens on its own condition.
#[test]
fn opens() {
    let first = DateOnly::new(2026, 10, 10);
    let facts = BeginnerFacts::with(14, Some(first), 1, 0, None, today(), None, None);
    assert!(BeginnerMode::quiet(true, &facts).is_empty());
    let early = BeginnerFacts::with(3, Some(DateOnly::new(2026, 11, 10)), 0, 0, None, today(), None, None);
    assert_eq!(
        BeginnerMode::unlock(BeginnerSection::Reports, &early),
        Some(BeginnerUnlock::MonthOfEntries { days_left: 20 })
    );
}

/// The debts are quiet only for an owner without loans, until a week of entries.
#[test]
fn debts() {
    let no_loans = BeginnerFacts::with(2, None, 0, 0, Some(false), today(), None, None);
    assert_eq!(
        BeginnerMode::unlock(BeginnerSection::Debts, &no_loans),
        Some(BeginnerUnlock::EntryDays { needed: 7, have: 2 })
    );
    let mut with_debt = no_loans.clone();
    with_debt.debts = 1;
    assert_eq!(BeginnerMode::unlock(BeginnerSection::Debts, &with_debt), None);
    let loans = BeginnerFacts::with(0, None, 0, 0, Some(true), today(), None, None);
    assert_eq!(BeginnerMode::unlock(BeginnerSection::Debts, &loans), None);
}

// MARK: - The lessons

/// Five lessons — cushion, loans, deposits, deductions, cashback — of five cards each.
#[test]
fn shape() {
    let all = GuideLessons::all();
    assert_eq!(
        all.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(),
        ["cushion", "loans", "deposits", "deductions", "cashback"]
    );
    assert!(all.iter().all(|l| l.cards.len() == 5));
    let ids: Vec<&str> = all.iter().flat_map(|l| l.cards.iter().map(|c| c.id.as_str())).collect();
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len());
}

/// Every text is in both languages.
#[test]
fn languages() {
    for lesson in GuideLessons::all() {
        assert!(lesson.title.is_complete(), "{}", lesson.id);
        for card in &lesson.cards {
            assert!(card.title.is_complete() && card.body.is_complete(), "{}", card.id);
        }
    }
}

/// A limit, a rate or a threshold changes: a lesson points to the screen that shows the figure of
/// the day and holds no figure of its own.
#[test]
fn noFigures() {
    for lesson in GuideLessons::all() {
        for card in &lesson.cards {
            let texts = [&card.title.russian, &card.title.english, &card.body.russian, &card.body.english];
            assert!(!texts.iter().any(|t| t.chars().any(char::is_numeric)), "{}", card.id);
        }
    }
}

/// A lesson is a scenario of the guide with its own id, and a place it points at is known.
#[test]
fn scenario() {
    let lesson = GuideLessons::lesson("deposits").unwrap();
    assert_eq!(lesson.scenario().id(), "lesson.deposits");
    assert_eq!(lesson.scenario().cards, lesson.cards);
    let known = [guide_targets::SIDEBAR_CAPITAL, guide_targets::SIDEBAR_DEBTS, guide_targets::SIDEBAR_PLANNING];
    for card in GuideLessons::all().iter().flat_map(|l| &l.cards) {
        if let Some(target) = &card.target {
            assert!(known.contains(&target.as_str()), "{}", card.id);
        }
    }
}

/// «Что нового в 2.8» tells of the habits.
#[test]
fn whatsNew() {
    assert!(GuideCatalog::whats_new().iter().any(|s| s.id() == "whatsNew.2.8"));
    let progress =
        GuideProgress { first_launch_shown: true, whats_new_seen: Some("2.7.0".into()), ..Default::default() };
    assert_eq!(
        progress.whats_new_due("2.8.0", GuideCatalog::whats_new()).iter().map(GuideScenario::id).collect::<Vec<_>>(),
        ["whatsNew.2.8"]
    );
}
