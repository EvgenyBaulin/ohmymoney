//! Port of CoreAccounting/IncomeRule.swift.

use core_kit::model::{Transaction, TransactionKind};

use crate::my_expenses_rule::MyExpensesRule;
use crate::operation_link::OperationLink;

/// Income used by every total. A reconciliation changes a balance, not earnings.
pub struct IncomeRule;

impl IncomeRule {
    pub fn is_income_kind(kind: TransactionKind, link: Option<&OperationLink>) -> bool {
        kind == TransactionKind::Income && !MyExpensesRule::is_count_difference(link)
    }

    pub fn is_income(transaction: &Transaction) -> bool {
        Self::is_income_kind(
            transaction.kind,
            OperationLink::from_external_id(transaction.external_id.as_deref()).as_ref(),
        )
    }
}
