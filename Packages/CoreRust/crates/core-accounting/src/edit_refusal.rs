//! Port of CoreAccounting/EditRefusal.swift.

use std::collections::{HashMap, HashSet};
use std::fmt;

use core_kit::model::{ReimbursementStatus, Transaction, TransactionEntry, TransactionKind, TransactionPart};
use core_kit::{AmountE4, CurrencyCode, Uuid};

use crate::operation_link::OperationLink;

/// Why the edit of one saved operation is not written. Nothing of the edit lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EditRefusal {
    /// The operation moves a debt kept in another currency: rubles are never taken for dollars.
    DebtCurrency,
    /// The money of a reimbursement that closed parts, or of the surplus or a shortfall it left.
    SettledReimbursement,
    /// The edit takes away a part a reimbursement closed.
    ClosedPartRemoved,
    /// The edit changes the money of a part a reimbursement closed.
    ClosedPartChanged,
}

impl EditRefusal {
    pub const ALL: &'static [EditRefusal] = &[
        EditRefusal::DebtCurrency,
        EditRefusal::SettledReimbursement,
        EditRefusal::ClosedPartRemoved,
        EditRefusal::ClosedPartChanged,
    ];
}

/// Why the edit of the difference a count recorded is not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DifferenceEditRefusal {
    /// The edit changes what follows the count by itself, or files the difference under a goal
    /// or a category the app keeps for itself.
    ReconciliationDifference,
}

/// Why the edit is not written because a refund or money back leans on what it changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinkedEditRefusal {
    /// The edit takes away a part a live refund takes money back from.
    RefundedPartRemoved,
    /// The edit makes a part cheaper than what its refunds already took back.
    RefundedPartReduced,
    /// The edit changes what a refund of a part was worked out from.
    RefundedPartChanged,
    /// The edit changes the money of a part some money already came back for.
    PartlyReturnedPartChanged,
    /// The edit of a refund makes it more than is left of the part, or changes its currency or
    /// its type.
    LinkedRefundChanged,
}

/// Any refusal of `OperationEditRule.refusal(editing:into:facts:)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperationEditError {
    Edit(EditRefusal),
    Difference(DifferenceEditRefusal),
    Linked(LinkedEditRefusal),
}

macro_rules! display_debug {
    ($($t:ty),*) => {$(
        impl fmt::Display for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{self:?}")
            }
        }
        impl std::error::Error for $t {}
    )*};
}
display_debug!(EditRefusal, DifferenceEditRefusal, LinkedEditRefusal, OperationEditError);

/// What only the database knows about an operation being edited, read inside the write.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EditFacts {
    /// The operation is a reimbursement that closed parts or left a surplus or a shortfall.
    pub settles: bool,
    /// The rubles of the live money back that reached each part of the operation.
    pub linked_rub_by_part: HashMap<Uuid, AmountE4>,
    /// What the live refunds took back from each part of the operation, in its currency.
    pub refunded_by_part: HashMap<Uuid, AmountE4>,
    /// For each purchase part a part of the operation takes back from: what is left of it.
    pub refund_of: HashMap<Uuid, RefundableRemainder>,
    /// The categories that have a system role or hang under one.
    pub system_categories: HashSet<Uuid>,
}

/// What is left of a purchase part to refund, and in which currency.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RefundableRemainder {
    pub remaining: AmountE4,
    pub currency: CurrencyCode,
}

fn by_id(parts: &[TransactionPart]) -> HashMap<Uuid, &TransactionPart> {
    let mut map = HashMap::new();
    for part in parts {
        map.entry(part.id).or_insert(part);
    }
    map
}

/// What the edit of one saved operation may not do.
pub struct OperationEditRule;

impl OperationEditRule {
    /// Why `before` may not become `after`, or `None` when it may.
    pub fn refusal(
        before: &TransactionEntry,
        after: &TransactionEntry,
        facts: &EditFacts,
    ) -> Option<OperationEditError> {
        if let Some(r) = Self::difference_refusal(before, after, &facts.system_categories) {
            return Some(OperationEditError::Difference(r));
        }
        if let Some(r) = Self::refusal_settles(before, after, facts.settles) {
            return Some(OperationEditError::Edit(r));
        }
        Self::linked_refusal(before, after, facts).map(OperationEditError::Linked)
    }

    /// Whether the operation is the difference a count recorded: its money follows the count.
    pub fn is_reconcile_difference(transaction: &Transaction) -> bool {
        matches!(
            OperationLink::from_external_id(transaction.external_id.as_deref()),
            Some(OperationLink::ReconciledBalance { .. })
        )
    }

    /// Why the difference of a count may not become `after`; `None` for any other operation.
    pub fn difference_refusal(
        before: &TransactionEntry,
        after: &TransactionEntry,
        system_categories: &HashSet<Uuid>,
    ) -> Option<DifferenceEditRefusal> {
        if !Self::is_reconcile_difference(&before.transaction) {
            return None;
        }
        let (old, new) = (&before.transaction, &after.transaction);
        if old.kind != new.kind
            || old.amount_e4 != new.amount_e4
            || old.currency != new.currency
            || old.payment_method_id != new.payment_method_id
            || old.account_currency != new.account_currency
            || old.account_amount_e4 != new.account_amount_e4
            || old.occurred_at != new.occurred_at
            || old.debt_id != new.debt_id
            || old.credit_debt_id != new.credit_debt_id
        {
            return Some(DifferenceEditRefusal::ReconciliationDifference);
        }
        let was = by_id(&before.parts);
        for part in &after.parts {
            let earlier = was.get(&part.id);
            if part.goal_id.is_some() && part.goal_id != earlier.and_then(|p| p.goal_id) {
                return Some(DifferenceEditRefusal::ReconciliationDifference);
            }
            if let Some(category) = part.category_id
                && Some(category) != earlier.and_then(|p| p.category_id)
                && system_categories.contains(&category)
            {
                return Some(DifferenceEditRefusal::ReconciliationDifference);
            }
        }
        None
    }

