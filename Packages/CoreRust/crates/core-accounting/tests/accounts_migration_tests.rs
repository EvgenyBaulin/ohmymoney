//! Port of CoreAccountingTests/AccountsMigrationTests.swift: the accounts of an older database
//! get exactly one live main account, and the operations without an account get one — decided
//! here, written by the storage.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::accounts::accounts_migration::{AccountsMigration, AccountsMigrationPlan, MigratingAccount};
use core_kit::model::PaymentMethodKind;
use core_kit::{CurrencyCode, Uuid};

fn account(number: u64, main: bool, archived: bool, rowid: Option<i64>, in_summary: bool) -> MigratingAccount {
    MigratingAccount {
        id: id(number),
        name: format!("Account {number}"),
        archived,
        is_default: main,
        rowid: rowid.unwrap_or(number as i64),
        in_summary,
    }
}

fn acc(number: u64) -> MigratingAccount {
    account(number, false, false, None, true)
}
fn main_acc(number: u64) -> MigratingAccount {
    account(number, true, false, None, true)
}
fn archived_acc(number: u64) -> MigratingAccount {
    account(number, false, true, None, true)
}

fn plan(
    accounts: &[MigratingAccount],
    live: &[(Uuid, i64)],
    unassigned: i64,
    operations: Option<i64>,
) -> AccountsMigrationPlan {
    let live: HashMap<Uuid, i64> = live.iter().copied().collect();
    let total = operations.unwrap_or(live.values().sum::<i64>() + unassigned);
    AccountsMigration::plan(accounts, &live, unassigned, total, "Main account", &mut || id(99))
}

fn repair(accounts: &[MigratingAccount], live: &[(Uuid, i64)]) -> Option<(Uuid, Vec<Uuid>)> {
    AccountsMigration::repair(accounts, &live.iter().copied().collect())
}

// MARK: rule 1: one live main account

#[test]
fn theOneLiveMainAccountStaysMain() {
    let result = plan(&[acc(1), main_acc(2)], &[(id(1), 40), (id(2), 3)], 0, None);
    assert_eq!(result.main_id, Some(id(2)));
    assert!(result.created.is_none());
    assert!(result.clear_default.is_empty());
    assert!(result.assign_unassigned_to.is_none());
}

/// An archived account flagged main is not main: the flag goes, and the live one keeps it.
#[test]
fn anArchivedMainAccountLosesTheFlagToTheLiveOne() {
    let result = plan(&[account(1, true, true, None, true), main_acc(2)], &[(id(1), 90)], 0, None);
    assert_eq!(result.main_id, Some(id(2)));
    assert_eq!(result.clear_default, vec![id(1)]);
}

// MARK: rule 2: several live main accounts

#[test]
fn ofSeveralMainAccountsTheMostUsedStays() {
    let result = plan(
        &[main_acc(1), main_acc(2), account(3, true, true, None, true)],
        &[(id(1), 5), (id(2), 12), (id(3), 100)],
        0,
        None,
    );
    assert_eq!(result.main_id, Some(id(2)));
    assert_eq!(result.clear_default, vec![id(1), id(3)]);
    assert!(result.created.is_none());
}

/// Used equally, the one written first stays main: the order of the rows decides, not the order
/// the list was read in.
#[test]
fn aTieGoesToTheAccountWrittenFirst() {
    let result = plan(
        &[account(1, true, false, Some(7), true), account(2, true, false, Some(3), true)],
        &[(id(1), 4), (id(2), 4)],
        0,
        None,
    );
    assert_eq!(result.main_id, Some(id(2)));
    assert_eq!(result.clear_default, vec![id(1)]);
}

// MARK: rule 3: no main account, every operation has an account

#[test]
fn withoutAMainAccountTheMostUsedLiveOneBecomesMain() {
    let result = plan(&[acc(1), acc(2), archived_acc(3)], &[(id(1), 2), (id(2), 30), (id(3), 99)], 0, None);
    assert_eq!(result.main_id, Some(id(2)));
    assert!(result.created.is_none());
    assert!(result.clear_default.is_empty());
    assert!(result.assign_unassigned_to.is_none());
}

#[test]
fn unusedAccountsGiveTheFlagToTheOneWrittenFirst() {
    let result =
        plan(&[account(1, false, false, Some(9), true), account(2, false, false, Some(4), true)], &[], 0, Some(0));
    assert_eq!(result.main_id, Some(id(2)));
}

// MARK: rule 4: a main account is made

/// With no main account, operations without one go to an account of their own — never mixed into
/// a card by guess — and every other account keeps what it had.
#[test]
fn operationsWithoutAnAccountGetANewMainAccount() {
    let result = plan(&[acc(1), acc(2)], &[(id(1), 10), (id(2), 20)], 4, None);
    let created = result.created.as_ref().unwrap();
    assert_eq!(created.id, id(99));
    assert_eq!(created.name, "Main account");
    assert_eq!(created.kind, PaymentMethodKind::Account);
    assert_eq!(created.currency, Some(CurrencyCode::rub()));
    assert!(created.is_default);
    assert!(!created.archived);
    assert_eq!(result.main_id, Some(id(99)));
    assert_eq!(result.assign_unassigned_to, Some(id(99)));
    assert!(result.clear_default.is_empty());
}

