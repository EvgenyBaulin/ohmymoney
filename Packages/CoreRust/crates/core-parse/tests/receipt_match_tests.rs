//! Поиск операции для чека; время чека для найденной операции; почти подходящие операции; чек,
//! разделённый вручную.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::id;
use common::receipts::{calendar, candidate, receipt, spec, zone_calendar};
use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::kit::travel_day::TravelDay;
use core_kit::kit::zone::Zone;
use core_kit::model::TransactionKind;
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Uuid};
use core_parse::receipt::*;

fn propose(candidates: &[ReceiptCandidate]) -> ReceiptProposal {
    ReceiptMatch::propose(&receipt(), candidates, &calendar())
}

fn ids(candidates: &[ReceiptCandidate]) -> Vec<Uuid> {
    candidates.iter().map(|c| c.id).collect()
}

#[test]
fn sameSumSameDayIsOffered() {
    let ReceiptProposal::Supplement { found, moment, others } = propose(&[candidate("01", 29)]) else {
        panic!("expected a supplement")
    };
    assert_eq!(found.id, id("01"));
    assert!(others.is_empty());
    assert_eq!(calendar().time_of_day(moment), TimeOfDay::new(18, 32));
}

#[test]
fn aReceiptThatTheOperationsOfTheDayAddUpToIsRecognisedAsTheirs() {
    let candidates = [
        spec("01", 29).hour(18).amount(6_000_000).build(),
        spec("02", 29).hour(18).amount(6_505_000).build(),
        spec("03", 29).hour(9).amount(1_000_000).build(),
        spec("04", 28).hour(18).amount(3_000_000).build(),
        spec("05", 29).hour(18).amount(5_000_000).kind(TransactionKind::Income).build(),
    ];
    let ReceiptProposal::New(draft) = propose(&candidates) else { panic!("no operation has the sum: a new one") };
    let same_day: HashSet<Uuid> = draft.same_day.iter().map(|c| c.id).collect();
    assert_eq!(same_day, HashSet::from([id("01"), id("02"), id("03")]));
    let parts: HashSet<Uuid> = draft.split_parts.iter().map(|c| c.id).collect();
    assert_eq!(parts, HashSet::from([id("01"), id("02")]));
}

#[test]
fn withoutAnExactSplitTheDayIsListedAndNothingIsClaimed() {
    let candidates = [spec("01", 29).amount(6_000_000).build(), spec("02", 29).amount(5_000_000).build()];
    let ReceiptProposal::New(draft) = propose(&candidates) else { panic!("expected a new operation") };
    assert_eq!(draft.same_day.len(), 2);
    assert!(draft.split_parts.is_empty());
    assert!(ReceiptMatch::same_day(&receipt(), &[spec("03", 29).amount(12_505_000).build()], &calendar()).is_empty());
}

#[test]
fn aDayEitherWayIsEnoughTwoDaysAreNot() {
    for day in [28, 30] {
        assert!(!matches!(propose(&[candidate("01", day)]), ReceiptProposal::New(_)), "day {day} should match");
    }
    for day in [27, 31] {
        assert!(matches!(propose(&[candidate("01", day)]), ReceiptProposal::New(_)), "day {day} should not match");
    }
}

#[test]
fn monthBoundaryCountsAsNeighbours() {
    let receipt = ReceiptQRParser::parse("t=20261101T0030&s=1250.50&n=1").unwrap();
    let proposal = ReceiptMatch::propose(&receipt, &[candidate("01", 31)], &calendar());
    assert!(!matches!(proposal, ReceiptProposal::New(_)), "31 October is the day before 1 November");
}

#[test]
fn theNearestComesFirstTheSameDayBeforeANeighbour() {
    let candidates = [
        spec("01", 28).hour(18).build(),
        spec("02", 29).hour(9).build(),
        spec("03", 29).hour(18).build(),
        spec("04", 30).hour(18).build(),
    ];
    let ReceiptProposal::Supplement { found, others, .. } = propose(&candidates) else {
        panic!("expected a supplement")
    };
    assert_eq!(found.id, id("03"));
    assert_eq!(ids(&others), [id("02"), id("04"), id("01")]);
}

