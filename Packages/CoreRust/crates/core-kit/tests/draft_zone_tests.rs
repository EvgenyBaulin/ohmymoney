//! Port of DraftZoneTests.swift.
#![allow(non_snake_case)]

use core_kit::kit::travel_day::TravelDay;
use core_kit::model::TransactionDraft;
use core_kit::{AmountE4, CoreError, Instant, Uuid, Zone};

const AT: Instant = Instant::from_seconds(1_790_000_000);

fn same(amount: AmountE4) -> Result<AmountE4, CoreError> {
    Ok(amount)
}

fn bali() -> Zone {
    Zone::from_identifier("Asia/Makassar").unwrap()
}

fn draft(moment: Instant) -> TransactionDraft {
    let mut draft = TransactionDraft { occurred_at: moment, amount: AmountE4::whole(350), ..Default::default() };
    draft.normalize_single_part();
    draft
}

#[test]
fn aNewOperationRecordsTheZoneOfTheMac() {
    let entry = draft(AT).materialize(Uuid::new_v4(), AT, &bali(), &same).unwrap();
    assert_eq!(entry.transaction.time_zone_id.as_deref(), Some("Asia/Makassar"));
}

#[test]
fn aMacInMoscowRecordsNothing() {
    let entry = draft(AT).materialize(Uuid::new_v4(), AT, &TravelDay::moscow_zone(), &same).unwrap();
    assert_eq!(entry.transaction.time_zone_id, None);
}

#[test]
fn anEditThatLeavesTheMomentLeavesTheZone() {
    let saved = draft(AT).materialize(Uuid::new_v4(), AT, &bali(), &same).unwrap();
    let mut edited = draft(AT);
    edited.note = Some("ужин".into());
    let updated = edited.materialize_updating(&saved, AT, &TravelDay::moscow_zone(), &same).unwrap();
    assert_eq!(
        updated.transaction.time_zone_id.as_deref(),
        Some("Asia/Makassar"),
        "the Mac is home, the record is not"
    );
    assert_eq!(updated.transaction.note.as_deref(), Some("ужин"));
}

#[test]
fn anEditThatMovesTheMomentIsADateTypedOnThisMac() {
    let saved = draft(AT).materialize(Uuid::new_v4(), AT, &bali(), &same).unwrap();
    let moved =
        draft(AT.adding_seconds(86_400)).materialize_updating(&saved, AT, &TravelDay::moscow_zone(), &same).unwrap();
    assert_eq!(moved.transaction.time_zone_id, None);
}
