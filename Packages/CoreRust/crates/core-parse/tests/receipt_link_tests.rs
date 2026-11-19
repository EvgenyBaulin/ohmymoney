//! Ссылки ОФД на чек.
#![allow(non_snake_case)]

use core_kit::AmountE4;
use core_kit::model::ReceiptNumbers;
use core_parse::receipt::{ReceiptLinkParser, ReceiptLinkReading, ReceiptOperation, ReceiptQR, ReceiptQRParser};

const FULL: &str = "https://check.example/rec?t=20260115T1030&s=150.00&fn=9999078900001111&i=42&fp=123456789&n=1";

fn receipt(text: &str) -> Option<ReceiptQR> {
    match ReceiptLinkParser::read(text) {
        Some(ReceiptLinkReading::Receipt(receipt)) => Some(receipt),
        _ => None,
    }
}

fn key_only(text: &str) -> Option<ReceiptNumbers> {
    match ReceiptLinkParser::read(text) {
        Some(ReceiptLinkReading::KeyOnly(numbers)) => Some(numbers),
        _ => None,
    }
}

#[test]
fn aLinkWithAllTheParametersIsTheReceipt() {
    let read = receipt(FULL).unwrap();
    assert_eq!(read.amount_e4, AmountE4::new(1_500_000));
    let numbers = read.numbers().unwrap();
    assert_eq!(numbers.fiscal_drive, "9999078900001111");
    assert_eq!(numbers.document_number, "42");
    assert_eq!(numbers.fiscal_sign.as_deref(), Some("123456789"));
}

#[test]
fn theLinkInsideAMessageIsFound() {
    let text = format!("Ваш чек от 15.01: {FULL}. Спасибо за покупку!");
    assert_eq!(receipt(&text).map(|r| r.amount_e4), Some(AmountE4::new(1_500_000)));
    assert!(receipt(&format!("<{FULL}>")).is_some());
    assert!(receipt(&format!("({FULL})")).is_some());
}

#[test]
fn escapedAmpersandsAreRead() {
    let escaped = FULL.replace('&', "&amp;");
    assert_eq!(receipt(&escaped).and_then(|r| r.numbers()).map(|n| n.document_number).as_deref(), Some("42"));
}

#[test]
fn aQueryAfterTheHashIsRead() {
    let link =
        "https://consumer.example/#/receipt?fn=9999078900001111&i=42&fp=123456789&t=20260115T103015&s=150.00&n=1";
    assert_eq!(receipt(link).and_then(|r| r.second), Some(15));
}

#[test]
fn aFragmentStuckToTheLastValueIsDropped() {
    assert_eq!(receipt(&format!("{FULL}#top")).map(|r| r.operation), Some(ReceiptOperation::Sale));
}

#[test]
fn aLinkWithOnlyTheNumbersIsAKey() {
    let numbers = key_only("https://lk.example/web/noauth/cheque?fn=9999078900001111&fp=123456789&i=42").unwrap();
    assert_eq!(numbers.fiscal_drive, "9999078900001111");
    assert_eq!(numbers.document_number, "42");
    assert_eq!(numbers.fiscal_sign.as_deref(), Some("123456789"));
    assert_eq!(ReceiptLinkParser::read("https://lk.example/cheque?fn=9999078900001111&fp=1"), None);
}

#[test]
fn theDriveDocumentAndSignInThePathAreAKey() {
    let numbers = key_only("https://check.example/rec/9999078900001111/42/123456789").unwrap();
    assert_eq!(numbers.document_number, "42");
    assert_eq!(numbers.fiscal_sign.as_deref(), Some("123456789"));
    assert_eq!(ReceiptLinkParser::read("https://shop.example/item/123/42/7"), None);
}

#[test]
fn theKeyOfALinkMatchesTheSameReceiptFromItsCode() {
    let from_link = key_only("https://x.example/c?fn=9999078900001111&i=0042&fp=0123456789").unwrap();
    let from_code =
        ReceiptQRParser::parse("t=20260115T1030&s=150.00&fn=9999078900001111&i=42&fp=123456789&n=1").unwrap();
    assert!(from_link.is_same_receipt(&from_code.numbers().unwrap()));
}

#[test]
fn otherLinksAreNotReceipts() {
    for text in [
        "https://x5l.example/loyalty",
        "https://tips.example/guest/abc?receiptSum=100",
        "https://tracker.example/?utm_source=mail&i=42",
        "just words",
        "",
    ] {
        assert_eq!(ReceiptLinkParser::read(text), None, "{text}");
    }
}

#[test]
fn aBareNumbersTextWithoutALinkIsNotAKey() {
    assert_eq!(ReceiptLinkParser::read("fn=9999078900001111&i=42&fp=1"), None);
    assert!(receipt("t=20260115T1030&s=150.00&fn=1&i=2&fp=3&n=1").is_some());
}

#[test]
fn aSignButNoDocumentIsNoKey() {
    assert_eq!(ReceiptLinkParser::read("https://x.example/c?fn=9999078900001111&fp=1"), None);
}