    /// The refusals that protect refunds and money back that covered only some of a part.
    pub fn linked_refusal(
        before: &TransactionEntry,
        after: &TransactionEntry,
        facts: &EditFacts,
    ) -> Option<LinkedEditRefusal> {
        let (old, new) = (&before.transaction, &after.transaction);
        let edited = by_id(&after.parts);
        let refunded_of = |id: &Uuid| facts.refunded_by_part.get(id).copied().unwrap_or_default();

        let refunded: Vec<&TransactionPart> = before.parts.iter().filter(|p| refunded_of(&p.id).raw > 0).collect();
        if refunded.iter().any(|p| !edited.contains_key(&p.id)) {
            return Some(LinkedEditRefusal::RefundedPartRemoved);
        }
        if !refunded.is_empty() {
            if old.kind != new.kind
                || old.currency != new.currency
                || (old.credit_debt_id.is_none() && new.credit_debt_id.is_some())
            {
                return Some(LinkedEditRefusal::RefundedPartChanged);
            }
            for part in &refunded {
                let Some(now) = edited.get(&part.id) else { continue };
                if now.reimbursable && !part.reimbursable {
                    return Some(LinkedEditRefusal::RefundedPartChanged);
                }
                if now.amount_e4 < refunded_of(&part.id) {
                    return Some(LinkedEditRefusal::RefundedPartReduced);
                }
            }
        }

        let partly_returned: Vec<&TransactionPart> = before
            .parts
            .iter()
            .filter(|p| {
                p.reimbursable
                    && p.reimbursement_status.unwrap_or(ReimbursementStatus::Expected) == ReimbursementStatus::Expected
                    && facts.linked_rub_by_part.get(&p.id).copied().unwrap_or_default().raw > 0
            })
            .collect();
        if !partly_returned.is_empty() {
            if old.kind != new.kind || old.currency != new.currency {
                return Some(LinkedEditRefusal::PartlyReturnedPartChanged);
            }
            for part in &partly_returned {
                let Some(now) = edited.get(&part.id) else {
                    return Some(LinkedEditRefusal::PartlyReturnedPartChanged);
                };
                if now.amount_e4 != part.amount_e4 || now.reimbursable != part.reimbursable {
                    return Some(LinkedEditRefusal::PartlyReturnedPartChanged);
                }
            }
        }

        let takes_back = before.parts.iter().any(|p| p.refund_of_part_id.is_some());
        if takes_back && new.kind != TransactionKind::Refund {
            return Some(LinkedEditRefusal::LinkedRefundChanged);
        }
        let mut asked: HashMap<Uuid, AmountE4> = HashMap::new();
        for part in &after.parts {
            let Some(target) = part.refund_of_part_id else { continue };
            *asked.entry(target).or_default() += part.amount_e4;
        }
        for (target, amount) in &asked {
            let Some(left) = facts.refund_of.get(target) else { continue };
            if new.kind != TransactionKind::Refund || new.currency != left.currency || *amount > left.remaining {
                return Some(LinkedEditRefusal::LinkedRefundChanged);
            }
        }
        None
    }

    /// Why `before` may not become `after`, or `None` when it may. `settles` — `before` is a
    /// reimbursement that closed parts or left a surplus or a shortfall.
    pub fn refusal_settles(before: &TransactionEntry, after: &TransactionEntry, settles: bool) -> Option<EditRefusal> {
        if (settles || Self::is_companion(&before.transaction))
            && Self::changes_money(&before.transaction, &after.transaction)
        {
            return Some(EditRefusal::SettledReimbursement);
        }
        let kept: HashSet<Uuid> = after.parts.iter().map(|p| p.id).collect();
        let closed: Vec<&TransactionPart> =
            before.parts.iter().filter(|p| p.reimbursement_status == Some(ReimbursementStatus::Returned)).collect();
        if closed.iter().any(|p| !kept.contains(&p.id)) {
            return Some(EditRefusal::ClosedPartRemoved);
        }
        if Self::changes_closed_parts(&closed, &before.transaction, after) {
            return Some(EditRefusal::ClosedPartChanged);
        }
        None
    }

    fn changes_closed_parts(closed: &[&TransactionPart], before: &Transaction, after: &TransactionEntry) -> bool {
        if closed.is_empty() {
            return false;
        }
        if before.kind != after.transaction.kind || before.currency != after.transaction.currency {
            return true;
        }
        let edited = by_id(&after.parts);
        closed.iter().any(|part| match edited.get(&part.id) {
            None => false,
            Some(now) => {
                !now.reimbursable
                    || now.reimbursement_status != Some(ReimbursementStatus::Returned)
                    || now.amount_e4 != part.amount_e4
            }
        })
    }

    /// The surplus or a shortfall of a reimbursement, or what is left of a part written off.
    pub fn is_companion(transaction: &Transaction) -> bool {
        matches!(
            OperationLink::from_external_id(transaction.external_id.as_deref()),
            Some(OperationLink::Surplus { .. })
                | Some(OperationLink::Shortfall { .. })
                | Some(OperationLink::RemainderWriteOff { .. })
        )
    }

    fn changes_money(before: &Transaction, after: &Transaction) -> bool {
        before.kind != after.kind || before.amount_e4 != after.amount_e4 || before.currency != after.currency
    }
}
