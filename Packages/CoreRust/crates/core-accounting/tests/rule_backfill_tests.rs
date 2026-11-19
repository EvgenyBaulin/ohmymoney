//! Port of CoreAccountingTests/Rules/RuleBackfillTests.swift: rules over history, preview, write
//! and undo.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::rule_book::*;
use core_accounting::bulk_edit_rule::BulkSkipReason;
use core_accounting::category_tree::CategoryTree;
use core_accounting::quality_resolver::ManualQualityHistory;
use core_accounting::rules::rule_backfill::{RuleBackfill, RuleBackfillPlan, RuleLesson};
use core_kit::model::{
    Category, CategoryKind, CategorySource, ForWhom, PartTag, Quality, QualitySource, Rule, RuleAction,
    TransactionEntry,
};
use core_kit::{Instant, Uuid};

fn now() -> Instant {
    Instant::from_seconds(1_770_000_000)
}

fn plan(book: &RuleBook, rules: &[Rule], entries: &[TransactionEntry], links: &[PartTag]) -> RuleBackfillPlan {
    RuleBackfill::plan(
        rules,
        entries,
        &book.tree(),
        &book.places(),
        links,
        &ManualQualityHistory::default(),
        &book.calendar,
        now(),
    )
}

fn groceries_rule(book: &RuleBook) -> Rule {
    book.rule_at(vec![text("пятёрочка")], vec![set_category(book.groceries.id)], 0, "Пятёрочка", true)
}

fn selection(ids: &[Uuid]) -> HashSet<Uuid> {
    ids.iter().copied().collect()
}

#[test]
fn theCommitWritesExactlyWhatThePreviewShowed() {
    let book = RuleBook::new();
    let entries: Vec<TransactionEntry> = (0..5)
        .map(|i| {
            book.expense(Spec {
                rub: 100 + i,
                place: Some(&book.five_shop),
                category: Some(&book.cafe),
                day: i,
                ..Default::default()
            })
        })
        .collect();
    let plan = plan(&book, &[groceries_rule(&book)], &entries, &[]);
    assert_eq!(plan.items.len(), 5);
    for item in &plan.items {
        assert_eq!(item.after.parts[0].category_id, Some(book.groceries.id));
        assert_eq!(item.before.parts[0].category_id, Some(book.cafe.id));
    }
    let commit = plan.commit(None);
    assert_eq!(commit.writes, plan.items.iter().map(|i| i.after.clone()).collect::<Vec<_>>());
    assert!(commit.writes.iter().all(|w| w.transaction.updated_at == now()));
}

#[test]
fn theRuleNeverMovesMoneyAccountOrDate() {
    let book = RuleBook::new();
    let entry = book.expense(Spec {
        note: Some("ужин"),
        rub: 1_234,
        place: Some(&book.five_shop),
        category: Some(&book.cafe),
        account: Some(book.other_account),
        ..Default::default()
    });
    let rule = book.rule(
        vec![text("пятёрочка")],
        vec![
            set_category(book.groceries.id),
            RuleAction::SetQuality { quality: Quality::Bad },
            RuleAction::SetForWhom { for_whom: ForWhom::Family },
            RuleAction::SetPlace { id: book.taxi.id },
            add_tag(Uuid::new_v4()),
        ],
    );
    let result = plan(&book, &[rule], &[entry], &[]);
    let item = &result.items[0];
    let (before, after) = (&item.before, &item.after);
    assert_eq!(after.transaction.amount_e4, before.transaction.amount_e4);
    assert_eq!(after.transaction.amount_rub_e4, before.transaction.amount_rub_e4);
    assert_eq!(after.transaction.occurred_at, before.transaction.occurred_at);
    assert_eq!(after.transaction.payment_method_id, before.transaction.payment_method_id);
    assert_eq!(after.transaction.currency, before.transaction.currency);
    assert_eq!(after.transaction.kind, before.transaction.kind);
    assert_eq!(
        after.parts.iter().map(|p| p.amount_e4).collect::<Vec<_>>(),
        before.parts.iter().map(|p| p.amount_e4).collect::<Vec<_>>()
    );
    assert_eq!(
        after.parts.iter().map(|p| p.amount_rub_e4).collect::<Vec<_>>(),
        before.parts.iter().map(|p| p.amount_rub_e4).collect::<Vec<_>>()
    );
    assert!(after.is_balanced());
    assert_eq!(after.parts[0].for_whom, ForWhom::Family);
    assert_eq!(after.transaction.place_id, Some(book.taxi.id));
}

