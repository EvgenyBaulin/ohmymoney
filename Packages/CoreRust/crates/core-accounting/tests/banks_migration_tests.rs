//! Port of CoreAccountingTests/BanksMigrationTests.swift: the banks the update makes.
#![allow(non_snake_case)]

use std::collections::HashMap;

use core_accounting::banks::banks_migration::{BankAssignment, BanksMigration, MigratingBankAccount};
use core_kit::Uuid;
use core_kit::model::Bank;

fn account(name: &str, archived: bool, has_bank: bool) -> MigratingBankAccount {
    MigratingBankAccount { id: Uuid::new_v4(), name: name.into(), archived, has_bank }
}

fn plain(name: &str) -> MigratingBankAccount {
    account(name, false, false)
}

fn by_account(assignments: &[BankAssignment]) -> HashMap<Uuid, Uuid> {
    assignments.iter().map(|a| (a.account, a.bank)).collect()
}

#[test]
fn everyAccountGetsABankOfItsOwnName() {
    let sber = plain("Сбер");
    let cash = plain("Наличные");
    let plan = BanksMigration::plan(&[sber.clone(), cash.clone()], &[]);
    assert_eq!(
        plan.banks.iter().map(|b| b.name.clone()).collect::<Vec<_>>(),
        vec!["Сбер".to_string(), "Наличные".to_string()]
    );
    assert_eq!(plan.skipped, 0);
    let map = by_account(&plan.assignments);
    assert_eq!(map[&sber.id], plan.banks[0].id);
    assert_eq!(map[&cash.id], plan.banks[1].id);
    assert!(plan.banks.iter().all(|b| !b.archived && b.sort == 0));
}

/// The same on every run and every retry, and never the account's own id.
#[test]
fn theIdOfABankIsTheAccountsIdMasked() {
    let sber = plain("Сбер");
    let first = BanksMigration::plan(std::slice::from_ref(&sber), &[]);
    let again = BanksMigration::plan(std::slice::from_ref(&sber), &[]);
    assert_eq!(first, again);
    assert_eq!(first.banks[0].id, BanksMigration::bank_id(sber.id));
    assert_ne!(first.banks[0].id, sber.id);
    // XOR with the same mask twice is the account's id again: the mask is what makes the id.
    assert_eq!(BanksMigration::bank_id(BanksMigration::bank_id(sber.id)), sber.id);
}

#[test]
fn theNameIsTrimmed() {
    let plan = BanksMigration::plan(&[plain("  Т-Банк \n")], &[]);
    assert_eq!(plan.banks.iter().map(|b| b.name.clone()).collect::<Vec<_>>(), vec!["Т-Банк".to_string()]);
}

/// Accounts called alike — by the rule the entry line reads names — are one bank.
#[test]
fn accountsOfTheSameNameShareOneBank() {
    let live = plain("Сбер");
    let old = account("сбер", true, false);
    let elka = plain("Ёлка");
    let spruce = account("елка", true, false);
    let plan = BanksMigration::plan(&[live.clone(), old.clone(), elka.clone(), spruce.clone()], &[]);
    assert_eq!(
        plan.banks.iter().map(|b| b.name.clone()).collect::<Vec<_>>(),
        vec!["Сбер".to_string(), "Ёлка".to_string()]
    );
    let map = by_account(&plan.assignments);
    assert_eq!(map[&live.id], map[&old.id]);
    assert_eq!(map[&elka.id], map[&spruce.id]);
    assert_ne!(map[&live.id], map[&elka.id]);
}

/// The live account names the bank, whatever order the accounts were written in.
#[test]
fn aLiveAccountDecidesTheBankItSharesWithAnArchivedOne() {
    let old = account("сбер", true, false);
    let live = plain("Сбер");
    let plan = BanksMigration::plan(&[old, live.clone()], &[]);
    assert_eq!(plan.banks.len(), 1);
    assert_eq!(plan.banks[0].name, "Сбер");
    assert_eq!(plan.banks[0].id, BanksMigration::bank_id(live.id));
    assert_eq!(plan.assignments.len(), 2);
}

