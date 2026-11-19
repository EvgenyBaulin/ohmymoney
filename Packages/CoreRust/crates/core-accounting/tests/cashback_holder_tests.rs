//! Port of CoreAccountingTests/CashbackHolderTests.swift: whose cashback rules price an operation.
#![allow(non_snake_case)]

mod common;

use common::cashback::{CashbackFixture, Op};
use common::*;
use core_accounting::cards::cashback::{CashbackHolder, CashbackHolders};
use core_kit::Uuid;

fn holder(f: &CashbackFixture, account: Option<Uuid>, card: Option<Uuid>) -> Option<CashbackHolder> {
    CashbackHolders::holder(account, card, Some(f.sber))
}

#[test]
fn noCardNamedIsTheAccountEvenWithOneCard() {
    let f = CashbackFixture::new();
    assert_eq!(holder(&f, Some(f.sber), None), Some(CashbackHolder::Account(f.sber)));
    let bread = f.operation("09-12", &[(Some(f.home), money(60))], Some(f.sber), Op::default());
    assert_eq!(f.expected(&bread).unwrap().money.amount, m("0.3"));
}

#[test]
fn twoCardsAndNoneNamedIsTheAccount() {
    let f = CashbackFixture::new();
    assert_eq!(holder(&f, Some(f.t_bank), None), Some(CashbackHolder::Account(f.t_bank)));
    let coffee = f.operation("09-12", &[(Some(f.coffee), money(300))], Some(f.t_bank), Op::default());
    assert!(f.expected(&coffee).is_none());
}

#[test]
fn theNamedCard() {
    let f = CashbackFixture::new();
    assert_eq!(holder(&f, Some(f.t_bank), Some(f.black)), Some(CashbackHolder::Card(f.black)));
    let coffee = f.operation(
        "09-12",
        &[(Some(f.coffee), money(300))],
        Some(f.t_bank),
        Op { card: Some(f.black), ..Op::default() },
    );
    assert_eq!(f.expected(&coffee).unwrap().money.amount, money(30));
}

#[test]
fn noAccountIsTheMainAccount() {
    let f = CashbackFixture::new();
    assert_eq!(holder(&f, None, None), Some(CashbackHolder::Account(f.sber)));
    assert_eq!(CashbackHolders::holder(None, None, None), None);
}

#[test]
fn anAccountWithoutCards() {
    let f = CashbackFixture::new();
    assert_eq!(holder(&f, Some(f.cash), None), Some(CashbackHolder::Account(f.cash)));
}

#[test]
fn anArchivedCardNamedStillPrices() {
    let f = CashbackFixture::new();
    let mut archived = f.cards.clone();
    archived[1].archived = true;
    assert_eq!(holder(&f, Some(f.t_bank), Some(f.virtual_card)), Some(CashbackHolder::Card(f.virtual_card)));
    assert_eq!(
        CashbackHolders::editable_holders(f.t_bank, &archived),
        vec![CashbackHolder::Account(f.t_bank), CashbackHolder::Card(f.black)]
    );
}

#[test]
fn editableHoldersAreTheAccountThenItsLiveCards() {
    let f = CashbackFixture::new();
    assert_eq!(
        CashbackHolders::editable_holders(f.t_bank, &f.cards),
        vec![CashbackHolder::Account(f.t_bank), CashbackHolder::Card(f.black), CashbackHolder::Card(f.virtual_card)]
    );
    assert_eq!(CashbackHolders::editable_holders(f.cash, &f.cards), vec![CashbackHolder::Account(f.cash)]);
    assert_eq!(CashbackHolders::account(CashbackHolder::Card(f.virtual_card), &f.cards), Some(f.t_bank));
}
