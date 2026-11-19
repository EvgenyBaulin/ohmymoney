//! Port of CoreAccounting/Accounts/AccountsMigration.swift.

use std::collections::HashMap;

use core_kit::model::{PaymentMethod, PaymentMethodKind};
use core_kit::{CurrencyCode, Uuid};

/// What the update of an older database does to its accounts, worked out before anything is
/// written: the flag of the main account, and the account of an operation that had none.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AccountsMigrationPlan {
    /// A new main account, when one is needed.
    pub created: Option<PaymentMethod>,
    /// The main account afterwards; `None` only for a database with no account and no operation.
    pub main_id: Option<Uuid>,
    /// Every other account flagged main, archived ones included, in the order they were written.
    pub clear_default: Vec<Uuid>,
    /// Where the operations without an account go; `None` when there are none.
    pub assign_unassigned_to: Option<Uuid>,
}

/// One account as the database holds it, before the update.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MigratingAccount {
    pub id: Uuid,
    pub name: String,
    pub archived: bool,
    pub is_default: bool,
    pub rowid: i64,
    /// Its money counts in the summary.
    pub in_summary: bool,
}

impl MigratingAccount {
    pub fn new(id: Uuid, name: &str, archived: bool, is_default: bool, rowid: i64) -> Self {
        MigratingAccount { id, name: name.to_string(), archived, is_default, rowid, in_summary: true }
    }
}

/// Exactly one live account is main, and every operation has an account.
pub struct AccountsMigration;

impl AccountsMigration {
    pub fn plan(
        accounts: &[MigratingAccount],
        live_operations: &HashMap<Uuid, i64>,
        unassigned: i64,
        operations: i64,
        main_account_name: &str,
        make_id: &mut dyn FnMut() -> Uuid,
    ) -> AccountsMigrationPlan {
        let live: Vec<&MigratingAccount> = accounts.iter().filter(|a| !a.archived).collect();
        let flagged: Vec<&MigratingAccount> = live.iter().copied().filter(|a| a.is_default).collect();
        let mut result = AccountsMigrationPlan::default();
        if let Some(chosen) = Self::most_used(&flagged, live_operations) {
            result.main_id = Some(chosen.id);
        } else if let Some(chosen) = (unassigned == 0).then(|| Self::most_used(&live, live_operations)).flatten() {
            result.main_id = Some(chosen.id);
        } else if unassigned > 0 || operations > 0 || !accounts.is_empty() {
            let created = PaymentMethod {
                id: make_id(),
                name: main_account_name.to_string(),
                kind: PaymentMethodKind::Account,
                currency: Some(CurrencyCode::rub()),
                is_default: true,
                ..Default::default()
            };
            result.main_id = Some(created.id);
            result.created = Some(created);
        }
        result.clear_default = Self::in_written_order(accounts.iter())
            .into_iter()
            .filter(|a| a.is_default && Some(a.id) != result.main_id)
            .map(|a| a.id)
            .collect();
        if unassigned > 0 {
            result.assign_unassigned_to = result.main_id;
        }
        result
    }

    /// The same choice on every open, without making an account; `None` when the flag is where
    /// it belongs, or when no live account exists.
    pub fn repair(accounts: &[MigratingAccount], live_operations: &HashMap<Uuid, i64>) -> Option<(Uuid, Vec<Uuid>)> {
        let live: Vec<&MigratingAccount> = accounts.iter().filter(|a| !a.archived).collect();
        let counted: Vec<&MigratingAccount> = live.iter().copied().filter(|a| a.in_summary).collect();
        let candidates = if counted.is_empty() { live } else { counted };
        let flagged: Vec<&MigratingAccount> = candidates.iter().copied().filter(|a| a.is_default).collect();
        let chosen =
            Self::most_used(&flagged, live_operations).or_else(|| Self::most_used(&candidates, live_operations))?;
        let clear: Vec<Uuid> = Self::in_written_order(accounts.iter())
            .into_iter()
            .filter(|a| a.is_default && a.id != chosen.id)
            .map(|a| a.id)
            .collect();
        if chosen.is_default && clear.is_empty() {
            return None;
        }
        Some((chosen.id, clear))
    }

    /// The account with the most live operations; of equals, the one written first.
    fn most_used<'a>(
        accounts: &[&'a MigratingAccount],
        live_operations: &HashMap<Uuid, i64>,
    ) -> Option<&'a MigratingAccount> {
        Self::in_written_order(accounts.iter().copied()).into_iter().max_by(|l, r| {
            let left = live_operations.get(&l.id).copied().unwrap_or(0);
            let right = live_operations.get(&r.id).copied().unwrap_or(0);
            left.cmp(&right).then_with(|| r.rowid.cmp(&l.rowid))
        })
    }

    fn in_written_order<'a>(accounts: impl Iterator<Item = &'a MigratingAccount>) -> Vec<&'a MigratingAccount> {
        let mut list: Vec<&MigratingAccount> = accounts.collect();
        list.sort_by_key(|a| a.rowid);
        list
    }
}