#[test]
fn oneStepUndoPutsEveryOperationBackWithItsOldUpdatedAt() {
    let book = RuleBook::new();
    let old = Instant::from_seconds(1_700_000_000);
    let entries: Vec<TransactionEntry> = (0..4)
        .map(|i| {
            book.expense(Spec {
                place: Some(&book.five_shop),
                category: Some(&book.cafe),
                day: i,
                created: Some(old),
                updated: Some(old),
                ..Default::default()
            })
        })
        .collect();
    let ids: Vec<Uuid> = entries.iter().map(|e| e.id()).collect();
    let commit = plan(&book, &[groceries_rule(&book)], &entries, &[]).commit(Some(&selection(&ids)));
    assert_eq!(commit.writes.len(), 4);
    assert_eq!(commit.undo.entries, entries, "updatedAt and everything else, byte for byte");
    assert!(commit.undo.entries.iter().all(|e| e.transaction.updated_at == old));
}

#[test]
fn whatTheOwnerEditedAfterWritingStartsUnticked() {
    let book = RuleBook::new();
    let created = Instant::from_seconds(1_700_000_000);
    let spec = |day: i64, updated: Option<Instant>| Spec {
        place: Some(&book.five_shop),
        category: Some(&book.cafe),
        day,
        created: Some(created),
        updated,
        ..Default::default()
    };
    let untouched = book.expense(spec(0, None));
    let edited = book.expense(spec(1, Some(created.adding_seconds(3_600))));
    let quickly = book.expense(spec(2, Some(created.adding_seconds(5))));
    let result = plan(&book, &[groceries_rule(&book)], &[untouched.clone(), edited.clone(), quickly.clone()], &[]);
    assert_eq!(result.items.len(), 3, "all are shown, with a tick each");
    assert_eq!(result.default_selection(), selection(&[untouched.id(), quickly.id()]));
    assert_eq!(result.items.iter().find(|i| i.id() == edited.id()).map(|i| i.edited_by_hand), Some(true));
    let written: HashSet<Uuid> = result.commit(None).writes.iter().map(|w| w.id()).collect();
    assert_eq!(written, selection(&[untouched.id(), quickly.id()]));
    // The owner may tick it back.
    let ticked = result.commit(Some(&selection(&[edited.id()])));
    assert_eq!(ticked.writes.iter().map(|w| w.id()).collect::<Vec<_>>(), vec![edited.id()]);
}

#[test]
fn whatAlreadyLooksRightIsCountedAndNotWritten() {
    let book = RuleBook::new();
    let done =
        book.expense(Spec { place: Some(&book.five_shop), category: Some(&book.groceries), ..Default::default() });
    let todo =
        book.expense(Spec { place: Some(&book.five_shop), category: Some(&book.cafe), day: 1, ..Default::default() });
    let other =
        book.expense(Spec { place: Some(&book.taxi), category: Some(&book.cafe), day: 2, ..Default::default() });
    let result = plan(&book, &[groceries_rule(&book)], &[done, todo.clone(), other], &[]);
    assert_eq!(result.scanned, 3);
    assert_eq!(result.matched, 2);
    assert_eq!(result.unchanged, 1);
    assert_eq!(result.items.iter().map(|i| i.id()).collect::<Vec<_>>(), vec![todo.id()]);
}

