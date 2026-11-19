//! Port of CoreSampleTests/SampleBanksTests.swift: a sample is the books of the app — every
//! account sits under a bank, as it does after the update. The banks draw nothing from the random
//! sources, so the sequences the other tests pin stay as they are.
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeSet, HashMap};

use common::{FEATURE_SEED, accounts_layered, every_feature, history};
use core_kit::kit::name_key::NameKey;

#[test]
fn everyAccountOfASampleHasABankOfItsName() {
    let set = accounts_layered("en").assigning_banks();
    assert!(!set.banks.is_empty());
    let banks: HashMap<_, _> = set.banks.iter().map(|b| (b.id, b)).collect();
    for account in &set.payment_methods {
        let bank = account.bank_id.and_then(|id| banks.get(&id));
        assert!(bank.is_some(), "{} has no bank", account.name);
        assert_eq!(bank.map(|b| b.name.as_str()), Some(account.name.as_str()));
    }
    assert_eq!(set.banks.iter().map(|b| NameKey::fold(&b.name)).collect::<BTreeSet<_>>().len(), set.banks.len());
    assert!(set.banks.iter().all(|b| !b.archived));
}

#[test]
fn theHistoryAloneIsFiledToo() {
    let history = history(FEATURE_SEED, "en").assigning_accounts().assigning_banks();
    assert!(history.payment_methods.iter().all(|m| m.bank_id.is_some()));
    assert_eq!(history.banks.len(), history.payment_methods.len());
}

#[test]
fn filingTwiceChangesNothingMore() {
    let once = accounts_layered("en").assigning_banks();
    assert_eq!(once.assigning_banks().banks, once.banks);
    assert_eq!(once.assigning_banks().payment_methods, once.payment_methods);
}

/// Nothing the other digests pin moves: banks are derived from the accounts, not drawn.
#[test]
fn theBanksMoveNoDrawnRow() {
    let before = accounts_layered("en");
    let after = before.assigning_banks();
    assert_eq!(after.entries, before.entries);
    assert_eq!(after.transfers, before.transfers);
    assert_eq!(after.reconciled_balances, before.reconciled_balances);
    assert_eq!(
        after.payment_methods.iter().map(|m| m.id).collect::<Vec<_>>(),
        before.payment_methods.iter().map(|m| m.id).collect::<Vec<_>>()
    );
    assert_eq!(
        after.payment_methods.iter().map(|m| m.name.clone()).collect::<Vec<_>>(),
        before.payment_methods.iter().map(|m| m.name.clone()).collect::<Vec<_>>()
    );
}

#[test]
fn theLayersCarryTheirBanksToo() {
    let set = every_feature("en", None, false).assigning_banks();
    assert!(set.payment_methods.iter().all(|m| m.bank_id.is_some()));
    assert!(set.cards.iter().all(|card| set.payment_methods.iter().any(|m| m.id == card.account_id)));
}
