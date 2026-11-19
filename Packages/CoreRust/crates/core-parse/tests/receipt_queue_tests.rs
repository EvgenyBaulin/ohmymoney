//! Очередь чеков.
#![allow(non_snake_case)]

mod common;

use common::receipts::{calendar, candidate, receipt, spec};
use core_parse::receipt::*;

fn action_for(candidates: &[ReceiptCandidate], receipt: &ReceiptQR, printed: bool) -> ReceiptQueueAction {
    ReceiptQueuePolicy::action(&ReceiptMatch::propose(receipt, candidates, &calendar()), printed)
}

fn action(candidates: &[ReceiptCandidate]) -> ReceiptQueueAction {
    action_for(candidates, &receipt(), false)
}

#[test]
fn theTallyCountsEachOutcome() {
    let mut queue = ReceiptQueue::new(5);
    assert!(queue.position() == 0 && !queue.is_finished());
    queue.settle(ReceiptQueueOutcome::Recorded);
    queue.settle(ReceiptQueueOutcome::Recorded);
    queue.settle(ReceiptQueueOutcome::Repeated);
    queue.settle(ReceiptQueueOutcome::Unread);
    assert!(!queue.is_finished() && queue.position() == 4);
    queue.settle(ReceiptQueueOutcome::Left);
    assert!(queue.is_finished());
    assert_eq!(queue.tally(), ReceiptQueueTally { recorded: 2, repeated: 1, unread: 1, left: 1 });
    assert_eq!(queue.tally().total(), 5);
}

#[test]
fn settlingAFinishedQueueChangesNothing() {
    let mut queue = ReceiptQueue::new(1);
    queue.settle(ReceiptQueueOutcome::Recorded);
    queue.settle(ReceiptQueueOutcome::Recorded);
    assert_eq!(queue.tally().recorded, 1);
}

#[test]
fn anEmptyQueueIsFinished() {
    assert!(ReceiptQueue::new(0).is_finished());
    assert_eq!(ReceiptQueue::new(-3).total, 0);
}

#[test]
fn aReceiptAlreadyOnAnOperationIsARepeat() {
    let mut held = candidate("01", 29);
    let with_numbers = ReceiptQRParser::parse("t=20261029T183200&s=1250.50&n=1&fn=1&i=2&fp=3").unwrap();
    held.receipt = with_numbers.numbers();
    assert_eq!(action_for(&[held], &with_numbers, false), ReceiptQueueAction::Repeated);
}

#[test]
fn oneOperationOfTheSameSumIsSupplementedByItself() {
    let only = candidate("01", 29);
    assert_eq!(action(std::slice::from_ref(&only)), ReceiptQueueAction::Supplement(only.id));
}

#[test]
fn severalOperationsOfTheSameSumAreAskedAbout() {
    assert_eq!(action(&[candidate("01", 29), candidate("02", 28)]), ReceiptQueueAction::Ask);
}

#[test]
fn nothingNearIsCreatedByItself() {
    assert_eq!(action(&[]), ReceiptQueueAction::Create);
    assert_eq!(action(&[spec("01", 3).amount(20_000_000).build()]), ReceiptQueueAction::Create);
}

#[test]
fn anythingThatMayBeTheSamePurchaseIsAskedAbout() {
    assert_eq!(action(&[spec("01", 29).amount(12_500_000).build()]), ReceiptQueueAction::Ask);
    assert_eq!(action(&[spec("02", 29).amount(1_000_000).build()]), ReceiptQueueAction::Ask);
}

#[test]
fn aReceiptReadFromPrintIsAlwaysAskedAbout() {
    assert_eq!(action_for(&[], &receipt(), true), ReceiptQueueAction::Ask);
    assert_eq!(action_for(&[candidate("01", 29)], &receipt(), true), ReceiptQueueAction::Ask);
}

#[test]
fn aRefundWithNoOperationToGoToIsAskedAbout() {
    let refund = ReceiptQRParser::parse("t=20261029T183200&s=1250.50&n=2").unwrap();
    assert_eq!(action_for(&[], &refund, false), ReceiptQueueAction::Ask);
}
