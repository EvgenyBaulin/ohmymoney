//! Port of DraftWarrantyTests.swift.
#![allow(non_snake_case)]

use core_kit::model::{TransactionDraft, TransactionEntry};
use core_kit::{AmountE4, CoreError, DateOnly, Instant, Uuid, Zone};

fn same(amount: AmountE4) -> Result<AmountE4, CoreError> {
    Ok(amount)
}

fn until() -> DateOnly {
    DateOnly::new(2028, 10, 29)
}

fn return_day() -> DateOnly {
    DateOnly::new(2026, 11, 12)
}

fn materialize(draft: &TransactionDraft) -> TransactionEntry {
    draft.materialize(Uuid::new_v4(), Instant::now(), &Zone::moscow(), &same).unwrap()
}

fn updating(draft: &TransactionDraft, saved: &TransactionEntry) -> TransactionEntry {
    draft.materialize_updating(saved, Instant::now(), &Zone::moscow(), &same).unwrap()
}

fn bought() -> TransactionEntry {
    let mut draft = TransactionDraft {
        amount: AmountE4::whole(5_000),
        note: Some("kettle".into()),
        warranty_until: Some(until()),
        warranty_where: Some("  folder «Appliances»  ".into()),
        return_until: Some(return_day()),
        ..Default::default()
    };
    draft.normalize_single_part();
    materialize(&draft)
}

#[test]
fn aDraftStartsWithNoTerms() {
    let draft = TransactionDraft::default();
    assert!(draft.warranty_until.is_none() && draft.warranty_where.is_none() && draft.return_until.is_none());
}

#[test]
fn theTermsGoIntoTheOperationAndTheTextIsTrimmed() {
    let transaction = bought().transaction;
    assert_eq!(transaction.warranty_until, Some(until()));
    assert_eq!(transaction.warranty_where.as_deref(), Some("folder «Appliances»"));
    assert_eq!(transaction.return_until, Some(return_day()));
}

#[test]
fn blankPlaceReadsAsNone() {
    let mut draft =
        TransactionDraft { amount: AmountE4::whole(1), warranty_where: Some("   ".into()), ..Default::default() };
    draft.normalize_single_part();
    assert_eq!(materialize(&draft).transaction.warranty_where, None);
}

#[test]
fn reopeningAndEditingSomethingElseKeepsThem() {
    let saved = bought();
    let mut draft = TransactionDraft::from_entry(&saved);
    assert!(draft.warranty_until == Some(until()) && draft.return_until == Some(return_day()));
    draft.note = Some("kettle, red".into());
    let edited = updating(&draft, &saved).transaction;
    assert_eq!(edited.note.as_deref(), Some("kettle, red"));
    assert_eq!(edited.warranty_until, Some(until()));
    assert_eq!(edited.warranty_where.as_deref(), Some("folder «Appliances»"));
    assert_eq!(edited.return_until, Some(return_day()));
}

#[test]
fn theTermsCanBeChangedAndRemovedByAnEdit() {
    let saved = bought();
    let mut draft = TransactionDraft::from_entry(&saved);
    draft.warranty_until = None;
    draft.return_until = Some(DateOnly::new(2026, 12, 1));
    let edited = updating(&draft, &saved).transaction;
    assert_eq!(edited.warranty_until, None);
    assert_eq!(edited.return_until, Some(DateOnly::new(2026, 12, 1)));
}
