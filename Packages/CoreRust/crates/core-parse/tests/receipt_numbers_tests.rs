//! Номера чека и повтор.
#![allow(non_snake_case)]

mod common;

use common::id;
use common::receipts::calendar;
use core_kit::model::{ReceiptNumbers, TransactionKind};
use core_kit::{AmountE4, DateOnly};
use core_parse::receipt::*;

const TEXT: &str = "t=20260115T1030&s=150.00&fn=9999078900001111&i=42&fp=123456789&n=1";

fn receipt(text: &str) -> ReceiptQR {
    ReceiptQRParser::parse(text).unwrap_or_else(|| panic!("{text}"))
}

fn candidate(tail: &str, day: i64, month: i64, amount: i64, receipt: Option<ReceiptNumbers>) -> ReceiptCandidate {
    ReceiptCandidate {
        receipt,
        ..ReceiptCandidate::new(
            id(tail),
            TransactionKind::Expense,
            calendar().moment(DateOnly::new(2026, month, day), 10, 0),
            AmountE4::new(amount),
        )
    }
}

fn numbers(drive: &str, document: &str, sign: Option<&str>) -> Option<ReceiptNumbers> {
    ReceiptNumbers::new(Some(drive), Some(document), sign, None)
}

#[test]
fn leadingZerosOfThePrintedNumbersMakeTheSameKey() {
    let from_code = receipt(TEXT).numbers().unwrap();
    let from_paper =
        receipt("t=20260115T1030&s=150.00&fn=9999078900001111&i=0000000042&fp=0123456789&n=1").numbers().unwrap();
    assert_eq!(from_paper.document_number, "42");
    assert_eq!(from_paper.fiscal_sign.as_deref(), Some("123456789"));
    assert_eq!(from_code, from_paper);
    assert!(from_code.is_same_receipt(&from_paper));
    assert_eq!(from_code.operation, Some(1));
}

#[test]
fn anotherDocumentOfTheSameDriveIsAnotherReceipt() {
    let first = receipt(TEXT).numbers().unwrap();
    let next = receipt("t=20260115T1030&s=150.00&fn=9999078900001111&i=43&fp=123456789&n=1").numbers().unwrap();
    assert!(!first.is_same_receipt(&next));
}

#[test]
fn theSameMomentAndSumOnAnotherDriveIsNotARepeat() {
    let first = receipt(TEXT).numbers().unwrap();
    let other = receipt("t=20260115T1030&s=150.00&fn=9999078900002222&i=42&fp=123456789&n=1").numbers().unwrap();
    assert!(!first.is_same_receipt(&other));
}

#[test]
fn aReceiptWithoutDriveOrDocumentHasNoKey() {
    for text in [
        "t=20260115T1030&s=150.00&n=1",
        "t=20260115T1030&s=150.00&fn=9999078900001111&n=1",
        "t=20260115T1030&s=150.00&i=42&n=1",
        "t=20260115T1030&s=150.00&fn=99x9&i=42",
    ] {
        assert_eq!(receipt(text).numbers(), None, "{text}");
    }
}

#[test]
fn aDifferentFiscalSignUnderOneKeyIsNotTheSameReceipt() {
    let first = receipt(TEXT).numbers().unwrap();
    assert!(!first.is_same_receipt(&numbers("9999078900001111", "42", Some("987654321")).unwrap()));
    assert!(first.is_same_receipt(&numbers("9999078900001111", "42", None).unwrap()), "a missing sign checks nothing");
}

#[test]
fn canonicalDigits() {
    assert_eq!(ReceiptNumbers::canonical("0000000042").as_deref(), Some("42"));
    assert_eq!(ReceiptNumbers::canonical(" 42 ").as_deref(), Some("42"));
    assert_eq!(ReceiptNumbers::canonical("000").as_deref(), Some("0"));
    assert_eq!(ReceiptNumbers::canonical(""), None);
    assert_eq!(ReceiptNumbers::canonical("4 2"), None);
    assert_eq!(ReceiptNumbers::canonical("-42"), None);
    assert_eq!(ReceiptNumbers::canonical("٤٢"), None, "only ASCII digits");
}

