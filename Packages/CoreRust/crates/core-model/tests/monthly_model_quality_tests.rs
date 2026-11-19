//! Monthly accuracy measured before learning.
#![allow(non_snake_case)]

use core_kit::model::CategoryKind;
use core_kit::{DateOnly, MonthKey, Uuid};
use core_model::prequential_evaluation;
use core_model::{CategoryExample, CategoryModelOptions, CategoryQuery};

fn category() -> Uuid {
    Uuid::parse("11111111-1111-1111-1111-111111111111").unwrap()
}

fn example(month: i64, index: i64) -> CategoryExample {
    CategoryExample {
        query: CategoryQuery::new(DateOnly::new(2026, month, index + 1), 1, CategoryKind::Expense, "groceries", 100),
        part_id: Uuid::new_v4(),
        category_id: category(),
    }
}

fn small(minimum_examples: i64, minimum_per_class: i64) -> CategoryModelOptions {
    CategoryModelOptions { minimum_examples, minimum_per_class, ..CategoryModelOptions::STANDARD }
}

#[test]
fn coldMonthsAreAbsentAndHistoryCarriesAcrossMonths() {
    let mut examples: Vec<_> = (0..5).map(|i| example(1, i)).collect();
    examples.extend((0..2).map(|i| example(3, i)));
    examples.push(example(4, 0));
    let options = small(5, 5);
    let reversed: Vec<_> = examples.iter().rev().cloned().collect();
    let report = prequential_evaluation::report(&reversed, options, None);
    assert_eq!(
        report.months.iter().map(|m| m.month).collect::<Vec<_>>(),
        [MonthKey::new(2026, 3), MonthKey::new(2026, 4)]
    );
    assert_eq!(report.months.iter().map(|m| m.asked).collect::<Vec<_>>(), [2, 1]);
    assert!(report.months.iter().all(|m| m.accuracy_bp == 10_000 && m.history_bp == 10_000));
    assert_eq!(report.months.iter().map(|m| m.asked).sum::<i64>(), report.metrics.asked);
    assert_eq!(report.metrics, prequential_evaluation::run(&examples, options, None));
}

#[test]
fn theFirstAnswerCannotLearnItsOwnLabel() {
    let report = prequential_evaluation::report(&[example(1, 0)], small(1, 1), None);
    assert!(report.months.is_empty());
    assert_eq!(report.metrics.asked, 0);
    assert!(prequential_evaluation::report(&[], CategoryModelOptions::STANDARD, None).months.is_empty());
}

#[test]
fn anUnseenCategoryIsWrongInItsOwnMonthRatherThanLearnedInAdvance() {
    let mut changed = example(2, 0);
    changed.category_id = Uuid::new_v4();
    let report = prequential_evaluation::report(&[example(1, 0), example(1, 1), changed], small(1, 1), None);
    assert_eq!(report.months.iter().map(|m| m.accuracy_bp).collect::<Vec<_>>(), [10_000, 0]);
    assert_eq!(report.months.iter().map(|m| m.history_bp).collect::<Vec<_>>(), [10_000, 0]);
    assert_eq!(report.metrics.top1_bp, 5_000);
}
