//! Port of CoreAccountingTests/PledgeWriteOffTests.swift: a pledge that did not come back,
//! closed with what is left, an expense of the loss.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::debt_rules::DebtRules;
use core_kit::CalendarContext;
use core_kit::model::{Debt, DebtDirection, DebtType, TransactionKind};

#[test]
fn aPledgeWrittenOffClosesAndSpendsWhatIsLeft() {
    let pledge = Debt {
        id: id(1),
        direction: DebtDirection::OwedToMe,
        type_: DebtType::Personal,
        name: "Flat".into(),
        pledge: true,
        return_by: Some(day("2026-11-01")),
        ..Default::default()
    };
    let calendar = CalendarContext::utc();
    let (closed, line, expense) =
        DebtRules::write_off(&pledge, m("30000"), id(2), day("2026-11-10"), &calendar, moment("2026-11-10"));
    assert!(closed.closed);
    assert_eq!(line.amount_e4, m("-30000"));
    assert_eq!(line.date, Some(day("2026-11-10")));
    assert_eq!(expense.transaction.kind, TransactionKind::Expense);
    assert_eq!(expense.transaction.credit_debt_id, Some(id(1)));
    assert_eq!(expense.transaction.external_id, Some(DebtRules::pledge_loss_key(id(1))));
    assert_eq!(expense.transaction.amount_e4, m("30000"));
    assert_eq!(expense.parts.first().and_then(|p| p.category_id), Some(id(2)));
    assert_eq!(calendar.day_of(expense.transaction.occurred_at), day("2026-11-10"));
}
