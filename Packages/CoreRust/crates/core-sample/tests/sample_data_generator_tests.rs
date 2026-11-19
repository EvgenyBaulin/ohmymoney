//! Port of CoreSampleTests/SampleDataGeneratorTests.swift: sample data is a plausible, fully
//! deterministic synthetic history.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_kit::model::{CategorySource, Quality, QualitySource, TransactionKind};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly};
use core_sample::{SampleDataGenerator, SampleDataSet};

const MONTHS: i64 = 6;

fn calendar() -> CalendarContext {
    CalendarContext::utc()
}

fn ending_on() -> DateOnly {
    DateOnly::new(2026, 9, 15)
}

fn make_set(seed: u64, language: &str, months: i64, density: i64) -> SampleDataSet {
    SampleDataGenerator::new(seed).generate(months, ending_on(), None, &calendar(), language, density)
}

fn set_of(seed: u64) -> SampleDataSet {
    make_set(seed, "en", MONTHS, 1)
}

#[test]
fn sameSeedProducesAByteIdenticalDataset() {
    let first = set_of(2026);
    let second = set_of(2026);
    assert_eq!(first.categories, second.categories);
    assert_eq!(first.people, second.people);
    assert_eq!(first.places, second.places);
    assert_eq!(first.payment_methods, second.payment_methods);
    assert_eq!(first.events, second.events);
    assert_eq!(first.templates, second.templates);
    assert_eq!(first.goals, second.goals);
    assert_eq!(first.debts, second.debts);
    assert_eq!(first.debt_entries, second.debt_entries);
    assert_eq!(first.entries, second.entries);
    assert_eq!(first.links, second.links);
    assert_eq!(first.cashback_category_id, second.cashback_category_id);
    assert_eq!(first.expectations, second.expectations);
}

#[test]
fn differentSeedsProduceDifferentDatasets() {
    assert_ne!(set_of(1).entries, set_of(2).entries);
}

#[test]
fn everyTransactionsPartsBalanceToTheTotal() {
    let dataset = set_of(4242);
    assert!(!dataset.entries.is_empty());
    for entry in &dataset.entries {
        assert!(entry.is_balanced(), "unbalanced transaction {:?}", entry.transaction.id);
        assert_eq!(AmountE4::sum(entry.parts.iter().map(|p| p.amount_rub_e4)), entry.transaction.amount_rub_e4);
    }
}

#[test]
fn everyDateFallsInsideTheRequestedMonthRange() {
    let dataset = set_of(99);
    let mut earliest = ending_on().month_key();
    for _ in 1..MONTHS {
        earliest = earliest.previous();
    }
    assert_eq!(dataset.first_day, earliest.first_day());
    assert_eq!(dataset.last_day, ending_on());
    assert!(!dataset.entries.is_empty());
    for entry in &dataset.entries {
        let day = calendar().day_of(entry.transaction.occurred_at);
        assert!(day >= dataset.first_day && day <= ending_on());
    }
}

#[test]
fn operationsComeOldestFirst() {
    let dataset = make_set(11, "en", 12, 1);
    let moments: Vec<_> = dataset.entries.iter().map(|e| e.transaction.occurred_at).collect();
    let mut sorted = moments.clone();
    sorted.sort();
    assert_eq!(moments, sorted);
}

fn has_the_shapes(dataset: &SampleDataSet) {
    let has_kind = |kind: TransactionKind| dataset.entries.iter().any(|e| e.transaction.kind == kind);
    assert!(has_kind(TransactionKind::Income));
    assert!(has_kind(TransactionKind::Expense));
    assert!(has_kind(TransactionKind::Refund));
    assert!(has_kind(TransactionKind::Reimbursement));
    assert!(dataset.entries.iter().any(|e| e.transaction.currency != CurrencyCode::rub()));
    assert!(dataset.entries.iter().any(|e| e.parts.iter().any(|p| p.reimbursable)));
    assert!(dataset.entries.iter().any(|e| e.parts.iter().any(|p| p.goal_id.is_some())));
}

