//! Port of CoreAccountingTests/IncomeRuleTests.swift.
#![allow(non_snake_case)]

use core_accounting::income_rule::IncomeRule;
use core_accounting::operation_link::OperationLink;
use core_kit::Uuid;
use core_kit::model::TransactionKind;

#[test]
fn onlyReconciliationSurplusesAreExcludedFromIncome() {
    assert!(!IncomeRule::is_income_kind(TransactionKind::Income, Some(&OperationLink::Reconciliation(Uuid::new_v4()))));
    assert!(!IncomeRule::is_income_kind(
        TransactionKind::Income,
        Some(&OperationLink::ReconciledBalance { reconciliation: Uuid::new_v4(), balance: Uuid::new_v4() })
    ));
    assert!(IncomeRule::is_income_kind(TransactionKind::Income, None));
    assert!(IncomeRule::is_income_kind(
        TransactionKind::Income,
        Some(&OperationLink::Surplus { reimbursement: Uuid::new_v4().uuid_string() })
    ));
    assert!(!IncomeRule::is_income_kind(TransactionKind::Expense, None));
}
