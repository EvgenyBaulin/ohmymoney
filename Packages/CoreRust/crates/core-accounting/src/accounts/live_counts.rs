//! Port of CoreAccounting/Accounts/LiveCounts.swift.

use std::collections::{HashMap, HashSet};

use core_kit::model::{
    BalanceKey, CategorySource, RateSource, ReconciledBalance, Reconciliation, ReconciliationKind, Transaction,
    TransactionDraft, TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, CurrencyCode, DateOnly, Decimal, Instant, Uuid};

use crate::accounts::reconcile_difference_ids::ReconcileDifferenceIds;
use crate::category_tree::CategoryTree;
use crate::operation_link::OperationLink;
use crate::quality_resolver::{ManualQualityHistory, QualityResolver};

/// The categories a difference is written to: «Сверка» for money missing, its income twin for
/// money found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReconcileCategories {
    pub expense: Uuid,
    pub income: Uuid,
}

/// The rate of the bank for a difference in a foreign currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CountRate {
    pub per_unit: Decimal,
    pub day: DateOnly,
    pub provisional: bool,
}

/// One count as it is stored, with the operation keyed `reconcile:<reconciliation>:<count>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountState {
    pub count: ReconciledBalance,
    pub count_at: Instant,
    pub operation: Option<TransactionEntry>,
    /// The zone the count was made in: a new operation of its difference is recorded in it.
    pub count_zone_id: Option<String>,
}

impl CountState {
    pub fn new(count: ReconciledBalance, count_at: Instant, operation: Option<TransactionEntry>) -> Self {
        CountState { count, count_at, operation, count_zone_id: None }
    }
}

/// What following the books does to the operation of one count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationChange {
    None,
    /// A new operation of the difference, with the ids derived from the count.
    Create(TransactionEntry),
    /// The operation written over in place.
    Rewrite(TransactionEntry),
    /// The operation goes for good: the difference is zero.
    Purge(Uuid),
}

/// What following the books does to one count and its operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountSettlement {
    pub count: ReconciledBalance,
    pub operation: OperationChange,
    pub count_changed: bool,
    pub mode_changed: bool,
    /// Recording a non-zero difference in a foreign currency with no rate at all.
    pub waits_for_rate: bool,
    /// A new operation or a change of sign needs the categories, and none were given.
    pub needs_categories: bool,
}

/// A later count's difference follows the books: the first count of an account in a currency is
/// its starting point; every later count compares with the count before it plus what moved
/// between the two, and that comparison is not frozen when the sheet is saved.
pub struct LiveCounts;

impl LiveCounts {
    /// The ids of the live counts.
    pub fn live_ids(
        reconciliations: &[Reconciliation],
        balances: &[ReconciledBalance],
        frozen: &HashSet<Uuid>,
    ) -> HashSet<Uuid> {
        let mut by_id: HashMap<Uuid, &Reconciliation> = HashMap::new();
        for r in reconciliations {
            by_id.entry(r.id).or_insert(r);
        }
        let mut opened_later: HashSet<BalanceKey> = HashSet::new();
        let mut live = HashSet::new();
        for balance in balances.iter().rev() {
            let Some(reconciliation) = by_id.get(&balance.reconciliation_id) else { continue };
            if reconciliation.reconciled_at.is_none() {
                continue;
            }
            match reconciliation.kind {
                ReconciliationKind::Opening => {
                    opened_later.insert(balance.key());
                }
                ReconciliationKind::Accounts => {
                    if balance.expected_e4.is_none()
                        || opened_later.contains(&balance.key())
                        || frozen.contains(&balance.id)
                    {
                        continue;
                    }
                    live.insert(balance.id);
                }
                ReconciliationKind::Total => {}
            }
        }
        live
    }

