//! Port of CoreAccounting/SharedBillSettlement.swift.

use std::collections::HashMap;

use core_kit::{AmountE4, Uuid};

/// One side of a shared bill: the owner or one of the people of the books.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettlementParty {
    Me,
    Person(Uuid),
}

impl SettlementParty {
    /// A fixed order for ties, so the same bills always settle the same way.
    fn sort_key(&self) -> (u8, Uuid) {
        match self {
            SettlementParty::Me => (0, Uuid::NIL),
            SettlementParty::Person(id) => (1, *id),
        }
    }
}

/// A bill one of the people paid and several shared equally. The first in `shared_by` takes the
/// extra units when the bill does not split evenly.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SharedBill {
    pub paid_by: SettlementParty,
    pub total: AmountE4,
    pub shared_by: Vec<SettlementParty>,
}

/// «X gives Y this much» — one payment that closes part of the settlement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SettlementTransfer {
    pub from: SettlementParty,
    pub to: SettlementParty,
    pub amount: AmountE4,
}

/// Who owes whom after a set of shared bills.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedBillSettlement {
    /// Per party: what they paid less their shares. Positive — is owed money, negative — owes.
    pub balances: HashMap<SettlementParty, AmountE4>,
    /// The fewest payments that settle everybody, largest first.
    pub transfers: Vec<SettlementTransfer>,
}

impl SharedBillSettlement {
    pub fn balance(&self, party: SettlementParty) -> AmountE4 {
        self.balances.get(&party).copied().unwrap_or_default()
    }

    /// What the owner is owed (positive) or owes (negative) by each person, from the transfers.
    pub fn owed_to_me(&self, person: Uuid) -> AmountE4 {
        self.transfers.iter().fold(AmountE4::ZERO, |sum, t| {
            if t.to == SettlementParty::Me && t.from == SettlementParty::Person(person) {
                sum + t.amount
            } else if t.from == SettlementParty::Me && t.to == SettlementParty::Person(person) {
                sum - t.amount
            } else {
                sum
            }
        })
    }

    /// Equal shares, the units that do not divide going to the first in each bill's list. A bill
    /// nobody shared, or of nothing, is left out.
    pub fn settle(bills: &[SharedBill]) -> SharedBillSettlement {
        let mut balances: HashMap<SettlementParty, AmountE4> = HashMap::new();
        for bill in bills.iter().filter(|b| b.total > AmountE4::ZERO && !b.shared_by.is_empty()) {
            *balances.entry(bill.paid_by).or_default() += bill.total;
            let shares = bill.total.split(bill.shared_by.len() as i64);
            for (party, share) in bill.shared_by.iter().zip(shares) {
                *balances.entry(*party).or_default() -= share;
            }
        }
        balances.retain(|_, v| !v.is_zero());
        let transfers = Self::transfers(&balances);
        SharedBillSettlement { balances, transfers }
    }

    /// Greedy: the biggest debtor pays the biggest creditor as much as either can.
    fn transfers(balances: &HashMap<SettlementParty, AmountE4>) -> Vec<SettlementTransfer> {
        fn ordered(items: &mut [(SettlementParty, AmountE4)]) {
            items.sort_by(|l, r| r.1.cmp(&l.1).then_with(|| l.0.sort_key().cmp(&r.0.sort_key())));
        }
        let mut creditors: Vec<(SettlementParty, AmountE4)> =
            balances.iter().filter(|(_, v)| **v > AmountE4::ZERO).map(|(k, v)| (*k, *v)).collect();
        let mut debtors: Vec<(SettlementParty, AmountE4)> =
            balances.iter().filter(|(_, v)| **v < AmountE4::ZERO).map(|(k, v)| (*k, -*v)).collect();
        ordered(&mut creditors);
        ordered(&mut debtors);
        let mut result = Vec::new();
        while !creditors.is_empty() && !debtors.is_empty() {
            let amount = creditors[0].1.min(debtors[0].1);
            result.push(SettlementTransfer { from: debtors[0].0, to: creditors[0].0, amount });
            creditors[0].1 -= amount;
            debtors[0].1 -= amount;
            if creditors[0].1.is_zero() {
                creditors.remove(0);
            }
            if debtors[0].1.is_zero() {
                debtors.remove(0);
            }
            ordered(&mut creditors);
            ordered(&mut debtors);
        }
        result
    }
}