#[test]
fn anArchivedAccountGetsALiveBank() {
    let plan = BanksMigration::plan(&[account("Наличные", true, false)], &[]);
    assert_eq!(plan.banks.len(), 1);
    assert!(!plan.banks[0].archived);
}

#[test]
fn anAccountWithABlankNameGetsNoBank() {
    let blank = plain("  ");
    let sber = plain("Сбер");
    let plan = BanksMigration::plan(&[blank, sber.clone()], &[]);
    assert_eq!(plan.banks.iter().map(|b| b.name.clone()).collect::<Vec<_>>(), vec!["Сбер".to_string()]);
    assert_eq!(plan.assignments.iter().map(|a| a.account).collect::<Vec<_>>(), vec![sber.id]);
    assert_eq!(plan.skipped, 1);
}

#[test]
fn anAccountThatHasABankIsLeftAlone() {
    let filed = account("Сбер", false, true);
    let loose = plain("ВТБ");
    let plan = BanksMigration::plan(&[filed, loose.clone()], &[]);
    assert_eq!(plan.banks.iter().map(|b| b.name.clone()).collect::<Vec<_>>(), vec!["ВТБ".to_string()]);
    assert_eq!(plan.assignments.iter().map(|a| a.account).collect::<Vec<_>>(), vec![loose.id]);
    assert_eq!(plan.skipped, 0);
}

#[test]
fn nothingIsPlannedWhenEveryAccountHasABank() {
    let plan = BanksMigration::plan(&[account("Сбер", false, true)], &[]);
    assert!(plan.banks.is_empty());
    assert!(plan.assignments.is_empty());
    assert_eq!(BanksMigration::plan(&[], &[]), plan);
}

/// An account filed later — a hand edit left it without a bank — joins the live bank of its name
/// that is there already, instead of making a second bank of the same name.
#[test]
fn anAccountJoinsALiveBankOfItsNameThatIsThereAlready() {
    let sber = Bank { name: "Сбер".into(), ..Default::default() };
    let loose = plain("сбер");
    let plan = BanksMigration::plan(std::slice::from_ref(&loose), std::slice::from_ref(&sber));
    assert!(plan.banks.is_empty());
    assert_eq!(plan.assignments, vec![BankAssignment { account: loose.id, bank: sber.id }]);
}

/// A bank in the archive keeps its name for itself: a new account of that name makes a bank.
#[test]
fn anArchivedBankIsNotJoined() {
    let old = Bank { name: "Сбер".into(), archived: true, ..Default::default() };
    let loose = plain("Сбер");
    let plan = BanksMigration::plan(std::slice::from_ref(&loose), std::slice::from_ref(&old));
    assert_eq!(plan.banks.len(), 1);
    assert_ne!(plan.banks[0].id, old.id);
    assert_eq!(plan.assignments, vec![BankAssignment { account: loose.id, bank: plan.banks[0].id }]);
}

/// The bank an earlier filing made for the account is there under another name, archived or not:
/// the new bank does not take its id.
#[test]
fn aTakenIdIsNotGivenAgain() {
    let loose = plain("Сбер");
    for archived in [false, true] {
        let renamed =
            Bank {
                id: BanksMigration::bank_id(loose.id), name: "Сбербанк".into(), archived, ..Default::default()
            };
        let plan = BanksMigration::plan(std::slice::from_ref(&loose), std::slice::from_ref(&renamed));
        assert_eq!(plan.banks.len(), 1);
        assert_ne!(plan.banks[0].id, renamed.id);
        assert_eq!(plan.banks[0].name, "Сбер");
        assert_eq!(plan.assignments, vec![BankAssignment { account: loose.id, bank: plan.banks[0].id }]);
    }
}

#[test]
fn anIdGivenTwiceGetsOneBank() {
    let id = Uuid::new_v4();
    let plan = BanksMigration::plan(
        &[
            MigratingBankAccount { id, name: "Сбер".into(), archived: false, has_bank: false },
            MigratingBankAccount { id, name: "Сбер".into(), archived: false, has_bank: false },
        ],
        &[],
    );
    assert_eq!(plan.banks.len(), 1);
    assert_eq!(plan.assignments.len(), 1);
}