    /// One live count against what the books expect of it now.
    pub fn settle(
        state: &CountState,
        expected: AmountE4,
        rate: Option<CountRate>,
        categories: Option<ReconcileCategories>,
        tree: &CategoryTree,
        now: Instant,
        template: Option<&TransactionEntry>,
    ) -> CountSettlement {
        let stored = &state.count;
        let mut count = stored.clone();
        let difference = count.actual_e4 - expected;
        let live = state.operation.as_ref().filter(|o| !o.transaction.is_deleted());
        let binned = state.operation.as_ref().is_some_and(|o| o.transaction.is_deleted());
        let mut records = count.records_difference.unwrap_or(live.is_some());
        let asked_again = count.records_difference == Some(true) && count.transaction_id.is_none();
        if records && binned && !asked_again {
            records = false;
        } else if !records && live.is_some() {
            records = true;
        }
        count.expected_e4 = Some(expected);
        count.difference_e4 = Some(difference);
        count.records_difference = Some(records);

        let mut change = OperationChange::None;
        let mut waits = false;
        let mut needs = false;
        let kind = if difference.is_negative() { TransactionKind::Expense } else { TransactionKind::Income };
        if !records {
            count.transaction_id = None;
        } else if difference.is_zero() {
            count.transaction_id = None;
            if let Some(live) = live {
                change = OperationChange::Purge(live.id());
            }
        } else if let Some(live) = live {
            count.transaction_id = Some(live.id());
            if live.transaction.kind != kind {
                if let Some(categories) = categories {
                    change = OperationChange::Rewrite(Self::switched(
                        live,
                        kind,
                        difference.magnitude(),
                        categories,
                        tree,
                        now,
                    ));
                } else {
                    needs = true;
                }
            } else if live.transaction.amount_e4 != difference.magnitude() {
                change = OperationChange::Rewrite(Self::resized(live, difference.magnitude(), now));
            }
        } else if let Some(template) = template.filter(|t| !t.transaction.is_deleted()) {
            let entry = if template.transaction.kind != kind {
                categories.map(|c| Self::switched(template, kind, difference.magnitude(), c, tree, now))
            } else if template.transaction.amount_e4 != difference.magnitude() {
                Some(Self::resized(template, difference.magnitude(), now))
            } else {
                Some(template.clone())
            };
            match entry {
                Some(mut entry) => {
                    entry.transaction.external_id = Some(
                        OperationLink::ReconciledBalance {
                            reconciliation: stored.reconciliation_id,
                            balance: stored.id,
                        }
                        .external_id(),
                    );
                    count.transaction_id = Some(entry.id());
                    change = OperationChange::Create(entry);
                }
                None => {
                    count.transaction_id = None;
                    needs = true;
                }
            }
        } else if stored.currency != CurrencyCode::rub() && rate.is_none() {
            count.transaction_id = None;
            waits = true;
        } else if let Some(categories) = categories {
            let entry = Self::difference_operation(
                difference,
                &stored.key(),
                rate,
                state.count_at,
                tree,
                categories,
                stored.id,
                &OperationLink::ReconciledBalance { reconciliation: stored.reconciliation_id, balance: stored.id },
                now,
                state.count_zone_id.as_deref(),
            );
            count.transaction_id = Some(entry.id());
            change = OperationChange::Create(entry);
        } else {
            count.transaction_id = None;
            needs = true;
        }
        CountSettlement {
            count_changed: count != *stored,
            mode_changed: count.records_difference != stored.records_difference,
            count,
            operation: change,
            waits_for_rate: waits,
            needs_categories: needs,
        }
    }

    /// The operation that records one difference: less money than expected is an expense of the
    /// gap in «Сверка», more is an income in its twin; on the count's account, in its currency,
    /// at its moment, keyed `link`, with the ids derived from the count, in the zone of its count.
    pub fn difference_operation(
        difference: AmountE4,
        key: &BalanceKey,
        rate: Option<CountRate>,
        moment: Instant,
        tree: &CategoryTree,
        categories: ReconcileCategories,
        count_id: Uuid,
        link: &OperationLink,
        now: Instant,
        zone_id: Option<&str>,
    ) -> TransactionEntry {
        let id = ReconcileDifferenceIds::operation(count_id);
        let missing = difference.is_negative();
        let amount = difference.magnitude();
        let foreign = key.currency != CurrencyCode::rub();
        let per_unit = if foreign { rate.map(|r| r.per_unit) } else { None };
        let mut draft = TransactionDraft {
            kind: if missing { TransactionKind::Expense } else { TransactionKind::Income },
            occurred_at: moment,
            currency: key.currency.clone(),
            amount,
            rate: per_unit,
            rate_date: if foreign { rate.map(|r| r.day) } else { None },
            rate_source: if foreign { Some(RateSource::Cbr) } else { None },
            rate_provisional: if foreign { rate.map(|r| r.provisional).unwrap_or(true) } else { false },
            payment_method_id: Some(key.account_id),
            ..Default::default()
        };
        draft.normalize_single_part();
        draft.parts[0].id = ReconcileDifferenceIds::part(count_id);
        draft.parts[0].category_id = Some(if missing { categories.expense } else { categories.income });
        draft.parts[0].category_source = CategorySource::System;
        if missing {
            let decision =
                QualityResolver::resolve(None, Some(categories.expense), None, tree, &ManualQualityHistory::default());
            draft.parts[0].quality = Some(decision.quality);
            draft.parts[0].quality_source = Some(decision.source);
        }
        let rubles = per_unit.map(|p| Self::rounded(amount.decimal().checked_mul(p))).unwrap_or(amount);
        let transaction = Transaction {
            id,
            kind: draft.kind,
            occurred_at: moment,
            currency: key.currency.clone(),
            amount_e4: amount,
            rate: draft.rate,
            rate_date: draft.rate_date,
            rate_source: draft.rate_source,
            rate_provisional: draft.rate_provisional,
            amount_rub_e4: rubles,
            payment_method_id: Some(key.account_id),
            external_id: Some(link.external_id()),
            created_at: now,
            updated_at: now,
            time_zone_id: zone_id.map(str::to_string),
            ..Default::default()
        };
        let parts = draft.parts.iter().map(|p| p.materialize(id, rubles)).collect();
        TransactionEntry { transaction, parts }
    }

