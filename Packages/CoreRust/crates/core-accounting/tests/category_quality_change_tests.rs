//! Port of CoreAccountingTests/CategoryQualityChangeTests.swift: a new quality of a category,
//! applied to past operations.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::category_quality_change::CategoryQualityChange;
use core_accounting::category_tree::CategoryTree;
use core_kit::Uuid;
use core_kit::model::{Quality, QualitySource, TransactionKind, TransactionPart};

/// The starting categories with one quality changed, the way Settings saves it before the
/// question is asked.
fn rerated(categories: &StartingCategories, category_id: Uuid, quality: Option<Quality>) -> CategoryTree {
    let all: Vec<_> = (100..=120u64)
        .filter_map(|n| categories.tree.get(id(n)).cloned())
        .map(|mut category| {
            if category.id == category_id {
                category.quality = quality;
            }
            category
        })
        .collect();
    CategoryTree::new(&all)
}

fn rated(
    part_id: Uuid,
    category: Uuid,
    quality: Option<Quality>,
    source: Option<QualitySource>,
    goal: Option<Uuid>,
) -> TransactionPart {
    part_with(
        part_id,
        money(100),
        PartSpec { category: Some(category), goal, quality, quality_source: source, ..Default::default() },
    )
}

fn plain(part_id: Uuid, category: Uuid, quality: Quality, source: Option<QualitySource>) -> TransactionPart {
    rated(part_id, category, Some(quality), source, None)
}

/// Only the parts rated by the category follow; my own rating, my history and a goal
/// contribution in the same operation stay — and the operation keeps everything else.
#[test]
fn onlyThePartsRatedByTheCategoryFollowIt() {
    let c = StartingCategories::new();
    let tree = rerated(&c, c.groceries, Some(Quality::Bad));
    let mut receipt = entry(
        id(1),
        vec![
            plain(id(11), c.groceries, Quality::Neutral, Some(QualitySource::Category)),
            plain(id(12), c.groceries, Quality::Good, Some(QualitySource::Manual)),
            plain(id(13), c.groceries, Quality::Neutral, Some(QualitySource::History)),
            rated(id(14), c.goals_trip, Some(Quality::Good), Some(QualitySource::System), Some(id(70))),
            rated(id(15), c.groceries, None, None, None),
        ],
    );
    receipt.transaction.external_id = Some("bank:7".into());
    let change = CategoryQualityChange::new(c.groceries);

    let changed = change.applied(&receipt, &tree).unwrap();

    assert_eq!(
        changed.parts.iter().map(|p| p.quality).collect::<Vec<_>>(),
        vec![Some(Quality::Bad), Some(Quality::Good), Some(Quality::Neutral), Some(Quality::Good), Some(Quality::Bad)]
    );
    assert_eq!(
        changed.parts.iter().map(|p| p.quality_source).collect::<Vec<_>>(),
        vec![
            Some(QualitySource::Category),
            Some(QualitySource::Manual),
            Some(QualitySource::History),
            Some(QualitySource::System),
            Some(QualitySource::Category)
        ]
    );
    assert_eq!(changed.transaction, receipt.transaction);
    assert_eq!(
        changed.parts.iter().map(|p| p.amount_e4).collect::<Vec<_>>(),
        receipt.parts.iter().map(|p| p.amount_e4).collect::<Vec<_>>()
    );
    assert_eq!(
        changed.parts.iter().map(|p| p.category_id).collect::<Vec<_>>(),
        receipt.parts.iter().map(|p| p.category_id).collect::<Vec<_>>()
    );
}

/// The question counts operations, not parts, and leaves out what would not change: another
/// category, the quality already there, a deleted operation, income and money given back, an
/// operation whose only part I rated myself.
#[test]
fn theQuestionCountsOnlyOperationsThatWouldChange() {
    let c = StartingCategories::new();
    let tree = rerated(&c, c.groceries, Some(Quality::Bad));
    let with = |n, kind, deleted, parts| entry_with(id(n), EntrySpec { kind, deleted, ..Default::default() }, parts);
    let neutral = |part, category| plain(part, category, Quality::Neutral, Some(QualitySource::Category));
    let entries = vec![
        with(1, TransactionKind::Expense, false, vec![neutral(id(11), c.groceries), neutral(id(12), c.groceries)]),
        with(
            2,
            TransactionKind::Expense,
            false,
            vec![plain(id(21), c.education, Quality::Good, Some(QualitySource::Category))],
        ),
        with(
            3,
            TransactionKind::Expense,
            false,
            vec![plain(id(31), c.groceries, Quality::Bad, Some(QualitySource::Category))],
        ),
        with(4, TransactionKind::Expense, true, vec![neutral(id(41), c.groceries)]),
        with(5, TransactionKind::Refund, false, vec![plain(id(51), c.groceries, Quality::Neutral, None)]),
        with(6, TransactionKind::Reimbursement, false, vec![neutral(id(61), c.groceries)]),
        with(
            7,
            TransactionKind::Expense,
            false,
            vec![plain(id(71), c.groceries, Quality::Neutral, Some(QualitySource::Manual))],
        ),
    ];

    let affected = CategoryQualityChange::new(c.groceries).affected(&entries, &tree);

    assert_eq!(affected, vec![id(1), id(5)]);
}

/// A parent's new quality reaches its subcategories that have none of their own, and only them.
#[test]
fn aParentCarriesTheSubcategoriesThatInheritFromIt() {
    let c = StartingCategories::new();
    let tree = rerated(&c, c.car, Some(Quality::Bad));
    let entries = vec![
        entry(id(1), vec![plain(id(11), c.fuel, Quality::Neutral, Some(QualitySource::Category))]),
        entry(id(2), vec![plain(id(21), c.fines, Quality::Bad, Some(QualitySource::Category))]),
        entry(id(3), vec![plain(id(31), c.car, Quality::Neutral, Some(QualitySource::Category))]),
    ];
    let change = CategoryQualityChange::new(c.car);

    assert_eq!(change.affected(&entries, &tree), vec![id(1), id(3)]);
    assert_eq!(
        change.applied(&entries[0], &tree).and_then(|e| e.parts.first().map(|p| p.quality)),
        Some(Some(Quality::Bad))
    );
}

/// «—» is a choice too: a subcategory without a quality follows its parent again, a category
/// without one rates its parts neutral — as a new operation would be rated.
#[test]
fn takingTheQualityAwayFallsBackToTheParentOrNeutral() {
    let c = StartingCategories::new();
    let fines = CategoryQualityChange::new(c.fines);
    let fines_cleared = rerated(&c, c.fines, None);
    // The subcategory has no quality of its own, so it follows its parent: «Car» is neutral.
    assert_eq!(fines.quality(&fines_cleared), Quality::Neutral);
    let ticket = entry(id(1), vec![plain(id(11), c.fines, Quality::Bad, Some(QualitySource::Category))]);
    assert_eq!(
        fines.applied(&ticket, &fines_cleared).and_then(|e| e.parts.first().map(|p| p.quality)),
        Some(Some(Quality::Neutral))
    );

    let pharmacy = CategoryQualityChange::new(c.pharmacy);
    assert_eq!(pharmacy.quality(&c.tree), Quality::Good);

    let education = CategoryQualityChange::new(c.education);
    assert_eq!(education.quality(&rerated(&c, c.education, None)), Quality::Neutral);
}