#[test]
fn theRuleChangesTheCategorySourceAndRecomputesQuality() {
    let book = RuleBook::new();
    let cheap = Category {
        kind: CategoryKind::Expense,
        name: "Хорошее".into(),
        sort: 5,
        quality: Some(Quality::Good),
        ..Default::default()
    };
    let tree = CategoryTree::new(&[cheap.clone(), book.cafe.clone()]);
    let mut entry =
        book.expense(Spec { place: Some(&book.five_shop), category: Some(&book.cafe), ..Default::default() });
    entry.parts[0].quality = Some(Quality::Neutral);
    entry.parts[0].quality_source = Some(QualitySource::Category);
    let rule = book.rule(vec![text("пятёрочка")], vec![set_category(cheap.id)]);
    let result = RuleBackfill::plan(
        &[rule],
        &[entry],
        &tree,
        &book.places(),
        &[],
        &ManualQualityHistory::default(),
        &book.calendar,
        now(),
    );
    let part = &result.items[0].after.parts[0];
    assert_eq!(part.category_id, Some(cheap.id));
    assert_eq!(part.category_source, CategorySource::Template, "not `manual`: the owner did not pick it");
    assert_eq!(part.quality, Some(Quality::Good), "a quality that was not mine follows the new category");
}

#[test]
fn aRuleQualityBecomesTheOwnersAndStaysThroughACategoryRule() {
    let book = RuleBook::new();
    let entry = book.expense(Spec { place: Some(&book.five_shop), category: Some(&book.cafe), ..Default::default() });
    let rules = vec![
        book.rule_at(vec![text("пятёрочка")], vec![RuleAction::SetQuality { quality: Quality::Bad }], 0, "", true),
        book.rule_at(vec![text("пятёрочка")], vec![set_category(book.groceries.id)], 1, "", true),
    ];
    let result = plan(&book, &rules, &[entry], &[]);
    let part = &result.items[0].after.parts[0];
    assert_eq!(part.category_id, Some(book.groceries.id));
    assert_eq!(part.quality, Some(Quality::Bad));
}

#[test]
fn tagsLandOnThePartsAndNeverTwice() {
    let book = RuleBook::new();
    let tag = Uuid::new_v4();
    let rule = book.rule(vec![in_category(book.cafe.id)], vec![add_tag(tag)]);
    let split = book.split("ужин", (&book.cafe, 700), (&book.groceries, 300), None);
    let plain = book.expense(Spec { category: Some(&book.coffee), day: 1, ..Default::default() });
    let linked = book.expense(Spec { category: Some(&book.cafe), day: 2, ..Default::default() });
    let existing = [PartTag { part_id: linked.parts[0].id, tag_id: tag }];
    let result = plan(&book, std::slice::from_ref(&rule), &[split.clone(), plain.clone(), linked], &existing);
    assert_eq!(result.items.len(), 2, "the third is tagged already");
    assert_eq!(result.unchanged, 1);
    let split_item = result.items.iter().find(|i| i.id() == split.id());
    assert_eq!(
        split_item.map(|i| i.added_tags.clone()),
        Some(vec![PartTag { part_id: split.parts[0].id, tag_id: tag }])
    );
    assert_eq!(
        split_item.map(|i| i.after.transaction.clone()),
        Some(split.transaction.clone()),
        "tags live in their own table"
    );
    let commit = result.commit(Some(&selection(&[split.id(), plain.id()])));
    assert_eq!(commit.tag_links_to_add.len(), 2);
    assert_eq!(
        commit.undo.tag_links_to_remove.iter().cloned().collect::<HashSet<_>>(),
        commit.tag_links_to_add.iter().cloned().collect::<HashSet<_>>()
    );
    // A tag-only change writes no operation.
    let tag_only = RuleBackfill::plan(
        &[rule],
        &[plain],
        &book.tree(),
        &Default::default(),
        &[],
        &ManualQualityHistory::default(),
        &book.calendar,
        now(),
    )
    .commit(None);
    assert!(tag_only.writes.is_empty() && tag_only.tag_links_to_add.len() == 1);
}