#[test]
fn anotherSumKindOrCurrencyIsNotAMatch() {
    let candidates = [
        spec("01", 29).amount(12_505_001).build(),
        spec("02", 29).kind(TransactionKind::Income).build(),
        spec("03", 29).kind(TransactionKind::Refund).build(),
        spec("04", 29).currency(CurrencyCode::new("USD")).build(),
    ];
    let ReceiptProposal::New(draft) = propose(&candidates) else { panic!("expected a new operation") };
    assert_eq!(draft.kind, TransactionKind::Expense);
    assert_eq!(draft.currency, CurrencyCode::rub());
    assert_eq!(draft.amount_e4.raw, 12_505_000);
    assert_eq!(draft.day, DateOnly::new(2026, 10, 29));
    assert_eq!(draft.time, TimeOfDay::new(18, 32));
}

#[test]
fn aRefundReceiptLooksForARefund() {
    let refund = ReceiptQRParser::parse("t=20261029T183200&s=1250.50&n=2").unwrap();
    let candidates = [candidate("01", 29), spec("02", 29).kind(TransactionKind::Refund).build()];
    let ReceiptProposal::Supplement { found, .. } = ReceiptMatch::propose(&refund, &candidates, &calendar()) else {
        panic!("expected a supplement")
    };
    assert_eq!(found.id, id("02"));
}

#[test]
fn nothingAtAllIsANewOperation() {
    let ReceiptProposal::New(draft) = propose(&[]) else { panic!("expected a new operation") };
    assert_eq!(calendar().day_of(draft.moment), draft.day);
}

fn tokyo_candidate(tail: &str, day: i64, hour: i64, minute: i64) -> ReceiptCandidate {
    let tokyo = zone_calendar("Asia/Tokyo");
    ReceiptCandidate {
        time_zone_id: Some("Asia/Tokyo".into()),
        ..ReceiptCandidate::new(
            id(tail),
            TransactionKind::Expense,
            tokyo.moment(DateOnly::new(2026, 10, day), hour, minute),
            AmountE4::new(12_505_000),
        )
    }
}

#[test]
fn theDayOfAnOperationIsTheDayInItsOwnZone() {
    assert!(matches!(propose(&[tokyo_candidate("09", 31, 23, 30)]), ReceiptProposal::New(_)), "two days apart");
    assert!(!matches!(propose(&[tokyo_candidate("08", 30, 1, 0)]), ReceiptProposal::New(_)), "one day apart");
}

#[test]
fn theTimeIsReadInTheZoneOfTheOperation() {
    let owner = CalendarContext::new(Zone::from_identifier("Asia/Tokyo").unwrap(), Some(TravelDay::moscow_zone()), 1);
    let receipt = ReceiptQRParser::parse("t=20261029T183200&s=10.00&n=1").unwrap();
    let moscow = CalendarContext::moscow();
    let candidate = ReceiptCandidate::new(
        id("01"),
        TransactionKind::Expense,
        moscow.moment(DateOnly::new(2026, 10, 29), 12, 0),
        AmountE4::new(100_000),
    );
    let ReceiptProposal::Supplement { moment, .. } = ReceiptMatch::propose(&receipt, &[candidate], &owner) else {
        panic!("expected a supplement")
    };
    assert_eq!(moscow.time_of_day(moment), TimeOfDay::new(18, 32));
    assert_eq!(moscow.day_of(moment), DateOnly::new(2026, 10, 29));
}

#[test]
fn aTipOrARoundingGivesASuggestionNeverAMatch() {
    let tip = spec("01", 29).amount(13_000_000).build();
    let rounded = spec("02", 29).amount(12_500_000).build();
    let far = spec("03", 29).amount(20_000_000).build();
    let ReceiptProposal::New(draft) = propose(&[tip, rounded, far]) else {
        panic!("a near sum is not the receipt's own")
    };
    assert_eq!(ids(&draft.similar), [id("02"), id("01")], "nearest sum first");
}

