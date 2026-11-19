//! Port of CoreAccounting/Banks/BanksMigration.swift.

use std::collections::{HashMap, HashSet};

use core_kit::Uuid;
use core_kit::kit::name_key::NameKey;
use core_kit::kit::text;
use core_kit::model::Bank;

use crate::accounts::reconcile_difference_ids::MaskedId;

/// An account as the update reads it, before any bank exists.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MigratingBankAccount {
    pub id: Uuid,
    pub name: String,
    pub archived: bool,
    pub has_bank: bool,
}

/// One account's bank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BankAssignment {
    pub account: Uuid,
    pub bank: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct BanksMigrationPlan {
    pub banks: Vec<Bank>,
    pub assignments: Vec<BankAssignment>,
    /// Accounts whose name is empty once trimmed.
    pub skipped: i64,
}

/// A bank for every account an older build left.
pub struct BanksMigration;

impl BanksMigration {
    pub const ID_MASK: &'static [u8; 16] = b"bankbankbankbank";

    pub fn bank_id(account: Uuid) -> Uuid {
        MaskedId::xor(account, Self::ID_MASK)
    }

    pub fn plan(accounts: &[MigratingBankAccount], existing: &[Bank]) -> BanksMigrationPlan {
        let mut plan = BanksMigrationPlan::default();
        let mut bank_by_name: HashMap<String, Uuid> = HashMap::new();
        let taken: HashSet<Uuid> = existing.iter().map(|b| b.id).collect();
        for bank in existing.iter().filter(|b| !b.archived) {
            let key = NameKey::fold(&bank.name);
            if !key.is_empty() {
                bank_by_name.entry(key).or_insert(bank.id);
            }
        }
        let mut seen: HashSet<Uuid> = HashSet::new();
        let ordered = accounts.iter().filter(|a| !a.archived).chain(accounts.iter().filter(|a| a.archived));
        for account in ordered.filter(|a| !a.has_bank) {
            if !seen.insert(account.id) {
                continue;
            }
            let name = text::trimmed(&account.name);
            let key = NameKey::fold(name);
            if key.is_empty() {
                plan.skipped += 1;
                continue;
            }
            let bank_id = if let Some(known) = bank_by_name.get(&key) {
                *known
            } else {
                let derived = Self::bank_id(account.id);
                let id = if taken.contains(&derived) { Uuid::new_v4() } else { derived };
                bank_by_name.insert(key, id);
                plan.banks.push(Bank { id, name: name.to_string(), ..Default::default() });
                id
            };
            plan.assignments.push(BankAssignment { account: account.id, bank: bank_id });
        }
        plan
    }
}
