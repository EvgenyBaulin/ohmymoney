//! Port of CoreAccountingTests/DebtTermFlagTests.swift: a payment that closes its term.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::debt_rules::{DebtRules, NewDebtEntry};
use core_kit::Uuid;
use core_kit::model::DebtEntryKind;

#[test]
fn aLineDoesNotCloseItsTermUnlessSaid() {
    let line = DebtRules::make_entry(NewDebtEntry::new(id(200), DebtEntryKind::Payment, money(4000)));
    assert!(!line.closes_term);
    let closing = DebtRules::make_entry(NewDebtEntry {
        closes_term: true,
        ..NewDebtEntry::new(id(200), DebtEntryKind::Payment, money(4000))
    });
    assert!(closing.closes_term);
    assert_eq!(closing.amount_e4, money(-4000), "the sign is the kind's, as ever");
}

#[test]
fn aPaymentHandsTheFlagToItsLine() {
    let debt = existing_debt(id(200), Some(id(7)));
    let plain = DebtRules::payment(&debt, money(4000), None, Some(id(1)), None, None, false, Uuid::new_v4()).unwrap();
    assert!(!plain.entry.closes_term);
    let closing = DebtRules::payment(&debt, money(4000), None, Some(id(1)), None, None, true, Uuid::new_v4()).unwrap();
    assert!(closing.entry.closes_term);
    assert_eq!(closing.entry.kind, DebtEntryKind::Payment);
    assert!(closing.is_expense(), "the flag changes nothing about what the payment is");
}

/// Only money paid toward a due can say the due is closed: a line of any other kind never
/// carries the flag, whatever was asked.
#[test]
fn onlyAPaymentCanCloseATerm() {
    for kind in DebtEntryKind::ALL.iter().copied().filter(|k| *k != DebtEntryKind::Payment) {
        let line =
            DebtRules::make_entry(NewDebtEntry { closes_term: true, ..NewDebtEntry::new(id(200), kind, money(1000)) });
        assert!(!line.closes_term, "{kind:?}");
    }
}

/// «Уже списано до сверки» pays the rest of the due, not the whole monthly payment again, and the
/// line says the due is closed.
#[test]
fn aDueTakenBeforeACountPaysWhatWasLeftOfIt() {
    let mut debt = existing_debt(id(200), Some(id(7)));
    debt.monthly_payment_e4 = Some(money(8000));
    let settle = |balance, owed| DebtRules::settled_by_count(&debt, day("2026-09-05"), balance, owed, Uuid::new_v4());
    let whole = settle(money(50000), None).unwrap();
    assert_eq!(whole.amount_e4, money(-8000));
    let rest = settle(money(50000), Some(money(4000))).unwrap();
    assert_eq!(rest.amount_e4, money(-4000));
    assert!(rest.closes_term, "what is left of the due is paid, so the due is closed");
    assert!(whole.closes_term);
    // Never more than is left on the debt, never more than the monthly payment.
    let small = settle(money(1500), Some(money(4000))).unwrap();
    assert_eq!(small.amount_e4, money(-1500));
    let big = settle(money(50000), Some(money(20000))).unwrap();
    assert_eq!(big.amount_e4, money(-8000));
}
