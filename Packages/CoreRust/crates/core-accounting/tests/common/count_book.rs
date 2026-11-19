//! `CountBook` and `liveCountsTree` of `LiveCountsPropertyTests.swift`: a small book of
//! operations and counts that follows the books the way the app does.
#![allow(dead_code)]

use std::collections::{HashMap, HashSet};

use core_accounting::accounts::account_balances::AccountBalances;
use core_accounting::accounts::live_counts::{
    CountRate, CountSettlement, CountState, LiveCounts, OperationChange, ReconcileCategories,
};
use core_accounting::accounts::zero_openings::ZeroOpenings;
use core_accounting::category_tree::CategoryTree;
use core_accounting::operation_link::OperationLink;
use core_kit::model::{
    BalanceKey, CategoryKind, PaymentMethod, Quality, ReconciledBalance, Reconciliation, ReconciliationKind,
    ReconciliationOrigin, TransactionEntry, Transfer,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Decimal, Instant, Uuid};

use super::{category, id};

pub fn live_counts_tree() -> CategoryTree {
    CategoryTree::new(&[
        category(id(110), None, CategoryKind::Expense, "Groceries", Some(Quality::Neutral), None),
        category(id(119), None, CategoryKind::Income, "Salary", None, None),
        category(id(900), None, CategoryKind::Expense, "Reconciliation", Some(Quality::Neutral), None),
        category(id(901), None, CategoryKind::Income, "Reconciliation", None, None),
    ])
}

#[derive(Clone)]
pub struct CountBook {
    pub accounts: Vec<PaymentMethod>,
    pub entries: Vec<TransactionEntry>,
    pub transfers: Vec<Transfer>,
    pub reconciliations: Vec<Reconciliation>,
    pub balances: Vec<ReconciledBalance>,
    pub kept: HashSet<Uuid>,
    pub rates: HashMap<CurrencyCode, Decimal>,
    pub tree: CategoryTree,
    pub categories: ReconcileCategories,
    pub calendar: CalendarContext,
}

pub struct Count {
    pub kind: ReconciliationKind,
    pub origin: Option<ReconciliationOrigin>,
    pub compare: bool,
    pub records: bool,
}

impl Default for Count {
    fn default() -> Self {
        Count { kind: ReconciliationKind::Accounts, origin: None, compare: true, records: true }
    }
}

impl CountBook {
    pub fn new(accounts: Vec<PaymentMethod>, tree: CategoryTree, categories: ReconcileCategories) -> Self {
        CountBook {
            accounts,
            entries: Vec::new(),
            transfers: Vec::new(),
            reconciliations: Vec::new(),
            balances: Vec::new(),
            kept: HashSet::new(),
            rates: HashMap::new(),
            tree,
            categories,
            calendar: CalendarContext::utc(),
        }
    }

    pub fn engine_at(&self, now: Instant) -> AccountBalances {
        AccountBalances::build(
            &self.entries,
            &self.transfers,
            &[],
            &HashMap::new(),
            &self.reconciliations,
            &self.balances,
            &self.accounts,
            &self.tree,
            now,
            &self.calendar,
        )
    }

    pub fn engine(&self) -> AccountBalances {
        self.engine_at(Instant::from_seconds(4_000_000_000))
    }

    pub fn count(&self, count_id: Uuid) -> Option<ReconciledBalance> {
        self.balances.iter().find(|b| b.id == count_id).cloned()
    }

    pub fn operation(&self, count_id: Uuid) -> Option<TransactionEntry> {
        let count = self.count(count_id)?;
        let key = OperationLink::ReconciledBalance { reconciliation: count.reconciliation_id, balance: count_id }
            .external_id();
        self.entries.iter().find(|e| e.transaction.external_id.as_deref() == Some(key.as_str())).cloned()
    }

    pub fn live_ids(&self) -> HashSet<Uuid> {
        let frozen = ZeroOpenings::frozen_counts(&self.engine(), &self.reconciliations, &self.kept);
        LiveCounts::live_ids(&self.reconciliations, &self.balances, &frozen)
    }

    pub fn add_count(&mut self, number: u64, moment: Instant, counts: &[(BalanceKey, AmountE4)]) -> Vec<Uuid> {
        self.add_count_with(number, moment, Count::default(), counts)
    }

    pub fn add_count_with(
        &mut self,
        number: u64,
        moment: Instant,
        spec: Count,
        counts: &[(BalanceKey, AmountE4)],
    ) -> Vec<Uuid> {
        let reconciliation_id = id(number);
        self.reconciliations.push(Reconciliation {
            id: reconciliation_id,
            date: self.calendar.day_of(moment),
            reconciled_at: Some(moment),
            actual_total_rub_e4: AmountE4::ZERO,
            kind: spec.kind,
            origin: if spec.kind == ReconciliationKind::Opening { spec.origin } else { None },
            ..Default::default()
        });
        let engine = self.engine();
        let mut ids = Vec::new();
        for (index, (key, actual)) in counts.iter().enumerate() {
            let expected = if spec.compare && spec.kind == ReconciliationKind::Accounts {
                engine.balance(key, moment)
            } else {
                None
            };
            let balance = ReconciledBalance {
                id: id(number * 100 + index as u64),
                reconciliation_id,
                account_id: key.account_id,
                currency: key.currency.clone(),
                actual_e4: *actual,
                expected_e4: expected,
                difference_e4: expected.map(|e| *actual - e),
                records_difference: expected.map(|_| spec.records),
                ..Default::default()
            };
            ids.push(balance.id);
            self.balances.push(balance);
        }
        self.settle_at(moment);
        ids
    }

    pub fn settle(&mut self) -> Vec<CountSettlement> {
        self.settle_at(Instant::from_seconds(1_800_000_000))
    }

    pub fn settle_at(&mut self, now: Instant) -> Vec<CountSettlement> {
        let engine = self.engine();
        let live = self.live_ids();
        let moments: HashMap<Uuid, Instant> =
            self.reconciliations.iter().filter_map(|r| r.reconciled_at.map(|a| (r.id, a))).collect();
        let mut results = Vec::new();
        for index in 0..self.balances.len() {
            let count = self.balances[index].clone();
            if !live.contains(&count.id) {
                continue;
            }
            let (Some(expected), Some(count_at)) =
                (engine.expected(count.id), moments.get(&count.reconciliation_id).copied())
            else {
                continue;
            };
            let rate = self.rates.get(&count.currency).map(|r| CountRate {
                per_unit: *r,
                day: self.calendar.day_of(count_at),
                provisional: false,
            });
            let state = CountState::new(count.clone(), count_at, self.operation(count.id));
            let settlement = LiveCounts::settle(&state, expected, rate, Some(self.categories), &self.tree, now, None);
            self.balances[index] = settlement.count.clone();
            match &settlement.operation {
                OperationChange::None => {}
                OperationChange::Create(entry) => {
                    self.entries.retain(|e| e.id() != entry.id());
                    self.entries.push(entry.clone());
                }
                OperationChange::Rewrite(entry) => {
                    if let Some(at) = self.entries.iter().position(|e| e.id() == entry.id()) {
                        self.entries[at] = entry.clone();
                    }
                }
                OperationChange::Purge(purged) => self.entries.retain(|e| e.id() != *purged),
            }
            results.push(settlement);
        }
        results
    }
}
