//! The accounting rules of the OhMyMoney core: what my expenses are, refunds, money back and
//! «за другого», debts and credit cards, accounts and their balances (the latest count plus the
//! movements after it), cards, cashback and points. A port of the Swift target `CoreAccounting`:
//! the same rules, the same numbers to the last unit, the same names.
//!
//! No floating point touches money, nothing here panics on data, and nothing here is unsafe.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
#![allow(clippy::too_many_arguments)]

pub mod accounts;
pub mod after_midnight;
pub mod banks;
pub mod bulk_edit_rule;
pub mod cards;
pub mod category_quality_change;
pub mod category_tree;
pub mod collation;
pub mod credit_cards;
pub mod debt_naming;
pub mod debt_rules;
pub mod edit_refusal;
pub mod entry_completeness;
pub mod income_rule;
pub mod kind_fields;
pub mod money_back;
pub mod money_back_settlement;
pub mod my_expenses_rule;
pub mod operation_link;
pub mod paying_for;
pub mod purchase_rate;
pub mod quality_resolver;
pub mod quick_entry;
pub mod recent_duplicate;
pub mod refund_index;
pub mod refund_rules;
pub mod reimbursement_resolver;
pub mod row_totals;
pub mod rules;
pub mod shared_bill_settlement;
pub mod split_purchase;
pub mod split_validator;
pub mod tags;
pub mod transfer_rules;

pub use category_tree::CategoryTree;
pub use operation_link::OperationLink;
