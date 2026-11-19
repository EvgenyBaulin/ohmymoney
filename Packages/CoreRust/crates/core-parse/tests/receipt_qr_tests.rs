//! QR кассового чека.
#![allow(non_snake_case)]

mod common;

use common::receipts::zone_calendar;
use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::model::TransactionKind;
use core_kit::{CalendarContext, DateOnly};
use core_parse::receipt::{ReceiptOperation, ReceiptQRParser};

#[test]
fn readsAReceiptWithSeconds() {
    let receipt =
        ReceiptQRParser::parse("t=20261029T183245&s=1250.50&fn=9960440300000000&i=12345&fp=2345678901&n=1").unwrap();
    assert_eq!(receipt.day, DateOnly::new(2026, 10, 29));
    assert_eq!(receipt.time, TimeOfDay::new(18, 32));
    assert_eq!(receipt.second, Some(45));
    assert_eq!(receipt.amount_e4.raw, 12_505_000);
    assert_eq!(receipt.operation, ReceiptOperation::Sale);
    assert_eq!(receipt.fiscal_drive.as_deref(), Some("9960440300000000"));
    assert_eq!(receipt.document_number.as_deref(), Some("12345"));
    assert_eq!(receipt.fiscal_sign.as_deref(), Some("2345678901"));
}

#[test]
fn secondsAreOptional() {
    let receipt = ReceiptQRParser::parse("t=20261029T1832&s=99.00&n=1").unwrap();
    assert_eq!(receipt.second, None);
    assert_eq!(receipt.time, TimeOfDay::new(18, 32));
}

#[test]
fn orderOfParametersAndExtrasDoNotMatter() {
    let receipt = ReceiptQRParser::parse("n=1&fp=1&extra=zzz&s=10.00&i=2&fn=3&t=20260102T0305").unwrap();
    assert_eq!(receipt.amount_e4.raw, 100_000);
    assert_eq!(receipt.day, DateOnly::new(2026, 1, 2));
    assert_eq!(receipt.time, TimeOfDay::new(3, 5));
}

#[test]
fn sumFormats() {
    let sum = |text: &str| ReceiptQRParser::parse(&format!("t=20261029T1832&s={text}&n=1")).map(|r| r.amount_e4.raw);
    assert_eq!(sum("250"), Some(2_500_000));
    assert_eq!(sum("250.5"), Some(2_505_000));
    assert_eq!(sum("250,05"), Some(2_500_500));
    assert_eq!(sum("0.01"), Some(100));
    for bad in ["0", "0.00", "-5.00", "1.2.3", "", "abc", "1 250.00", "1.23456"] {
        assert_eq!(sum(bad), None, "{bad}");
    }
}

#[test]
fn theSumIsExactAndNeverGoesThroughDouble() {
    assert_eq!(ReceiptQRParser::parse("t=20261029T1832&s=0.07&n=1").unwrap().amount_e4.raw, 700);
    assert_eq!(ReceiptQRParser::parse("t=20261029T1832&s=99999999.99&n=1").unwrap().amount_e4.raw, 999_999_999_900);
}

#[test]
fn operationKinds() {
    let kind = |n: &str| ReceiptQRParser::parse(&format!("t=20261029T1832&s=10.00&n={n}")).map(|r| r.operation);
    assert_eq!(kind("1"), Some(ReceiptOperation::Sale));
    assert_eq!(kind("2"), Some(ReceiptOperation::SaleReturn));
    assert_eq!(kind("3"), Some(ReceiptOperation::Payout));
    assert_eq!(kind("4"), Some(ReceiptOperation::PayoutReturn));
    assert_eq!(kind("5"), None);
    assert_eq!(kind("x"), None);
    let refund = ReceiptQRParser::parse("t=20261029T1832&s=10.00&n=2").unwrap();
    assert!(refund.is_refund());
    assert_eq!(refund.operation.transaction_kind(), TransactionKind::Refund);
    let without_n = ReceiptQRParser::parse("t=20261029T1832&s=10.00").unwrap();
    assert_eq!(without_n.operation, ReceiptOperation::Sale);
    assert!(!without_n.is_refund());
}

#[test]
fn rubbish() {
    for text in [
        "".to_string(),
        "hello".into(),
        "https://example.com/".into(),
        "t=20261029T1832".into(),
        "s=10.00&n=1".into(),
        "t=2026-10-29&s=10.00&n=1".into(),
        "t=20261329T1832&s=10.00&n=1".into(),
        "t=20260231T1832&s=10.00&n=1".into(),
        "t=20261029T2532&s=10.00&n=1".into(),
        "t=20261029T1862&s=10.00&n=1".into(),
        "t=20261029T183299&s=10.00&n=1".into(),
        "t=20261029T18&s=10.00&n=1".into(),
        "a=b&".repeat(500),
    ] {
        assert_eq!(ReceiptQRParser::parse(&text), None, "{text}");
    }
}

#[test]
fn tolerantToSurroundingNoise() {
    assert!(ReceiptQRParser::parse("  \nt=20261029T1832&s=10.00&fn=1&i=2&fp=3&n=1\r\n").is_some());
    let link = ReceiptQRParser::parse("https://check.example/?t=20261029T1832&s=10.00&n=1").unwrap();
    assert_eq!(link.amount_e4.raw, 100_000);
    assert_eq!(ReceiptQRParser::parse("t=20261029T18:32:10&s=10.00&n=1").and_then(|r| r.second), Some(10));
    assert!(ReceiptQRParser::parse("T=20261029t1832&S=10.00&N=1").is_some());
}

#[test]
fn theMomentIsReadOnTheClockOfTheOwnersCalendar() {
    let receipt = ReceiptQRParser::parse("t=20261029T183245&s=10.00&n=1").unwrap();
    let moscow = receipt.moment(&CalendarContext::moscow());
    assert_eq!(moscow.seconds(), 1_793_287_965);
    let utc = receipt.moment(&CalendarContext::utc());
    assert_eq!(utc.millis_since(moscow), 3 * 3_600 * 1_000);
    let tokyo = zone_calendar("Asia/Tokyo");
    assert_eq!(tokyo.time_of_day(receipt.moment(&tokyo)), TimeOfDay::new(18, 32));
}
