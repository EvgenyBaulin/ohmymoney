//! Чек: объяснение близкой операции.
#![allow(non_snake_case)]

mod common;

use common::id;
use common::receipts::{calendar, receipt, spec, zone_calendar};
use core_kit::model::{ReceiptNumbers, TransactionKind};
use core_kit::{AmountE4, DateOnly};
use core_parse::receipt::{ReceiptCandidate, ReceiptMatch, ReceiptNearMatch, ReceiptProposal};

fn nearby(candidates: &[ReceiptCandidate]) -> Vec<ReceiptNearMatch> {
    ReceiptMatch::nearby(&receipt(), candidates, &calendar())
}

#[test]
fn aRoundingToTheRoubleIsNamedAsOne() {
    let rounded = spec("01", 29).amount(12_500_000).build();
    let tip = spec("02", 29).amount(13_000_000).build();
    let found = nearby(&[tip, rounded]);
    assert_eq!(found.iter().map(|n| n.candidate.id).collect::<Vec<_>>(), [id("01"), id("02")]);
    assert_eq!(found[0].sum_difference_e4, -5_000);
    assert!(found[0].is_rounding());
    assert_eq!(found[1].sum_difference_e4, 495_000);
    assert!(!found[1].is_rounding());
}

#[test]
fn theRoundingEdgeIsOneRouble() {
    let edge = spec("01", 29).amount(12_505_000 + 10_000).build();
    let over = spec("02", 29).amount(12_505_000 - 10_001).build();
    let found = nearby(&[edge, over]);
    let rounding = |tail: &str| found.iter().find(|n| n.candidate.id == id(tail)).map(|n| n.is_rounding());
    assert_eq!(rounding("01"), Some(true));
    assert_eq!(rounding("02"), Some(false));
}

#[test]
fn theDayOfTheOperationIsRelativeToTheReceipt() {
    let found = nearby(&[
        spec("01", 29).hour(20).amount(12_500_000).build(),
        spec("02", 28).hour(20).amount(12_500_000).build(),
        spec("03", 30).hour(8).amount(12_500_000).build(),
    ]);
    let offset = |tail: &str| found.iter().find(|n| n.candidate.id == id(tail)).map(|n| n.day_offset);
    assert_eq!(offset("01"), Some(0));
    assert_eq!(offset("02"), Some(-1));
    assert_eq!(offset("03"), Some(1));
}

#[test]
fn theWindowIsReadOnTheClockOfTheZoneTheOperationWasRecordedIn() {
    let auckland = zone_calendar("Pacific/Auckland");
    let at = |tail: &str, hour: i64| ReceiptCandidate {
        time_zone_id: Some("Pacific/Auckland".into()),
        ..ReceiptCandidate::new(
            id(tail),
            TransactionKind::Expense,
            auckland.moment(DateOnly::new(2026, 10, 28), hour, 0),
            AmountE4::new(13_000_000),
        )
    };
    let trip = at("01", 20);
    assert_eq!(nearby(std::slice::from_ref(&trip)).iter().map(|n| n.candidate.id).collect::<Vec<_>>(), [id("01")]);
    assert_eq!(nearby(std::slice::from_ref(&trip)).first().map(|n| n.day_offset), Some(-1));
    assert!(nearby(&[at("02", 17)]).is_empty());
}

#[test]
fn theDraftCarriesTheExplainedList() {
    let rounded = spec("01", 29).amount(12_500_000).build();
    let ReceiptProposal::New(draft) = ReceiptMatch::propose(&receipt(), &[rounded], &calendar()) else {
        panic!("a near sum is not the receipt's own")
    };
    assert_eq!(
        draft.nearby.iter().map(|n| n.candidate.id).collect::<Vec<_>>(),
        draft.similar.iter().map(|c| c.id).collect::<Vec<_>>()
    );
    assert_eq!(draft.nearby.first().map(|n| n.is_rounding()), Some(true));
}

#[test]
fn anOperationThatHoldsAReceiptIsNeverNear() {
    let taken = ReceiptCandidate {
        receipt: ReceiptNumbers::new(Some("1"), Some("2"), None, None),
        ..ReceiptCandidate::new(
            id("01"),
            TransactionKind::Expense,
            calendar().moment(DateOnly::new(2026, 10, 29), 18, 0),
            AmountE4::new(12_500_000),
        )
    };
    assert!(nearby(&[taken]).is_empty());
}
