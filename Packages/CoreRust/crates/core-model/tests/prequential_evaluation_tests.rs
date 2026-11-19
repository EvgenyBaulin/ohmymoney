//! The model is measured in the order things happened: predict, then learn.
#![allow(non_snake_case)]

use std::collections::{BTreeMap, BTreeSet};

use core_kit::model::CategoryKind;
use core_kit::{DateOnly, Uuid};
use core_model::prequential_evaluation::{self, Metrics};
use core_model::{CategoryExample, CategoryModelOptions, CategoryQuery};

const STANDARD: CategoryModelOptions = CategoryModelOptions::STANDARD;

fn id(text: &str) -> Uuid {
    Uuid::parse(text).unwrap()
}

fn groceries() -> Uuid {
    id("11111111-1111-1111-1111-111111111111")
}

fn transport() -> Uuid {
    id("22222222-2222-2222-2222-222222222222")
}

fn coffee() -> Uuid {
    id("33333333-3333-3333-3333-333333333333")
}

fn day_of(day: i64) -> DateOnly {
    DateOnly::new(2026, 1 + day / 28, 1 + day % 28)
}

/// A history with a pattern in it: each shop always goes to its own category.
fn history(days: i64) -> Vec<CategoryExample> {
    let places = [("пятёрочка на углу", groceries()), ("метро до работы", transport()), ("кофейня у дома", coffee())];
    (0..days)
        .flat_map(|day| {
            places.iter().enumerate().map(move |(index, (text, category))| CategoryExample {
                query: CategoryQuery::new(
                    day_of(day),
                    1 + day % 7,
                    CategoryKind::Expense,
                    text,
                    100 + index as i64 * 50,
                ),
                part_id: Uuid::new_v4(),
                category_id: *category,
            })
        })
        .collect()
}

fn run(examples: &[CategoryExample]) -> Metrics {
    prequential_evaluation::run(examples, STANDARD, None)
}

#[test]
fn aPatternIsLearnedAndBeatsBothBaselines() {
    let metrics = run(&history(40));
    assert!(metrics.asked > 0, "the model never got to answer");
    assert!(metrics.top1_bp > 9_000, "a plain pattern should be learned");
    assert!(metrics.top3_bp >= metrics.top1_bp);
    assert!(metrics.top1_bp > metrics.baseline_most_frequent_bp);
    assert!(metrics.coverage_bp > 0, "the model was never sure enough to fill in");
    assert!(metrics.precision_bp > 8_000, "it filled in the wrong thing too often");
}

/// On a history where the text alone decides, the last-same-text baseline is very strong — and the
/// model must not be worse.
#[test]
fn theModelIsNotWorseThanTheLastCategoryForTheSameWords() {
    let metrics = run(&history(40));
    assert!(metrics.top1_bp >= metrics.baseline_last_same_text_bp - 200);
}

/// Nothing is asked before the model is allowed to speak.
#[test]
fn nothingIsAskedBelowTheThreshold() {
    let metrics = run(&history(5));
    assert_eq!(metrics.examples, 15);
    assert_eq!(metrics.asked, 0, "the model answered below its own threshold");
}

/// Per-class recall and support are what «Качество модели» shows, so they have to add up.
#[test]
fn everyClassAskedAboutIsCounted() {
    let metrics = run(&history(40));
    assert_eq!(
        metrics.recall_by_class.keys().collect::<BTreeSet<_>>(),
        metrics.support_by_class.keys().collect::<BTreeSet<_>>()
    );
    assert_eq!(metrics.support_by_class.values().sum::<i64>(), metrics.asked);
    for recall in metrics.recall_by_class.values() {
        assert!((0..=10_000).contains(recall));
    }
    assert!((0..=10_000).contains(&metrics.macro_f1_bp));
}