#[test]
fn requiredTransactionShapesArePresent() {
    let dataset = set_of(777);
    has_the_shapes(&dataset);
    assert!(!dataset.links.is_empty());
    assert!(!dataset.debts.is_empty());
}

#[test]
fn requiredTransactionShapesArePresentAcrossManySeeds() {
    // The daily generator is probabilistic; the cases every history carries on fixed days make
    // these hold for every seed.
    for seed in [0u64, 1, 2, 3, 1_000, 999_999] {
        let dataset = set_of(seed);
        has_the_shapes(&dataset);
        assert!(dataset.entries.iter().any(|e| e.transaction.is_deleted()));
        assert!(
            dataset
                .entries
                .iter()
                .any(|e| e.transaction.kind == TransactionKind::Refund && e.parts.iter().any(|p| p.reimbursable))
        );
        let external = |test: &dyn Fn(&str) -> bool| {
            dataset.entries.iter().any(|e| e.transaction.external_id.as_deref().is_some_and(test))
        };
        assert!(external(&|k| k.ends_with(":surplus")), "{seed}");
        assert!(external(&|k| k.contains(":shortfall:")), "{seed}");
    }
}

#[test]
fn goalContributionsAreAlwaysGoodAndSystemSourced() {
    let dataset = set_of(314);
    let contributions: Vec<_> =
        dataset.entries.iter().flat_map(|e| e.parts.iter()).filter(|p| p.goal_id.is_some()).collect();
    assert!(!contributions.is_empty());
    for part in contributions {
        assert_eq!(part.quality, Some(Quality::Good));
        assert_eq!(part.quality_source, Some(QualitySource::System));
    }
}

/// A debt payment is filed in Loans by the application, not by the owner, and the sample keeps it
/// the way the app writes it.
#[test]
fn debtPaymentsAreFiledByTheApplication() {
    let dataset = make_set(2026, "en", 12, 1);
    let payments: Vec<_> = dataset
        .entries
        .iter()
        .filter(|e| e.transaction.kind == TransactionKind::Expense && e.transaction.debt_id.is_some())
        .collect();
    assert_eq!(
        payments.iter().filter_map(|e| e.transaction.debt_id).collect::<BTreeSet<_>>().len(),
        2,
        "the loan and the phone"
    );
    for part in payments.iter().flat_map(|e| e.parts.iter()) {
        assert!(part.category_id.is_some());
        assert_eq!(part.category_source, CategorySource::System, "a debt payment filed as if by hand");
    }
}

/// A set made today at `now` holds nothing after that moment: the last day is lived as far as it
/// has gone, with the very same draws, so the rest of the history does not move.
#[test]
fn aSetMadeTodayEndsBeforeNow() {
    for hour in [3, 12, 20] {
        let now = calendar().start_of_day(ending_on()).adding_seconds(hour * 3_600);
        let whole = set_of(2026);
        let made = SampleDataGenerator::new(2026).generate(MONTHS, ending_on(), Some(now), &calendar(), "en", 1);
        assert_eq!(
            made.entries.iter().map(|e| e.transaction.id).collect::<Vec<_>>(),
            whole.entries.iter().map(|e| e.transaction.id).collect::<Vec<_>>()
        );
        let moments: Vec<_> = made.entries.iter().map(|e| e.transaction.occurred_at).collect();
        let mut sorted = moments.clone();
        sorted.sort();
        assert_eq!(moments, sorted);
        let mut last_day_count = 0;
        for (entry, original) in made.entries.iter().zip(whole.entries.iter()) {
            let t = &entry.transaction;
            assert!(t.occurred_at <= now, "an operation after the set was made");
            assert!(t.updated_at <= now);
            assert!(t.deleted_at.unwrap_or(now) <= now);
            let day = calendar().day_of(original.transaction.occurred_at);
            assert_eq!(calendar().day_of(t.occurred_at), day);
            if day == ending_on() {
                last_day_count += 1;
            } else {
                assert_eq!(entry, original, "a day before the last one moved");
            }
        }
        assert!(last_day_count > 0, "{hour}");
    }
}

