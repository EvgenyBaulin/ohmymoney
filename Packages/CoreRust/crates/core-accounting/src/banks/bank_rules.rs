//! Port of CoreAccounting/Banks/BankRules.swift.

use std::cmp::Ordering;

use core_kit::kit::name_key::NameKey;
use core_kit::kit::text;
use core_kit::model::{Bank, PaymentCard, PaymentMethod, PaymentMethodKind};
use core_kit::{CurrencyCode, Uuid};

use crate::accounts::account_rules::AccountRules;
use crate::cards::card_rules::CardRules;
use crate::collation::compare_case_insensitive;

/// What is wrong with a bank about to be saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BankIssue {
    EmptyName,
    NameTaken(Uuid),
}

/// What a new bank starts with: the bank, its first account and the card of that account.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BankKit {
    pub bank: Bank,
    pub account: PaymentMethod,
    pub card: Option<PaymentCard>,
}

/// The bank a new account goes under.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BankChoice {
    pub bank: Bank,
    pub is_new: bool,
}

/// The rules of the banks that do not need the database.
pub struct BankRules;

impl BankRules {
    pub fn validate(bank: &Bank, others: &[Bank]) -> Vec<BankIssue> {
        let mut issues = Vec::new();
        let name = NameKey::fold(&bank.name);
        if name.is_empty() {
            issues.push(BankIssue::EmptyName);
        }
        if bank.archived || name.is_empty() {
            return issues;
        }
        if let Some(rival) = others.iter().find(|b| b.id != bank.id && !b.archived && NameKey::fold(&b.name) == name) {
            issues.push(BankIssue::NameTaken(rival.id));
        }
        issues
    }

    pub fn live<'a>(name: &str, banks: &'a [Bank]) -> Option<&'a Bank> {
        let folded = NameKey::fold(name);
        if folded.is_empty() {
            return None;
        }
        banks.iter().find(|b| !b.archived && NameKey::fold(&b.name) == folded)
    }

    /// The live banks in the order of the lists.
    pub fn ordered(banks: &[Bank]) -> Vec<Bank> {
        let mut list: Vec<Bank> = banks.iter().filter(|b| !b.archived).cloned().collect();
        list.sort_by(Self::order);
        list
    }

    pub fn order(left: &Bank, right: &Bank) -> Ordering {
        left.sort
            .cmp(&right.sort)
            .then_with(|| compare_case_insensitive(&left.name, &right.name))
            .then_with(|| left.id.cmp(&right.id))
    }

    pub fn precedes(left: &Bank, right: &Bank) -> bool {
        Self::order(left, right) == Ordering::Less
    }

    pub fn sort_for_new_bank(banks: &[Bank]) -> i64 {
        let highest = banks.iter().map(|b| b.sort).max().unwrap_or(0);
        if highest > 0 { highest + 1 } else { 0 }
    }

    pub fn accounts(bank: Uuid, accounts: &[PaymentMethod]) -> Vec<PaymentMethod> {
        accounts.iter().filter(|a| a.bank_id == Some(bank)).cloned().collect()
    }

    pub fn can_be_archived(bank: Uuid, accounts: &[PaymentMethod]) -> bool {
        !accounts.iter().any(|a| a.bank_id == Some(bank) && !a.archived)
    }

    pub fn can_be_deleted(bank: Uuid, accounts: &[PaymentMethod]) -> bool {
        !accounts.iter().any(|a| a.bank_id == Some(bank))
    }

    fn live_banks(banks: &[Bank]) -> Vec<Bank> {
        banks.iter().filter(|b| !b.archived).cloned().collect()
    }

    /// What a bank starts with: the bank, an account called like it and the card of that account.
    pub fn starting_kit(
        name: &str,
        kind: PaymentMethodKind,
        currency: Option<CurrencyCode>,
        accounts: &[PaymentMethod],
        banks: &[Bank],
    ) -> BankKit {
        let name = text::trimmed(name);
        let live_accounts: Vec<PaymentMethod> = accounts.iter().filter(|a| !a.archived).cloned().collect();
        let bank = Bank {
            name: name.to_string(),
            sort: Self::sort_for_new_bank(&Self::live_banks(banks)),
            ..Default::default()
        };
        let account = PaymentMethod {
            name: name.to_string(),
            kind,
            currency,
            is_default: live_accounts.is_empty(),
            sort: AccountRules::sort_for_new_account(&live_accounts),
            bank_id: Some(bank.id),
            ..Default::default()
        };
        let card = CardRules::starting_card(&account, None, core_kit::Uuid::new_v4());
        BankKit { bank, account, card }
    }

    /// The bank a new account called `name` goes under when the owner chose none.
    pub fn bank_for_new_account(name: &str, banks: &[Bank]) -> BankChoice {
        if let Some(existing) = Self::live(name, banks) {
            return BankChoice { bank: existing.clone(), is_new: false };
        }
        BankChoice {
            bank: Bank {
                name: text::trimmed(name).to_string(),
                sort: Self::sort_for_new_bank(&Self::live_banks(banks)),
                ..Default::default()
            },
            is_new: true,
        }
    }
}
