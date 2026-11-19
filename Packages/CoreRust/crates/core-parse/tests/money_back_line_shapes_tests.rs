//! Возврат денег: как ещё его пишут.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::model::TransactionKind;
use core_kit::{CurrencyCode, DateOnly};

#[test]
fn thePersonBeforeTheAmount() {
    let result = parse("возврат денег от Ани 1700");
    assert_eq!(result.kind, TransactionKind::Reimbursement);
    assert_eq!(result.amount, Some(dec("1700")));
    assert_eq!(result.person_id, Some(anya()));
    assert!(result.note.is_empty());
}

#[test]
fn anAmountGroupedBySpace() {
    let result = parse("возврат денег 1 700 от Ани");
    assert_eq!(result.amount, Some(dec("1700")));
    assert_eq!(result.person_id, Some(anya()));
}

#[test]
fn anAmountWithKopecks() {
    let result = parse("возврат денег 1,700.50 от Ани");
    assert_eq!(result.amount, Some(dec("1700.5")));
    assert_eq!(result.person_id, Some(anya()));
}

#[test]
fn aLoneCommaWithThreeDigitsGroupsThousands() {
    assert_eq!(parse("возврат денег 1,500 от Ани").amount, Some(dec("1500")));
    assert_eq!(parse("возврат денег 1,5 от Ани").amount, Some(dec("1.5")));
}

#[test]
fn dollars() {
    for line in ["возврат денег 20$ от Ани", "возврат денег 20 usd от Ани", "money back 20 USD from Anya"]
    {
        let result = parse(line);
        assert_eq!(result.kind, TransactionKind::Reimbursement, "{line}");
        assert_eq!(result.currency, Some(CurrencyCode::usd()), "{line}");
        assert_eq!(result.amount, Some(dec("20")), "{line}");
        assert_eq!(result.person_id, Some(anya()), "{line}");
    }
}

#[test]
fn aDay() {
    let result = parse("возврат денег 1700 от Ани вчера");
    assert_eq!(result.person_id, Some(anya()));
    assert_eq!(result.date, Some(DateOnly::new(2026, 9, 17)));
    assert!(result.note.is_empty());
}

#[test]
fn anAccountByItsOtherName() {
    let result = parse("возврат денег 1700 от Ани наличные");
    assert_eq!(result.person_id, Some(anya()));
    assert_eq!(result.payment_method_id, Some(cash()));
    assert!(result.note.is_empty());
}

#[test]
fn aPersonByTheirOtherName() {
    assert_eq!(parse("возврат денег 1700 от Anya").person_id, Some(anya()));
}

#[test]
fn aNameOfTwoWords() {
    assert_eq!(parse("возврат денег 1700 от Анна Петрова").person_id, Some(anna_petrova()));
}

#[test]
fn aDeclinedNameOfTwoWords() {
    let result = parse("возврат денег 1700 от Анны Петровой");
    assert_eq!(result.kind, TransactionKind::Reimbursement);
    assert_eq!(result.amount, Some(dec("1700")));
    assert_eq!(result.person_id, Some(anna_petrova()));
    assert!(result.note.is_empty());
}

#[test]
fn aPurchaseRefundKeepsFromInItsNote() {
    let result = parse("возврат 1700 от Ани");
    assert_eq!(result.kind, TransactionKind::Refund);
    assert_eq!(result.person_id, None);
    assert!(result.note.contains("от Ани"));
}