    /// The same operation with a new amount: its rubles at its own rate, its parts in proportion,
    /// stamped `now`.
    pub fn resized(entry: &TransactionEntry, amount: AmountE4, now: Instant) -> TransactionEntry {
        let mut result = entry.clone();
        let old = &entry.transaction;
        let rubles = if old.currency == CurrencyCode::rub() {
            amount
        } else if let Some(rate) = old.rate.filter(|r| *r > Decimal::ZERO) {
            Self::rounded(amount.decimal().checked_mul(rate))
        } else if !old.amount_e4.is_zero() {
            Self::rounded(
                old.amount_rub_e4
                    .decimal()
                    .checked_mul(amount.decimal())
                    .and_then(|v| v.checked_div(old.amount_e4.decimal())),
            )
        } else {
            old.amount_rub_e4
        };
        result.transaction.amount_e4 = amount;
        result.transaction.amount_rub_e4 = rubles;
        result.transaction.updated_at = now;
        let weights: Vec<AmountE4> = entry.parts.iter().map(|p| p.amount_e4).collect();
        let amounts = amount.allocated(&weights, old.amount_e4);
        let ruble_shares = rubles.allocated(&weights, old.amount_e4);
        let single = weights.len() == 1;
        for (index, part) in result.parts.iter_mut().enumerate() {
            if single {
                part.amount_e4 = amount;
                part.amount_rub_e4 = rubles;
            } else {
                part.amount_e4 = amounts[index];
                part.amount_rub_e4 = ruble_shares[index];
            }
        }
        result
    }

    /// The operation turned to the other sign, in the twin category.
    pub fn switched(
        entry: &TransactionEntry,
        kind: TransactionKind,
        amount: AmountE4,
        categories: ReconcileCategories,
        tree: &CategoryTree,
        now: Instant,
    ) -> TransactionEntry {
        let mut result = Self::resized(entry, amount, now);
        result.transaction.kind = kind;
        let category = if kind == TransactionKind::Expense { categories.expense } else { categories.income };
        for part in result.parts.iter_mut() {
            part.category_id = Some(category);
            part.category_source = CategorySource::System;
            if kind == TransactionKind::Expense {
                let decision =
                    QualityResolver::resolve(None, Some(category), None, tree, &ManualQualityHistory::default());
                part.quality = Some(decision.quality);
                part.quality_source = Some(decision.source);
            } else {
                part.quality = None;
                part.quality_source = None;
            }
        }
        result
    }

    /// Rounded half away from zero to stored units; clamped rather than trapping. `None` — a
    /// product past the range of the decimal — is clamped by the sign it would have had: up.
    pub fn rounded(value: Option<Decimal>) -> AmountE4 {
        match value {
            Some(value) => AmountE4::from_decimal(value).unwrap_or(if value < Decimal::ZERO {
                AmountE4::new(i64::MIN)
            } else {
                AmountE4::new(i64::MAX)
            }),
            None => AmountE4::new(i64::MAX),
        }
    }
}