#[test]
fn aWholeDayIsAllowedAndAnExactMatchHidesTheSuggestions() {
    let early = spec("01", 29).hour(5).amount(13_000_000).build();
    let evening = spec("02", 29).hour(20).amount(13_000_000).build();
    let near = ReceiptMatch::similar(&receipt(), &[early, evening.clone()], &calendar());
    assert_eq!(ids(&near), [id("02"), id("01")]);
    let ReceiptProposal::Supplement { found, others, .. } = propose(&[evening, candidate("03", 29)]) else {
        panic!("expected the exact match")
    };
    assert!(found.id == id("03") && others.is_empty());
}

#[test]
fn fivePercentAndOneDayAreInclusiveWithoutAnAbsoluteMinimum() {
    let receipt = ReceiptQRParser::parse("t=20261029T183200&s=100.00&n=1").unwrap();
    let moment = receipt.moment(&calendar());
    let near = |amount: i64, seconds: i64| {
        ReceiptCandidate::new(
            Uuid::new_v4(),
            TransactionKind::Expense,
            moment.adding_seconds(seconds),
            AmountE4::new(amount),
        )
    };
    for amount in [950_000, 1_050_000] {
        for seconds in [-86_400, 86_400] {
            let boundary = near(amount, seconds);
            assert_eq!(ReceiptMatch::similar(&receipt, std::slice::from_ref(&boundary), &calendar()), vec![boundary]);
        }
    }
    let outside = [near(949_999, 0), near(1_050_001, 0), near(1_010_000, -86_401), near(1_010_000, 86_401)];
    assert!(ReceiptMatch::similar(&receipt, &outside, &calendar()).is_empty());
}

fn food() -> Uuid {
    id("0a")
}

fn home() -> Uuid {
    id("0b")
}

fn line(category_id: Uuid, amount_e4: AmountE4) -> ReceiptSplitLine {
    ReceiptSplitLine { category_id, amount_e4 }
}

#[test]
fn theRemainderGoesToTheChosenCategoryAndPartsAddUp() {
    let total = AmountE4::whole(1_000);
    let split = ReceiptSplit::new(total, vec![line(food(), AmountE4::whole(700))]);
    assert_eq!(split.remainder(), AmountE4::whole(300));
    let parts = split.parts(Some(home())).unwrap();
    assert_eq!(parts.iter().map(|p| p.category_id).collect::<Vec<_>>(), [food(), home()]);
    assert_eq!(AmountE4::sum(parts.iter().map(|p| p.amount_e4)), total);
}

#[test]
fn anIncompleteOrOverfullSplitIsRefused() {
    let total = AmountE4::whole(1_000);
    let some = ReceiptSplit::new(total, vec![line(food(), AmountE4::whole(700))]);
    assert_eq!(some.parts(None), Err(ReceiptSplitProblem::NotAllAssigned));
    let over = ReceiptSplit::new(total, vec![line(food(), AmountE4::whole(1_200))]);
    assert_eq!(over.parts(Some(home())), Err(ReceiptSplitProblem::ExceedsTotal));
    let negative = ReceiptSplit::new(total, vec![line(food(), AmountE4::whole(-5))]);
    assert_eq!(negative.parts(Some(home())), Err(ReceiptSplitProblem::NonPositiveLine));
}

#[test]
fn linesOfOneCategoryMergeAndEmptyOnesGo() {
    let total = AmountE4::whole(1_000);
    let split = ReceiptSplit::new(
        total,
        vec![line(food(), AmountE4::whole(400)), line(home(), AmountE4::ZERO), line(food(), AmountE4::whole(600))],
    );
    assert_eq!(split.parts(None).unwrap(), vec![line(food(), total)]);
}

#[test]
fn anEvenSplitNeverLosesACent() {
    let split = ReceiptSplit::evenly(AmountE4::new(1_000_001), &[food(), home(), id("0c")]);
    assert!(split.remainder().is_zero());
    assert_eq!(split.parts(None).unwrap().len(), 3);
}
