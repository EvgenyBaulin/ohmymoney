//! Port of CoreAccounting/RowTotals.swift.

use std::collections::HashMap;
use std::ops::Add;

use core_kit::model::{Debt, ReimbursementStatus, TransactionEntry, TransactionKind};
use core_kit::{AmountE4, Uuid, string_enum};

use crate::income_rule::IncomeRule;
use crate::my_expenses_rule::MyExpensesRule;
use crate::refund_index::RefundIndex;

string_enum! {
    pub enum RowTotalsGroup {
        MyExpenses = "myExpenses",
        Income = "income",
        ForOthers = "forOthers",
        MoneyReturned = "moneyReturned",
    }
}

/// What a set of operations comes to: one day of the list, the operations selected in it, the
/// text of the dialog that deletes them. Four sums, all in rubles, deleted operations left out:
/// my expenses (`MyExpensesRule.contribution`, a linked refund counted in its purchase), income
/// (`IncomeRule`), parts paid for somebody else not written off, and money given back — neither
/// income nor spending.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct RowTotals {
    pub my_expenses: AmountE4,
    pub income: AmountE4,
    pub for_others: AmountE4,
    pub money_returned: AmountE4,
}

impl RowTotals {
    pub const ZERO: RowTotals = RowTotals {
        my_expenses: AmountE4::ZERO,
        income: AmountE4::ZERO,
        for_others: AmountE4::ZERO,
        money_returned: AmountE4::ZERO,
    };

    /// `debts` decides whether a payment on a debt is spending; `refunds` are the refunds of the
    /// whole ledger, not only of `entries`.
    pub fn from_entries<'a>(
        entries: impl IntoIterator<Item = &'a TransactionEntry>,
        debts: &HashMap<Uuid, Debt>,
        refunds: &RefundIndex,
    ) -> Self {
        let mut totals = RowTotals::default();
        for entry in entries {
            let transaction = &entry.transaction;
            if transaction.is_deleted() {
                continue;
            }
            match transaction.kind {
                TransactionKind::Income => {
                    if IncomeRule::is_income(transaction) {
                        totals.income += transaction.amount_rub_e4;
                    }
                }
                TransactionKind::Reimbursement => totals.money_returned += transaction.amount_rub_e4,
                TransactionKind::Expense | TransactionKind::Refund => {
                    let debt = transaction.debt_id.and_then(|id| debts.get(&id));
                    let credit_debt = transaction.credit_debt_id.and_then(|id| debts.get(&id));
                    for part in &entry.parts {
                        if refunds.is_linked(part.id) {
                            continue;
                        }
                        totals.my_expenses += MyExpensesRule::contribution(part, transaction, debt, credit_debt)
                            + refunds.moved_contribution(part.id);
                        if transaction.kind == TransactionKind::Expense
                            && part.reimbursable
                            && part.reimbursement_status != Some(ReimbursementStatus::WrittenOff)
                        {
                            totals.for_others += part.amount_rub_e4;
                        }
                    }
                }
            }
        }
        totals
    }

    pub fn get(&self, group: RowTotalsGroup) -> AmountE4 {
        match group {
            RowTotalsGroup::MyExpenses => self.my_expenses,
            RowTotalsGroup::Income => self.income,
            RowTotalsGroup::ForOthers => self.for_others,
            RowTotalsGroup::MoneyReturned => self.money_returned,
        }
    }

    /// The groups worth showing, in a fixed order: an empty one says nothing.
    pub fn non_empty_groups(&self) -> Vec<RowTotalsGroup> {
        RowTotalsGroup::ALL.iter().copied().filter(|g| !self.get(*g).is_zero()).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.non_empty_groups().is_empty()
    }

    /// What a day did to the owner's money, in one signed figure.
    pub fn net(&self) -> AmountE4 {
        self.income + self.money_returned - self.my_expenses - self.for_others
    }
}

impl Add for RowTotals {
    type Output = RowTotals;

    fn add(self, rhs: RowTotals) -> RowTotals {
        RowTotals {
            my_expenses: self.my_expenses + rhs.my_expenses,
            income: self.income + rhs.income,
            for_others: self.for_others + rhs.for_others,
            money_returned: self.money_returned + rhs.money_returned,
        }
    }
}