/// Two classes taking turns: a tie of the «most frequent» baseline goes to the smallest id, the
/// same way every time.
#[test]
fn aTieOfTheMostFrequentBaselineIsBrokenTheSameWayEveryTime() {
    let turns: Vec<_> = (0..100)
        .map(|index| {
            let groceries_turn = index % 2 == 0;
            CategoryExample {
                query: CategoryQuery::new(
                    day_of(index),
                    1 + index % 7,
                    CategoryKind::Expense,
                    if groceries_turn { "пятёрочка" } else { "метро" },
                    200,
                ),
                part_id: Uuid::new_v4(),
                category_id: if groceries_turn { groceries() } else { transport() },
            }
        })
        .collect();
    for _ in 0..20 {
        let metrics = run(&turns);
        assert_eq!(metrics.asked, 50);
        assert_eq!(metrics.baseline_most_frequent_bp, 5_000);
    }
}

/// An expense is answered only with categories of its kind, and the baselines ask the same.
#[test]
fn anExpenseIsAnsweredOnlyWithCategoriesOfItsKind() {
    let gifts = id("44444444-4444-4444-4444-444444444444");
    let transfers = id("55555555-5555-5555-5555-555555555555");
    let mut number = 0;
    let mut example = |day: i64, kind: CategoryKind, text: &str, category: Uuid| {
        number += 1;
        CategoryExample {
            query: CategoryQuery::new(day_of(day), 1 + day % 7, kind, text, 500),
            part_id: Uuid::parse(&format!("00000000-0000-0000-0000-{number:012}")).unwrap(),
            category_id: category,
        }
    };
    let mut examples = Vec::new();
    for day in 0..40 {
        for _ in 0..4 {
            examples.push(example(day, CategoryKind::Income, "перевод", transfers));
        }
        for _ in 0..2 {
            examples.push(example(day, CategoryKind::Expense, "продукты", groceries()));
        }
        examples.push(example(day, CategoryKind::Expense, "перевод", gifts));
    }

    let metrics = run(&examples);
    assert!(metrics.asked > 0);
    assert_eq!(metrics.recall_by_class.get(&gifts), Some(&10_000), "a gift was answered with an income");
    assert_eq!(metrics.top1_bp, 10_000);
    assert!(metrics.baseline_most_frequent_bp > 8_000, "the baseline answered spending with an income");
    assert_eq!(metrics.baseline_last_same_text_bp, 10_000);
}

/// Macro-F1 adds the classes up in a fixed order, whatever order the maps were built in.
#[test]
fn macroF1AddsTheClassesUpInOneOrder() {
    let ids: Vec<Uuid> = (1..=12).map(|i| id(&format!("{i:08}-0000-0000-0000-000000000000"))).collect();
    let build = |order: &[Uuid], value: &dyn Fn(usize) -> i64| -> BTreeMap<Uuid, i64> {
        order.iter().map(|id| (*id, value(ids.iter().position(|x| x == id).unwrap()))).collect()
    };
    let hits = build(&ids, &|index| index as i64 + 1);
    let support = build(&ids, &|index| 3 * index as i64 + 7);
    let predicted = build(&ids, &|index| 2 * index as i64 + 5);
    let once = prequential_evaluation::macro_f1(&hits, &support, &predicted);
    for turn in 0..20usize {
        let mut shuffled = ids.clone();
        shuffled.rotate_left(turn % ids.len());
        if turn % 2 == 1 {
            shuffled.reverse();
        }
        let again = prequential_evaluation::macro_f1(
            &build(&shuffled, &|index| index as i64 + 1),
            &build(&shuffled, &|index| 3 * index as i64 + 7),
            &build(&shuffled, &|index| 2 * index as i64 + 5),
        );
        assert_eq!(again, once);
    }
}

/// The same history twice gives the same numbers: a measurement that wanders is not one.
#[test]
fn theSameHistoryGivesTheSameNumbers() {
    let examples = history(30);
    let reversed: Vec<_> = examples.iter().rev().cloned().collect();
    assert_eq!(run(&examples), run(&reversed));
}
