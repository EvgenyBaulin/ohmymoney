//! Port of DraftOneOffTests.swift.
#![allow(non_snake_case)]

use core_kit::model::{TransactionDraft, TransactionEntry};
use core_kit::{AmountE4, CoreError, Instant, Uuid, Zone};

fn same(amount: AmountE4) -> Result<AmountE4, CoreError> {
    Ok(amount)
}

fn saved_entry(one_off: bool) -> TransactionEntry {
    let mut draft = TransactionDraft {
        amount: AmountE4::whole(300),
        note: Some("cinema".into()),
        is_one_off: one_off,
        ..Default::default()
    };
    draft.normalize_single_part();
    draft.materialize(Uuid::new_v4(), Instant::now(), &Zone::moscow(), &same).unwrap()
}

fn updating(draft: &TransactionDraft, original: &TransactionEntry) -> TransactionEntry {
    draft.materialize_updating(original, Instant::now(), &Zone::moscow(), &same).unwrap()
}

#[test]
fn aDraftDefaultsToNotOneOff() {
    assert!(!TransactionDraft::default().is_one_off);
    assert!(!saved_entry(false).transaction.is_one_off);
}

#[test]
fn theMarkGoesIntoTheOperationItMakes() {
    assert!(saved_entry(true).transaction.is_one_off);
}

#[test]
fn reopeningAMarkedOperationKeepsTheMark() {
    assert!(TransactionDraft::from_entry(&saved_entry(true)).is_one_off);
    assert!(!TransactionDraft::from_entry(&saved_entry(false)).is_one_off);
}

#[test]
fn anEditThatLeavesTheMarkAloneKeepsIt() {
    let marked = saved_entry(true);
    let mut draft = TransactionDraft::from_entry(&marked);
    draft.note = Some("cinema with friends".into());
    let edited = updating(&draft, &marked);
    assert!(edited.transaction.is_one_off, "an edit of the note must not take the mark off");
    assert_eq!(edited.transaction.note.as_deref(), Some("cinema with friends"));
}

#[test]
fn theMarkCanBeTakenOffAndPutOnByAnEdit() {
    let marked = saved_entry(true);
    let mut draft = TransactionDraft::from_entry(&marked);
    draft.is_one_off = false;
    assert!(!updating(&draft, &marked).transaction.is_one_off);

    let plain = saved_entry(false);
    let mut other = TransactionDraft::from_entry(&plain);
    other.is_one_off = true;
    assert!(updating(&other, &plain).transaction.is_one_off);
    assert_ne!(other, TransactionDraft::from_entry(&plain), "an unsaved mark is a change of the draft");
}