/// An archived main account cannot stay main, and there is no live account to take over.
#[test]
fn onlyArchivedAccountsGetANewMainAccount() {
    let result = plan(&[account(1, true, true, None, true)], &[(id(1), 3)], 0, None);
    assert_eq!(result.main_id, Some(id(99)));
    assert_eq!(result.created.as_ref().map(|c| c.name.as_str()), Some("Main account"));
    assert_eq!(result.clear_default, vec![id(1)]);
    assert!(result.assign_unassigned_to.is_none());
}

#[test]
fn operationsWithNoAccountAtAllGetANewMainAccount() {
    let result = plan(&[], &[], 6, None);
    assert_eq!(result.main_id, Some(id(99)));
    assert!(result.created.is_some());
    assert_eq!(result.assign_unassigned_to, Some(id(99)));
}

/// A live main account takes the operations without an account: nothing new is made.
#[test]
fn aMainAccountTakesTheOperationsWithoutOne() {
    let result = plan(&[main_acc(1), acc(2)], &[(id(2), 8)], 3, None);
    assert_eq!(result.main_id, Some(id(1)));
    assert!(result.created.is_none());
    assert_eq!(result.assign_unassigned_to, Some(id(1)));
}

// MARK: rule 5: nothing to do

#[test]
fn anEmptyDatabaseGetsNoAccount() {
    assert_eq!(plan(&[], &[], 0, Some(0)), AccountsMigrationPlan::default());
}

#[test]
fn theIdIsAskedForOnlyWhenAnAccountIsMade() {
    let mut asked = 0;
    let mut make_id = || {
        asked += 1;
        id(99)
    };
    let _ = AccountsMigration::plan(&[main_acc(1)], &HashMap::new(), 2, 2, "Main account", &mut make_id);
    assert_eq!(asked, 0);
}

// MARK: repair on open

#[test]
fn aSoundBookNeedsNoRepair() {
    let sound = [main_acc(1), acc(2)];
    assert_eq!(repair(&sound, &[(id(1), 3)]), None);
    assert_eq!(repair(&[], &[]), None);
}

#[test]
fn twoMainAccountsAreRepairedToTheMostUsed() {
    let found = repair(&[main_acc(1), main_acc(2), acc(3)], &[(id(1), 1), (id(2), 5)]);
    assert_eq!(found, Some((id(2), vec![id(1)])));
}

#[test]
fn anArchivedMainAccountIsRepairedAway() {
    let found = repair(&[main_acc(1), account(2, true, true, None, true)], &[]);
    assert_eq!(found, Some((id(1), vec![id(2)])));
}

#[test]
fn noMainAccountIsRepairedToTheMostUsedLiveOne() {
    let found = repair(&[acc(1), acc(2), account(3, true, true, None, true)], &[(id(1), 3), (id(3), 50)]);
    assert_eq!(found, Some((id(1), vec![id(3)])));
}

/// No live account: nothing is made on open — the setup of the accounts makes the first one.
#[test]
fn withoutALiveAccountTheRepairMakesNothing() {
    assert_eq!(repair(&[account(1, true, true, None, true)], &[(id(1), 2)]), None);
}

// MARK: repair: the money of the main account counts in the summary

/// No account is main, and the busiest one sits in a group kept out of the summary: the main
/// account is the busiest of those whose money counts in «Всего».
#[test]
fn theRepairChoosesAnAccountInTheSummary() {
    let found =
        repair(&[account(1, false, false, None, false), acc(2), acc(3)], &[(id(1), 300), (id(2), 100), (id(3), 20)]);
    assert_eq!(found, Some((id(2), vec![])));
}

/// A main account left in a group out of the summary hands the flag to the busiest account in the
/// summary.
#[test]
fn aMainAccountOutOfTheSummaryHandsTheFlagOn() {
    let found =
        repair(&[account(1, true, false, None, false), acc(2), acc(3)], &[(id(1), 300), (id(2), 1), (id(3), 7)]);
    assert_eq!(found, Some((id(3), vec![id(1)])));
}

/// Of two accounts flagged main, the one in the summary stays, however busy the other is.
#[test]
fn ofTwoMainAccountsTheOneInTheSummaryStays() {
    let found = repair(&[account(1, true, false, None, false), main_acc(2)], &[(id(1), 300), (id(2), 1)]);
    assert_eq!(found, Some((id(2), vec![id(1)])));
}

/// Every live account is out of the summary: none is better placed, so the flag stays where it
/// is, and with no flag the old rule chooses.
#[test]
fn withEveryAccountOutOfTheSummaryTheOldRuleHolds() {
    assert_eq!(
        repair(&[account(1, true, false, None, false), account(2, false, false, None, false)], &[(id(2), 50)]),
        None
    );
    let found = repair(&[account(1, false, false, None, false), account(2, false, false, None, false)], &[(id(2), 50)]);
    assert_eq!(found.map(|f| f.0), Some(id(2)));
}

/// An archived account in the summary is no candidate: the live one out of it keeps the flag.
#[test]
fn anArchivedAccountInTheSummaryDoesNotTakeTheFlag() {
    assert_eq!(repair(&[account(1, true, false, None, false), archived_acc(2)], &[(id(2), 50)]), None);
}
