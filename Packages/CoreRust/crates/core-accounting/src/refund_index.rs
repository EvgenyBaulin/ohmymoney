//! Port of CoreAccounting/RefundIndex.swift.

use std::collections::HashMap;

use core_kit::model::{Debt, TransactionEntry, TransactionKind, TransactionPart};
use core_kit::{AmountE4, Uuid};

use crate::my_expenses_rule::MyExpensesRule;

/// A purchase part and what was taken back from it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Purchase {
    part: TransactionPart,
    /// Whether the part counts as my spending at all.
    counts: bool,
    refunded: AmountE4,
    stored_rub: AmountE4,
    refunds: Vec<Uuid>,
}

impl Purchase {
    fn new(part: &TransactionPart, counts: bool) -> Self {
        Purchase {
            part: part.clone(),
            counts,
            refunded: AmountE4::ZERO,
            stored_rub: AmountE4::ZERO,
            refunds: Vec::new(),
        }
    }
}

/// Which refunds take money back from which part of which purchase, over one set of operations.
///
/// A refund part is *linked* when its operation is a live refund and `refundOfPartId` names a
/// part of a live purchase. A linked refund is counted in the purchase — on its day, in its
/// month, in its category — as if the purchase had been cheaper; the rubles taken off are
/// worked out from the purchase part itself.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RefundIndex {
    purchases: HashMap<Uuid, Purchase>,
    purchase_of_refund_part: HashMap<Uuid, Uuid>,
}

fn purchase_parts(entry: &TransactionEntry, debts: &HashMap<Uuid, Debt>, into: &mut HashMap<Uuid, Purchase>) {
    let transaction = &entry.transaction;
    let debt = transaction.debt_id.and_then(|id| debts.get(&id));
    let credit_debt = transaction.credit_debt_id.and_then(|id| debts.get(&id));
    for part in &entry.parts {
        into.insert(part.id, Purchase::new(part, MyExpensesRule::is_my_spending(part, transaction, debt, credit_debt)));
    }
}

impl RefundIndex {
    pub fn empty() -> Self {
        RefundIndex::default()
    }

