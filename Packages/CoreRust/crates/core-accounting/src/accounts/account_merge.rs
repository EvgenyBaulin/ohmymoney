//! Port of CoreAccounting/Accounts/AccountMerge.swift.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use core_kit::model::{AccountMergePlan, BalanceKey, PaymentMethod, Transfer};
use core_kit::{AmountE4, Instant, Uuid};

use crate::accounts::account_balances::AccountBalances;

/// One account merged into another, worked out before anything is written. A merge is no count:
/// every balance it writes is dated at a real count that already was.
pub struct AccountMerge;

impl AccountMerge {
    /// The merge of `source` into `target` at `at`, and the keys whose balance the merge dialog
    /// asks for.
    pub fn plan(
        source: &PaymentMethod,
        target: &PaymentMethod,
        transfers: &[Transfer],
        balances: &AccountBalances,
        at: Instant,
    ) -> (AccountMergePlan, Vec<BalanceKey>) {
        let mut merged = target.clone();
        let mut others: Vec<_> = target.currencies().into_iter().skip(1).collect();
        for currency in source.currencies() {
            if !target.holds(&currency) && !others.contains(&currency) {
                others.push(currency);
            }
        }
        merged.other_currencies = others;
        merged.is_default = target.is_default || source.is_default;
        merged.archived = false;

        let pair: HashSet<Uuid> = [source.id, target.id].into_iter().collect();
        let deleted: Vec<Uuid> = transfers
            .iter()
            .filter(|t| {
                !t.is_exchange()
                    && pair.contains(&t.from_account_id)
                    && pair.contains(&t.to_account_id)
                    && t.from_account_id != t.to_account_id
            })
            .map(|t| t.id)
            .collect();

        let mut source_currencies = source.currencies();
        for key in balances.keys().iter().filter(|k| k.account_id == source.id) {
            if !source_currencies.contains(&key.currency) {
                source_currencies.push(key.currency.clone());
            }
        }
        let mut currencies = merged.currencies();
        for currency in source_currencies {
            if !currencies.contains(&currency) {
                currencies.push(currency);
            }
        }

        let mut opening: BTreeMap<BalanceKey, AmountE4> = BTreeMap::new();
        let mut moments: BTreeMap<BalanceKey, Instant> = BTreeMap::new();
        let mut needs_balance: Vec<BalanceKey> = Vec::new();
        let mut source_zero: Vec<BalanceKey> = Vec::new();
        for currency in currencies {
            let into = BalanceKey::new(target.id, currency.clone());
            let from = BalanceKey::new(source.id, currency);
            let into_count = balances.latest_anchor(&into);
            let from_count = balances.latest_anchor(&from);
            if let Some((_, at)) = &from_count {
                source_zero.push(from.clone());
                moments.insert(from.clone(), *at);
            }
            match (into_count, from_count) {
                (Some((into_balance, into_at)), Some((from_balance, from_at))) => {
                    let source_then = if from_at <= into_at {
                        balances.balance(&from, into_at).unwrap_or(from_balance.actual_e4)
                    } else {
                        from_balance.actual_e4 - balances.moved(&from, into_at, from_at)
                    };
                    opening.insert(into.clone(), into_balance.actual_e4 + source_then);
                    moments.insert(into, into_at);
                }
                (Some((into_balance, into_at)), None) => {
                    if !balances.has_history(&from) {
                        continue;
                    }
                    needs_balance.push(into.clone());
                    opening.insert(into.clone(), into_balance.actual_e4);
                    moments.insert(into, into_at);
                }
                (None, Some((from_balance, from_at))) => {
                    if balances.has_history(&into) {
                        needs_balance.push(into);
                    } else {
                        opening.insert(into.clone(), from_balance.actual_e4);
                        moments.insert(into, from_at);
                    }
                }
                (None, None) => continue,
            }
        }
        source_zero.sort();
        needs_balance.sort();
        let plan = AccountMergePlan {
            source_id: source.id,
            target: merged,
            deleted_transfer_ids: deleted,
            opening,
            at,
            source_zero,
            moments,
        };
        (plan, needs_balance)
    }

    /// What the merged account holds now in each currency once `plan` is written, from the
    /// balances before it.
    pub fn balances_after(
        plan: &AccountMergePlan,
        source: Uuid,
        balances: &AccountBalances,
    ) -> BTreeMap<BalanceKey, AmountE4> {
        let mut keys: BTreeSet<BalanceKey> = plan.opening.keys().cloned().collect();
        for currency in plan.target.currencies() {
            keys.insert(BalanceKey::new(plan.target.id, currency));
        }
        let mut result = BTreeMap::new();
        for into in keys {
            let anchor = if let Some(amount) = plan.opening.get(&into) {
                (*amount, plan.moments.get(&into).copied().unwrap_or(plan.at))
            } else if let Some((count, at)) = balances.latest_anchor(&into) {
                (count.actual_e4, at)
            } else {
                continue;
            };
            let from = BalanceKey::new(source, into.currency.clone());
            let through = std::cmp::max(balances.now(), anchor.1);
            let value = anchor.0 + balances.moved(&into, anchor.1, through) + balances.moved(&from, anchor.1, through);
            result.insert(into, value);
        }
        result
    }
}
