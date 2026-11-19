//! Port of CoreAccountingTests/BankMergeTests.swift: merging accounts within a bank, and banks
//! into one another.
#![allow(non_snake_case)]

use core_accounting::accounts::account_merge::AccountMerge;
use core_accounting::banks::account_labels::AccountLabels;
use core_accounting::banks::bank_merge::{BankMerge, BankMergeIssue};
use core_kit::Uuid;
use core_kit::model::{Bank, PaymentCard, PaymentMethod, PaymentMethodKind};

fn bank(name: &str, archived: bool) -> Bank {
    Bank { name: name.into(), archived, ..Default::default() }
}

fn account(name: &str, kind: PaymentMethodKind, bank: Option<Uuid>, archived: bool) -> PaymentMethod {
    PaymentMethod { name: name.into(), kind, bank_id: bank, archived, ..Default::default() }
}

// MARK: accounts merge only within one bank

#[test]
fn accountsOfOneBankMerge() {
    let sber = bank("Сбер", false);
    let card = account("Сбер карта", PaymentMethodKind::Card, Some(sber.id), false);
    let deposit = account("Сбер вклад", PaymentMethodKind::Account, Some(sber.id), false);
    assert!(AccountMerge::can_merge(&card, &deposit));
    assert!(AccountMerge::can_merge(&deposit, &card));
}

/// Money of one bank does not land on an account of another by a merge.
#[test]
fn accountsOfTwoBanksDoNotMerge() {
    let card = account("Сбер", PaymentMethodKind::Card, Some(Uuid::new_v4()), false);
    let other = account("Т-Банк", PaymentMethodKind::Card, Some(Uuid::new_v4()), false);
    assert!(!AccountMerge::can_merge(&card, &other));
}

/// An account under no bank is a bank of its own: nothing merges with it.
#[test]
fn anAccountWithoutABankIsItsOwnBank() {
    let lone = account("Наличные", PaymentMethodKind::Cash, None, false);
    let other = account("Кошелёк", PaymentMethodKind::Cash, None, false);
    let banked = account("Сбер", PaymentMethodKind::Card, Some(Uuid::new_v4()), false);
    assert_eq!(AccountMerge::bank(&lone), lone.id);
    assert!(!AccountMerge::can_merge(&lone, &other));
    assert!(!AccountMerge::can_merge(&lone, &banked));
    assert!(!AccountMerge::can_merge(&banked, &lone));
}

#[test]
fn anAccountIsNotMergedIntoItself() {
    let a = account("Сбер", PaymentMethodKind::Card, Some(Uuid::new_v4()), false);
    assert!(!AccountMerge::can_merge(&a, &a));
}

// MARK: banks merge

#[test]
fn aBankMergeMovesEveryAccountArchivedOnesTooUnderTheKeptBank() {
    let tinkoff = bank("Тинькофф", false);
    let t_bank = bank("Т-Банк", false);
    let card = account("Тинькофф", PaymentMethodKind::Card, Some(tinkoff.id), false);
    let old = account("Тинькофф старый", PaymentMethodKind::Card, Some(tinkoff.id), true);
    let kept = account("Т-Банк", PaymentMethodKind::Card, Some(t_bank.id), false);
    let plan =
        BankMerge::plan(tinkoff.id, t_bank.id, &[tinkoff.clone(), t_bank.clone()], &[card.clone(), old.clone(), kept])
            .unwrap();
    assert_eq!(plan.merged, tinkoff);
    assert_eq!(plan.kept, t_bank, "the kept bank keeps its name");
    assert_eq!(plan.moved_accounts.iter().map(|a| a.id).collect::<Vec<_>>(), vec![card.id, old.id]);
    assert!(plan.moved_accounts.iter().all(|a| a.bank_id == Some(t_bank.id)));
    assert_eq!(plan.moved_accounts.iter().find(|a| a.id == old.id).map(|a| a.archived), Some(true));
    assert_eq!(plan.moved_accounts.first().map(|a| a.name.as_str()), Some("Тинькофф"), "an account keeps its own name");
}

#[test]
fn aBankWithNoAccountsStillMerges() {
    let empty = bank("Пустой", false);
    let kept = bank("Сбер", false);
    let plan = BankMerge::plan(empty.id, kept.id, &[empty.clone(), kept.clone()], &[]).unwrap();
    assert!(plan.moved_accounts.is_empty());
}

#[test]
fn aBankMergeIsRefusedInWords() {
    let sber = bank("Сбер", false);
    let t_bank = bank("Т-Банк", false);
    let old = bank("Старый", true);
    let banks = vec![sber.clone(), t_bank, old.clone()];
    assert_eq!(BankMerge::plan(sber.id, sber.id, &banks, &[]).err(), Some(BankMergeIssue::SameBank));
    assert_eq!(BankMerge::plan(sber.id, Uuid::new_v4(), &banks, &[]).err(), Some(BankMergeIssue::NotFound));
    assert_eq!(BankMerge::plan(old.id, sber.id, &banks, &[]).err(), Some(BankMergeIssue::Archived));
    assert_eq!(BankMerge::plan(sber.id, old.id, &banks, &[]).err(), Some(BankMergeIssue::Archived));
}

#[test]
fn theTargetsAreTheOtherLiveBanksInListOrder() {
    let sber = bank("Сбер", false);
    let alfa = bank("Альфа", false);
    let t_bank = bank("Т-Банк", false);
    let old = bank("Старый", true);
    let banks = vec![sber.clone(), t_bank.clone(), old.clone(), alfa.clone()];
    assert_eq!(BankMerge::targets(&sber, &banks).iter().map(|b| b.id).collect::<Vec<_>>(), vec![alfa.id, t_bank.id]);
    assert!(BankMerge::offered(&sber, &banks));
    assert!(!BankMerge::offered(&old, &banks), "a bank in the archive is not merged");
    assert!(!BankMerge::offered(&sber, &[sber.clone(), old]), "no other live bank");
}

/// The labels follow the merge by themselves: a bank with one account is named alone, and once a
/// second account stands under it, each account is «Банк › Счёт».
#[test]
fn theLabelsFollowAMerge() {
    let t_bank = bank("Т-Банк", false);
    let tinkoff = bank("Тинькофф", false);
    let kept = account("Т-Банк", PaymentMethodKind::Card, Some(t_bank.id), false);
    let card = PaymentCard { account_id: kept.id, name: "Т-Банк".into(), ..Default::default() };
    let moved = account("Вклад", PaymentMethodKind::Account, Some(tinkoff.id), false);
    let plan =
        BankMerge::plan(tinkoff.id, t_bank.id, &[t_bank.clone(), tinkoff.clone()], &[kept.clone(), moved.clone()])
            .unwrap();
    let before =
        AccountLabels::new(&[kept.clone(), moved.clone()], std::slice::from_ref(&card), &[t_bank.clone(), tinkoff]);
    assert_eq!(before.label_account(kept.id).as_deref(), Some("Т-Банк"));
    assert_eq!(before.label_account(moved.id).as_deref(), Some("Тинькофф"));
    let mut after_accounts = vec![kept.clone()];
    after_accounts.extend(plan.moved_accounts.iter().cloned());
    let after = AccountLabels::new(&after_accounts, &[card], &[t_bank]);
    assert_eq!(after.label_account(kept.id).as_deref(), Some("Т-Банк"));
    assert_eq!(after.label_account(moved.id).as_deref(), Some("Т-Банк › Вклад"));
}