/// A `now` past the last day changes nothing: that day is over and was lived whole.
#[test]
fn aSetEndingBeforeNowIsTheWholeHistory() {
    let now = calendar().start_of_day(ending_on()).adding_seconds(30 * 3_600);
    let made = SampleDataGenerator::new(2026).generate(MONTHS, ending_on(), Some(now), &calendar(), "en", 1);
    assert_eq!(made.entries, set_of(2026).entries);
}

#[test]
fn generatesAPlausibleAmountOfHistory() {
    let dataset = set_of(2020);
    assert!(dataset.entries.len() > 50);
    assert!(dataset.entries.len() < 2_000);
}

/// Density multiplies the everyday life; the monthly operations stay monthly.
#[test]
fn densityMultipliesTheEverydayLife() {
    let single = set_of(5).entries.len();
    let triple = make_set(5, "en", MONTHS, 3).entries.len();
    assert!(triple > single * 2);
    assert!(triple < single * 3);
}

/// The large set of the performance suite: about 20 000 operations over two years, and 0.5 % of
/// them deleted there too.
#[test]
fn theLargeSetIsAbout20000OperationsOverTwoYears() {
    let dataset = SampleDataGenerator::new(20_260_918).generate(
        SampleDataGenerator::LARGE_SET_MONTHS,
        ending_on(),
        None,
        &calendar(),
        "en",
        SampleDataGenerator::LARGE_SET_DENSITY,
    );
    assert!(dataset.entries.len() > 19_000);
    assert!(dataset.entries.len() < 22_000);
    let deleted = dataset.entries.iter().filter(|e| e.transaction.is_deleted()).count();
    assert!(deleted * 10_000 >= dataset.entries.len() * 45);
    assert!(deleted * 10_000 <= dataset.entries.len() * 55);
}

/// One operation in two hundred is deleted, whatever the length and the density: the share is
/// taken over all operations, not over the everyday ones that may vanish.
#[test]
fn oneOperationInTwoHundredIsDeleted() {
    for (months, density) in [(6, 1), (12, 1), (24, 1), (12, 4)] {
        let dataset = make_set(20_260_918, "en", months, density);
        let deleted = dataset.entries.iter().filter(|e| e.transaction.is_deleted()).count();
        // Never ahead of the share, and behind it by less than one deletion and a few operations.
        assert!(deleted * 200 <= dataset.entries.len());
        assert!(deleted * 200 + 250 > dataset.entries.len());
    }
}

/// A history of a few days still comes out whole, without the cases that need more room.
#[test]
fn aHistoryOfAFewDaysIsStillWhole() {
    let dataset = SampleDataGenerator::new(3).generate(1, DateOnly::new(2026, 9, 3), None, &calendar(), "en", 1);
    assert!(!dataset.entries.is_empty());
    assert!(dataset.events.is_empty());
    for entry in &dataset.entries {
        assert!(calendar().day_of(entry.transaction.occurred_at) <= dataset.last_day);
    }
}

/// The known answers hold together on their own: a part for others is paid once and ends up
/// returned, short, written off or waiting; spending splits by category and by quality into the
/// same total.
#[test]
fn theKnownAnswersAddUp() {
    let dataset = make_set(20_260_918, "en", 12, 1);
    let expectations = &dataset.expectations;
    assert!(!expectations.month_keys().is_empty());
    for month in expectations.month_keys() {
        let known = expectations.month(month);
        let others = &known.for_others;
        assert_eq!(others.paid, others.returned + others.shortfall + others.written_off + others.waiting);
        assert_eq!(AmountE4::sum(known.by_root_category.values().copied()), known.my_expenses);
        assert_eq!(AmountE4::sum(known.by_quality.values().copied()), known.my_expenses);
        assert!(AmountE4::sum(known.cashback_by_method.values().copied()) <= known.income);
    }
}

#[test]
fn generatesInRussianAsWell() {
    let dataset = make_set(5, "ru", MONTHS, 1);
    assert!(dataset.categories.iter().any(|c| c.name == "Продукты"));
    assert!(dataset.entries.iter().any(|e| e.transaction.kind == TransactionKind::Expense));
    assert!(dataset.entries.iter().any(|e| e.transaction.note.as_deref() == Some("Зарплата")));
}
