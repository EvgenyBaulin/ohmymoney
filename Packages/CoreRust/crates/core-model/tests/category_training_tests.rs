//! What the model may learn from, and what it must not.
#![allow(non_snake_case)]

use core_kit::model::{CategoryKind, CategorySource, SystemRole};
use core_kit::{DateOnly, Uuid};
use core_model::CategoryQuery;
use core_model::category_training::{self, Row};

/// One change to what the model learns of a query.
type Edit = Box<dyn Fn(&mut CategoryQuery)>;

fn row() -> Row {
    Row {
        part_id: Uuid::new_v4(),
        category_id: Some(Uuid::new_v4()),
        system_role: None,
        category_source: CategorySource::Manual,
        external_id: None,
        is_deleted: false,
        query: CategoryQuery::new(DateOnly::new(2026, 9, 20), 1, CategoryKind::Expense, "кофе", 250),
    }
}

#[test]
fn anOperationTheOwnerFiledThemselvesIsLearnedFrom() {
    assert!(category_training::is_labelled(&row()));
    assert!(category_training::is_labelled(&Row { category_source: CategorySource::History, ..row() }));
    assert!(category_training::is_labelled(&Row { category_source: CategorySource::Template, ..row() }));
}

/// Parts in system categories are never learned from.
#[test]
fn aSystemCategoryIsNotEvidence() {
    for role in SystemRole::ALL {
        assert!(
            !category_training::is_labelled(&Row { system_role: Some(*role), ..row() }),
            "{} was learned from",
            role.raw_value()
        );
    }
}

/// An operation the application wrote itself is not the owner filing anything.
#[test]
fn whatTheApplicationWroteItselfIsNotEvidence() {
    for id in ["sched:1", "reimb:1", "reconcile:1"] {
        assert!(!category_training::is_labelled(&Row { external_id: Some(id.into()), ..row() }));
    }
}

/// And neither is the model's own guess.
#[test]
fn theModelDoesNotLearnFromItsOwnGuesses() {
    assert!(!category_training::is_labelled(&Row { category_source: CategorySource::Model, ..row() }));
}

#[test]
fn aPartWithoutACategoryOrADeletedOneIsNotEvidence() {
    assert!(!category_training::is_labelled(&Row { category_id: None, ..row() }));
    assert!(!category_training::is_labelled(&Row { is_deleted: true, ..row() }));
}

/// The fingerprint says whether anything worth retraining on has changed.
#[test]
fn theFingerprintChangesOnlyWhenTheExamplesDo() {
    let rows: Vec<_> = (0..20).map(|_| row()).collect();
    let examples = category_training::examples(&rows);
    let reversed: Vec<_> = examples.iter().rev().cloned().collect();
    assert_eq!(
        category_training::fingerprint(&examples),
        category_training::fingerprint(&reversed),
        "the order is not a change"
    );

    let mut changed = examples.clone();
    changed[0].category_id = Uuid::new_v4();
    assert_ne!(category_training::fingerprint(&examples), category_training::fingerprint(&changed));
}

/// An edit of anything the model learns is a change; an edit it cannot see is not one.
#[test]
fn theFingerprintChangesWhenWhatTheModelLearnsDoes() {
    let examples = category_training::examples(&(0..20).map(|_| row()).collect::<Vec<_>>());
    let before = category_training::fingerprint(&examples);
    let edits: Vec<(&str, Edit)> = vec![
        ("note", Box::new(|q| q.text = "кафе у дома".into())),
        ("place", Box::new(|q| q.place_id = Some(Uuid::new_v4()))),
        ("payment method", Box::new(|q| q.payment_method_id = Some(Uuid::new_v4()))),
        ("for whom", Box::new(|q| q.for_whom = "partner".into())),
        ("person", Box::new(|q| q.for_person_id = Some(Uuid::new_v4()))),
        ("amount", Box::new(|q| q.amount_whole = 50_000)),
    ];
    for (name, edit) in edits {
        let mut changed = examples.clone();
        edit(&mut changed[0].query);
        assert_ne!(before, category_training::fingerprint(&changed), "{name} edit unseen");
    }

    let mut same_bucket = examples.clone();
    same_bucket[0].query.amount_whole = 260;
    assert_eq!(before, category_training::fingerprint(&same_bucket));
}

/// A note, a place or an amount edited under the same category is a change too.
#[test]
fn theFingerprintChangesWhenWhatIsLearnedOfAnExampleDoes() {
    let examples = category_training::examples(&(0..20).map(|_| row()).collect::<Vec<_>>());
    let before = category_training::fingerprint(&examples);

    let mut renamed = examples.clone();
    renamed[0].query.text = "something else entirely".into();
    assert_ne!(before, category_training::fingerprint(&renamed));

    let mut moved = examples.clone();
    moved[0].query.place_id = Some(Uuid::new_v4());
    assert_ne!(before, category_training::fingerprint(&moved));

    let mut repriced = examples.clone();
    repriced[0].query.amount_whole = 1_000_000;
    assert_ne!(before, category_training::fingerprint(&repriced));
}
