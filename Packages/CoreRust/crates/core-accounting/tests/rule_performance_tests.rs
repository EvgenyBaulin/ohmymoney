//! Port of CoreAccountingTests/Rules/RulePerformanceTests.swift: size and speed of the rules over
//! a long history. The budgets are the Swift ones; the tight one runs with `OHMYMONEY_BENCH=1`,
//! in a release build.
#![allow(non_snake_case)]

mod common;

use std::time::{Duration, Instant};

use common::rule_book::*;
use core_accounting::quality_resolver::ManualQualityHistory;
use core_accounting::rules::rule_backfill::{RuleBackfill, RuleBackfillPlan};
use core_kit::model::{Rule, TransactionEntry};
use core_kit::{Instant as Moment, Uuid};

/// 20 000 operations over two years, the size `make sample-large` writes.
fn history(book: &RuleBook) -> Vec<TransactionEntry> {
    let shops = ["Пятёрочка", "Магнит", "Лента", "Яндекс Go", "Кофейня", "Аптека"];
    (0..20_000i64)
        .map(|index| {
            let note = format!("{} {}", shops[(index % 6) as usize], index);
            let mut entry = book.expense(Spec {
                note: Some(&note),
                rub: 50 + index % 4_000,
                category: Some(if index % 3 == 0 { &book.cafe } else { &book.groceries }),
                day: -(index % 730),
                ..Default::default()
            });
            entry.transaction.created_at = entry.transaction.occurred_at;
            entry
        })
        .collect()
}

fn rules(book: &RuleBook, count: i64) -> Vec<Rule> {
    let shops = ["пятёрочка", "магнит", "лента", "яндекс", "кофейня", "аптека"];
    (0..count)
        .map(|index| {
            book.rule_at(
                vec![text(shops[(index % 6) as usize]), above(index)],
                vec![
                    set_category(if index % 2 == 0 { book.groceries.id } else { book.transport.id }),
                    add_tag(Uuid::new_v4()),
                ],
                index,
                "",
                true,
            )
        })
        .collect()
}

fn run(book: &RuleBook, rules: &[Rule], entries: &[TransactionEntry]) -> (RuleBackfillPlan, Duration) {
    let started = Instant::now();
    let plan = RuleBackfill::plan(
        rules,
        entries,
        &book.tree(),
        &book.places(),
        &[],
        &ManualQualityHistory::default(),
        &book.calendar,
        Moment::now(),
    );
    (plan, started.elapsed())
}

/// The always-on check is generous (a debug build on a loaded runner): it catches work that
/// grows with the square of the history, not a slow machine.
#[test]
fn twentyThousandOperationsAgainstFiftyRulesFinish() {
    let book = RuleBook::new();
    let entries = history(&book);
    let rules = rules(&book, 50);
    let (plan, elapsed) = run(&book, &rules, &entries);
    assert_eq!(plan.scanned, 20_000);
    assert!(plan.matched > 10_000);
    assert!(elapsed < Duration::from_secs(60), "took {elapsed:?}");
}

#[test]
fn doublingTheHistoryAboutDoublesTheTime() {
    let book = RuleBook::new();
    let entries = history(&book);
    let rules = rules(&book, 20);
    run(&book, &rules, &entries[..500]); // warm-up
    let (_, small) = run(&book, &rules, &entries[..2_000]);
    let (_, large) = run(&book, &rules, &entries[..8_000]);
    assert!(large < small * 12, "4x the history cost {large:?} against {small:?}");
}

/// The release budget (about 2.5 s measured for 20 000 operations x 50 rules, every rule matching
/// a share of them and tagging): only in release runs with `OHMYMONEY_BENCH=1`.
#[test]
fn theTightBudgetInRelease() {
    if std::env::var("OHMYMONEY_BENCH").as_deref() != Ok("1") {
        return;
    }
    let book = RuleBook::new();
    let entries = history(&book);
    let rules = rules(&book, 50);
    let (_, elapsed) = run(&book, &rules, &entries);
    assert!(elapsed < Duration::from_secs(5), "took {elapsed:?}");
}