#[test]
fn theSameReceiptFindsTheOperationAndIsNotRecordedAgain() {
    let read = receipt(TEXT);
    let holder = candidate("01", 15, 1, 1_500_000, read.numbers());
    let free = candidate("02", 15, 1, 1_500_000, None);
    let all = [free, holder.clone()];
    assert_eq!(ReceiptMatch::propose(&read, &all, &calendar()), ReceiptProposal::AlreadyRecorded(holder.clone()));
    let paper = receipt("t=20260115T1030&s=150.00&fn=9999078900001111&i=0000000042&fp=0123456789&n=1");
    assert_eq!(ReceiptMatch::propose(&paper, &all, &calendar()), ReceiptProposal::AlreadyRecorded(holder));
}

#[test]
fn theOperationIsFoundWhateverItsSumOrDayNow() {
    let read = receipt(TEXT);
    let holder = candidate("01", 3, 3, 99, read.numbers());
    assert_eq!(
        ReceiptMatch::propose(&read, std::slice::from_ref(&holder), &calendar()),
        ReceiptProposal::AlreadyRecorded(holder)
    );
}

#[test]
fn anOperationOfAnotherReceiptIsAnotherPurchase() {
    let read = receipt(TEXT);
    let other = numbers("9999078900001111", "43", None);
    let taken = candidate("01", 15, 1, 1_500_000, other.clone());
    let ReceiptProposal::New(draft) = ReceiptMatch::propose(&read, &[taken], &calendar()) else {
        panic!("an operation of another receipt is not this purchase")
    };
    let nearly_taken = candidate("02", 15, 1, 1_510_000, other);
    assert!(draft.similar.is_empty());
    assert!(ReceiptMatch::similar(&read, &[nearly_taken], &calendar()).is_empty());
}

#[test]
fn aReceiptWithoutAKeyIsNeverARepeat() {
    let read = receipt("t=20260115T1030&s=150.00&n=1");
    let holder = candidate("01", 15, 1, 1_500_000, numbers("9999078900001111", "42", None));
    assert_eq!(ReceiptMatch::recorded(&read, &[holder]), None);
}

#[test]
fn ofTwoHoldersTheEarliestIsShown() {
    let read = receipt(TEXT);
    let later = candidate("02", 16, 1, 1_500_000, read.numbers());
    let earlier = candidate("01", 15, 1, 1_500_000, read.numbers());
    assert_eq!(ReceiptMatch::recorded(&read, &[later, earlier.clone()]), Some(earlier));
}

#[test]
fn refundsOfASaleOfferANewRefundNeverAPurchase() {
    let purchase = candidate("01", 15, 1, 10_000_000, None);
    for sum in ["600.00", "100.00"] {
        let refund = receipt(&format!("t=20260115T1630&s={sum}&fn=9999000000000002&i=7&fp=111&n=2"));
        let ReceiptProposal::New(draft) = ReceiptMatch::propose(&refund, std::slice::from_ref(&purchase), &calendar())
        else {
            panic!("a refund of {sum} must not find the purchase of 1000")
        };
        assert_eq!(draft.kind, TransactionKind::Refund);
        assert!(draft.similar.is_empty());
    }
}

#[test]
fn theKindsOfSettlement() {
    assert_eq!(receipt("t=20260115T1030&s=1.00&n=3").operation.transaction_kind(), TransactionKind::Expense);
    assert_eq!(receipt("t=20260115T1030&s=1.00&n=4").operation.transaction_kind(), TransactionKind::Refund);
    assert_eq!(receipt("t=20260115T1030&s=1.00").operation, ReceiptOperation::Sale);
    assert_eq!(ReceiptQRParser::parse("t=20260115T1030&s=1.00&n=5"), None);
    assert_eq!(ReceiptQRParser::parse("t=20260115T1030&s=1.00&n=0"), None);
}

#[test]
fn theLinkOfAnOperatorOfFiscalDataIsRead() {
    let link = receipt("https://check.example/rec?t=20260115T1030&s=150.00&fn=9999078900001111&i=42&fp=123456789&n=1");
    assert_eq!(link.numbers(), receipt(TEXT).numbers());
}