#[test]
fn aSplitKeepsItsOtherPartsWhenTheRuleNamesACategory() {
    let book = RuleBook::new();
    let rule = book.rule(vec![in_category(book.cafe.id)], vec![set_category(book.transport.id)]);
    let split = book.split("ужин", (&book.cafe, 700), (&book.groceries, 300), None);
    let result = plan(&book, &[rule], &[split], &[]);
    let after = &result.items[0].after;
    assert_eq!(
        after.parts.iter().map(|p| p.category_id).collect::<Vec<_>>(),
        vec![Some(book.transport.id), Some(book.groceries.id)]
    );
    assert!(after.is_balanced());
}

#[test]
fn whatTheLedgerKeepsInPlaceIsSkippedWithAReason() {
    let book = RuleBook::new();
    let mut payment =
        book.expense(Spec { place: Some(&book.five_shop), category: Some(&book.cafe), ..Default::default() });
    payment.transaction.debt_id = Some(Uuid::new_v4());
    let mut contribution =
        book.expense(Spec { place: Some(&book.five_shop), category: Some(&book.cafe), day: 1, ..Default::default() });
    contribution.parts[0].goal_id = Some(Uuid::new_v4());
    let result = plan(&book, &[groceries_rule(&book)], &[payment, contribution], &[]);
    assert!(result.items.is_empty());
    assert_eq!(
        result.skipped.iter().map(|s| s.reason).collect::<HashSet<_>>(),
        HashSet::from([BulkSkipReason::DebtPayment, BulkSkipReason::GoalContribution])
    );
}

#[test]
fn deletedOperationsAreNotLookedAt() {
    let book = RuleBook::new();
    let mut gone =
        book.expense(Spec { place: Some(&book.five_shop), category: Some(&book.cafe), ..Default::default() });
    gone.transaction.deleted_at = Some(now());
    let result = plan(&book, &[groceries_rule(&book)], &[gone], &[]);
    assert!(result.scanned == 0 && result.items.is_empty());
}

#[test]
fn oneLessonPerRuleNotOnePerOperation() {
    let book = RuleBook::new();
    let entries: Vec<TransactionEntry> = (0..300)
        .map(|i| {
            book.expense(Spec {
                place: Some(&book.five_shop),
                category: Some(&book.cafe),
                day: i,
                ..Default::default()
            })
        })
        .collect();
    let ids: Vec<Uuid> = entries.iter().map(|e| e.id()).collect();
    let rule = groceries_rule(&book);
    let commit = plan(&book, std::slice::from_ref(&rule), &entries, &[]).commit(Some(&selection(&ids)));
    assert_eq!(commit.writes.len(), 300);
    assert_eq!(
        commit.lessons,
        vec![RuleLesson {
            rule_id: rule.id, category_id: book.groceries.id, text: Some("пятёрочка".to_string())
        }]
    );
}

#[test]
fn conflictsBetweenRulesAreCounted() {
    let book = RuleBook::new();
    let rules = vec![
        groceries_rule(&book),
        book.rule_at(vec![text("пятёрочка")], vec![set_category(book.transport.id)], 1, "", true),
    ];
    let entry = book.expense(Spec { place: Some(&book.five_shop), category: Some(&book.cafe), ..Default::default() });
    let result = plan(&book, &rules, &[entry], &[]);
    assert_eq!(result.conflicts, 1);
    assert_eq!(result.items[0].after.parts[0].category_id, Some(book.groceries.id));
}

#[test]
fn noRulesNoWork() {
    let book = RuleBook::new();
    let entry = book.expense(Spec { place: Some(&book.five_shop), ..Default::default() });
    let result = plan(&book, &[], &[entry], &[]);
    assert!(result.items.is_empty() && result.matched == 0 && result.scanned == 1);
}