    /// `debts` decides whether a purchase part is my spending at all.
    pub fn new<'a>(entries: impl IntoIterator<Item = &'a TransactionEntry>, debts: &HashMap<Uuid, Debt>) -> Self {
        let mut index = RefundIndex::default();
        let mut refunds: Vec<&TransactionEntry> = Vec::new();
        for entry in entries.into_iter().filter(|e| !e.transaction.is_deleted()) {
            match entry.transaction.kind {
                TransactionKind::Expense => purchase_parts(entry, debts, &mut index.purchases),
                TransactionKind::Refund => {
                    // A refund still on its way takes nothing off the purchase until it is credited.
                    if entry.transaction.refund_waiting_until.is_some() {
                        continue;
                    }
                    if entry.parts.iter().any(|p| p.refund_of_part_id.is_some()) {
                        refunds.push(entry);
                    }
                }
                TransactionKind::Income | TransactionKind::Reimbursement => {}
            }
        }
        // Oldest refund first, so the list of each part reads in the order the money came back.
        refunds.sort_by_key(|l| (l.transaction.occurred_at, l.id()));
        for refund in refunds {
            for part in &refund.parts {
                let Some(target) = part.refund_of_part_id else { continue };
                let Some(purchase) = index.purchases.get_mut(&target) else { continue };
                purchase.refunded += part.amount_e4;
                purchase.stored_rub += part.amount_rub_e4;
                if purchase.refunds.last() != Some(&refund.id()) {
                    purchase.refunds.push(refund.id());
                }
                index.purchase_of_refund_part.insert(part.id, target);
            }
        }
        index
    }

    /// The index of the same operations with `removed` taken out and `added` put in — `None`
    /// when a refund points at a part of either group, and the caller builds the whole index.
    pub fn replacing(
        &self,
        removed: &[TransactionEntry],
        added: &[TransactionEntry],
        debts: &HashMap<Uuid, Debt>,
    ) -> Option<RefundIndex> {
        let mut copy = self.clone();
        for entry in removed.iter().filter(|e| !e.transaction.is_deleted()) {
            match entry.transaction.kind {
                TransactionKind::Expense => {
                    for part in &entry.parts {
                        match copy.purchases.get(&part.id) {
                            Some(purchase) if purchase.refunds.is_empty() => {}
                            _ => return None,
                        }
                        copy.purchases.remove(&part.id);
                    }
                }
                TransactionKind::Refund => return None,
                TransactionKind::Income | TransactionKind::Reimbursement => {}
            }
        }
        for entry in added.iter().filter(|e| !e.transaction.is_deleted()) {
            match entry.transaction.kind {
                TransactionKind::Expense => purchase_parts(entry, debts, &mut copy.purchases),
                TransactionKind::Refund => return None,
                TransactionKind::Income | TransactionKind::Reimbursement => {}
            }
        }
        Some(copy)
    }

    pub fn is_empty(&self) -> bool {
        self.purchase_of_refund_part.is_empty()
    }

    /// A part of a live refund that takes back from a part of a live purchase.
    pub fn is_linked(&self, refund_part: Uuid) -> bool {
        self.purchase_of_refund_part.contains_key(&refund_part)
    }

    /// The purchase part a linked refund part takes back from.
    pub fn purchase_part(&self, refund_part: Uuid) -> Option<Uuid> {
        self.purchase_of_refund_part.get(&refund_part).copied()
    }

    /// What the linked refunds took back from the part, in the purchase's currency.
    pub fn refunded(&self, part: Uuid) -> AmountE4 {
        self.purchases.get(&part).map(|p| p.refunded).unwrap_or_default()
    }

    /// The rubles the refunds took back from the part, from the part itself.
    pub fn refunded_rub(&self, part: Uuid) -> AmountE4 {
        match self.purchases.get(&part) {
            Some(purchase) if !purchase.refunded.is_zero() => Self::rubles(purchase.refunded, &purchase.part),
            _ => AmountE4::ZERO,
        }
    }

    /// What the refunds of the part take off my spending: nothing while the part is not my
    /// spending, otherwise its refunded rubles, as a negative amount.
    pub fn moved_contribution(&self, part: Uuid) -> AmountE4 {
        match self.purchases.get(&part) {
            Some(purchase) if purchase.counts => -self.refunded_rub(part),
            _ => AmountE4::ZERO,
        }
    }

    /// The live refunds that take back from the part, oldest first.
    pub fn refunds(&self, part: Uuid) -> Vec<Uuid> {
        self.purchases.get(&part).map(|p| p.refunds.clone()).unwrap_or_default()
    }

    /// The stored rubles of the linked refunds of the part.
    pub fn refunded_stored_rub(&self, part: Uuid) -> AmountE4 {
        self.purchases.get(&part).map(|p| p.stored_rub).unwrap_or_default()
    }

    /// The purchase parts with a linked refund.
    pub fn refunded_parts(&self) -> Vec<Uuid> {
        self.purchases.iter().filter(|(_, p)| !p.refunds.is_empty()).map(|(id, _)| *id).collect()
    }

    /// The rubles of `amount` of `part`: all of them once `amount` covers the part.
    pub fn rubles(amount: AmountE4, part: &TransactionPart) -> AmountE4 {
        if amount >= part.amount_e4 || part.amount_e4.is_zero() {
            return part.amount_rub_e4;
        }
        part.amount_rub_e4
            .decimal()
            .checked_mul(amount.decimal())
            .and_then(|product| product.checked_div(part.amount_e4.decimal()))
            .and_then(|exact| AmountE4::from_decimal(exact).ok())
            .unwrap_or(part.amount_rub_e4)
    }
}
