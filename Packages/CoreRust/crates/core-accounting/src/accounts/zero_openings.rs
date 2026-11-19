//! Port of CoreAccounting/Accounts/ZeroOpenings.swift.

use std::collections::{HashMap, HashSet};

use core_kit::model::{BalanceKey, ReconciledBalance, Reconciliation, ReconciliationKind};
use core_kit::{AmountE4, Uuid};

use crate::accounts::account_balances::AccountBalances;

/// The one rule of «not counted yet»: a row of an `opening` without an origin that counted zero
/// is no count; a key with only such rows before a count has not been counted before it.
pub struct ZeroOpenings;

impl ZeroOpenings {
    pub fn is_pre_one_two_zero(balance: &ReconciledBalance, reconciliation: &Reconciliation) -> bool {
        reconciliation.kind == ReconciliationKind::Opening
            && reconciliation.origin.is_none()
            && balance.actual_e4 == AmountE4::ZERO
    }

    /// Whether every anchor of `key` before the count `count_id` is such a row — and there is at
    /// least one. With `None`, every anchor of the key.
    pub fn rests(
        key: &BalanceKey,
        count_id: Option<Uuid>,
        balances: &AccountBalances,
        reconciliations: &HashMap<Uuid, Reconciliation>,
    ) -> bool {
        let anchors: Vec<ReconciledBalance> = balances.anchors(key).into_iter().map(|(b, _)| b).collect();
        let earlier: &[ReconciledBalance] = match count_id {
            Some(count_id) => {
                let Some(index) = anchors.iter().position(|a| a.id == count_id) else { return false };
                &anchors[..index]
            }
            None => &anchors,
        };
        if earlier.is_empty() {
            return false;
        }
        earlier.iter().all(|balance| {
            reconciliations.get(&balance.reconciliation_id).is_some_and(|r| Self::is_pre_one_two_zero(balance, r))
        })
    }

    /// The compared counts of a sheet of accounts whose key rests only on such rows, less those
    /// the owner already called a real difference.
    pub fn frozen_counts(
        balances: &AccountBalances,
        reconciliations: &[Reconciliation],
        kept: &HashSet<Uuid>,
    ) -> HashSet<Uuid> {
        let mut by_id: HashMap<Uuid, Reconciliation> = HashMap::new();
        for r in reconciliations {
            by_id.entry(r.id).or_insert_with(|| r.clone());
        }
        let mut frozen = HashSet::new();
        for key in balances.keys() {
            for (balance, _) in balances.anchors(key) {
                if balance.expected_e4.is_none()
                    || kept.contains(&balance.id)
                    || by_id.get(&balance.reconciliation_id).map(|r| r.kind) != Some(ReconciliationKind::Accounts)
                    || !Self::rests(key, Some(balance.id), balances, &by_id)
                {
                    continue;
                }
                frozen.insert(balance.id);
            }
        }
        frozen
    }
}
