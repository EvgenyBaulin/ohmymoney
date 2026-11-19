//! Port of CoreAccountingTests/CreditMinimumRulesTests.swift: credit statement minimum input.
#![allow(non_snake_case)]

use core_accounting::credit_cards::credit_minimum_rules::{CreditMinimumChange, CreditMinimumRules};
use core_kit::model::CreditStatementOverride;
use core_kit::{AmountE4, DateOnly, Uuid};

#[test]
fn replacementKeepsOtherAccountsAndStatements() {
    let account = Uuid::new_v4();
    let other = Uuid::new_v4();
    let close = DateOnly::from_iso("2026-11-05").unwrap();
    let due = DateOnly::from_iso("2026-11-30").unwrap();
    let first = CreditStatementOverride {
        account_id: account,
        closes_on: close,
        minimum_e4: AmountE4::whole(2400),
        due,
        ..Default::default()
    };
    let second = CreditStatementOverride {
        account_id: other,
        closes_on: close,
        minimum_e4: AmountE4::whole(1200),
        due,
        ..Default::default()
    };
    let existing = vec![first.clone(), second];
    let mut edited = CreditStatementOverride { id: Uuid::new_v4(), minimum_e4: AmountE4::whole(3000), ..first.clone() };
    let change = CreditMinimumRules::saving(Some(&edited), account, close, &existing).unwrap();
    assert_eq!(change.delete_id, None);
    assert_eq!(
        change.upsert.as_ref().map(|u| u.id),
        Some(first.id),
        "the pair stays one row: the typed row is written over"
    );
    assert_eq!(change.upsert.as_ref().map(|u| u.minimum_e4), Some(AmountE4::whole(3000)));
    let removed = CreditMinimumRules::saving(None, account, close, &existing).unwrap();
    assert_eq!(removed, CreditMinimumChange { upsert: None, delete_id: Some(first.id) });
    let nothing =
        CreditMinimumRules::saving(None, account, DateOnly::from_iso("2026-12-05").unwrap(), &existing).unwrap();
    assert_eq!(nothing, CreditMinimumChange { upsert: None, delete_id: None });
    edited.minimum_e4 = AmountE4::whole(-1);
    assert!(CreditMinimumRules::saving(Some(&edited), account, close, &existing).is_err());
    edited.minimum_e4 = AmountE4::ZERO;
    edited.due = close;
    assert!(CreditMinimumRules::saving(Some(&edited), account, close, &existing).is_err());
}
