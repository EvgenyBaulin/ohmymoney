//! Port of CoreAccountingTests/DebtJournalEditTests.swift: the journal line of an operation
//! follows the operation when it is edited.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::debt_rules::{DebtJournalEdit, DebtRules, NewDebtEntry};
use core_accounting::edit_refusal::EditRefusal;
use core_kit::model::{
    Debt, DebtDirection, DebtEntry, DebtEntryKind, DebtOrigin, DebtType, Transaction, TransactionKind,
};
use core_kit::{CalendarContext, CurrencyCode, Uuid};

struct Debts {
    loan: Debt,
    card: Debt,
    phone: Debt,
    lent: Debt,
    dollars: Debt,
}

fn debts() -> Debts {
    Debts {
        loan: Debt {
            id: id(200),
            direction: DebtDirection::IOwe,
            type_: DebtType::Loan,
            name: "Loan".into(),
            ..Default::default()
        },
        card: Debt {
            id: id(201),
            direction: DebtDirection::IOwe,
            type_: DebtType::Loan,
            name: "Card".into(),
            ..Default::default()
        },
        phone: Debt {
            id: id(202),
            direction: DebtDirection::IOwe,
            type_: DebtType::Installment,
            name: "Phone".into(),
            payments_are_expenses: false,
            origin: DebtOrigin::Purchase,
            ..Default::default()
        },
        lent: Debt {
            id: id(203),
            direction: DebtDirection::OwedToMe,
            type_: DebtType::Personal,
            name: "Friend".into(),
            ..Default::default()
        },
        dollars: Debt {
            id: id(204),
            direction: DebtDirection::IOwe,
            type_: DebtType::Loan,
            name: "Dollars".into(),
            currency: CurrencyCode::new("USD"),
            ..Default::default()
        },
    }
}

impl Debts {
    fn all(&self) -> HashMap<Uuid, Debt> {
        [&self.loan, &self.card, &self.phone, &self.lent, &self.dollars]
            .into_iter()
            .map(|d| (d.id, d.clone()))
            .collect()
    }
}

fn operation(
    amount: i64,
    kind: TransactionKind,
    on: &'static str,
    debt_id: Option<Uuid>,
    credit: Option<Uuid>,
) -> Transaction {
    entry_with(
        id(1),
        EntrySpec { kind, on, note: Some("Loan".into()), debt_id, credit_debt_id: credit, ..Default::default() },
        vec![part(id(2), money(amount), None)],
    )
    .transaction
}

fn spend(amount: i64, debt_id: Option<Uuid>) -> Transaction {
    operation(amount, TransactionKind::Expense, "2026-03-10", debt_id, None)
}

fn payment_line(amount: i64, debt: &Debt, kind: DebtEntryKind) -> DebtEntry {
    DebtRules::make_entry(NewDebtEntry {
        id: id(300),
        date: Some(day("2026-03-10")),
        group_name: Some("Monthly".into()),
        description: Some("Loan".into()),
        transaction_id: Some(id(1)),
        note: Some("kept".into()),
        ..NewDebtEntry::new(debt.id, kind, money(amount))
    })
}

fn journal(
    d: &Debts,
    lines: &[DebtEntry],
    before: &Transaction,
    after: &Transaction,
) -> Result<DebtJournalEdit, EditRefusal> {
    DebtRules::journal(lines, before, after, &d.all(), &CalendarContext::utc())
}

#[test]
fn aNewAmountIsTheNewAmountOfTheLineSignedByItsKind() {
    let d = debts();
    let line = payment_line(8_500, &d.loan, DebtEntryKind::Payment);
    let edit = journal(&d, std::slice::from_ref(&line), &spend(8_500, Some(d.loan.id)), &spend(8_000, Some(d.loan.id)))
        .unwrap();
    let mut expected = line;
    expected.amount_e4 = money(-8_000);
    assert_eq!(edit, DebtJournalEdit { upsert: vec![expected], delete: vec![] });
}

#[test]
fn aNewDayAndANewDebtMoveTheLineAndKeepEverythingElse() {
    let d = debts();
    let line = payment_line(8_500, &d.loan, DebtEntryKind::Payment);
    let after = operation(8_500, TransactionKind::Expense, "2026-04-02", Some(d.card.id), None);
    let edit = journal(&d, std::slice::from_ref(&line), &spend(8_500, Some(d.loan.id)), &after).unwrap();
    let mut expected = line;
    expected.debt_id = d.card.id;
    expected.date = Some(day("2026-04-02"));
    assert_eq!(edit, DebtJournalEdit { upsert: vec![expected], delete: vec![] });
    assert_eq!(edit.upsert[0].group_name.as_deref(), Some("Monthly"));
    assert_eq!(edit.upsert[0].note.as_deref(), Some("kept"));
}

#[test]
fn anEditThatLeavesTheMoneyAloneLeavesTheLineAlone() {
    let d = debts();
    let mut renamed = spend(8_500, Some(d.loan.id));
    renamed.note = Some("Another note".into());
    renamed.occurred_at = renamed.occurred_at.adding_seconds(3_600);
    let edit =
        journal(&d, &[payment_line(8_500, &d.loan, DebtEntryKind::Payment)], &spend(8_500, Some(d.loan.id)), &renamed)
            .unwrap();
    assert!(edit.is_empty());
}

#[test]
fn theDebtTakenAwayTakesTheLineAway() {
    let d = debts();
    let edit = journal(
        &d,
        &[payment_line(8_500, &d.loan, DebtEntryKind::Payment)],
        &spend(8_500, Some(d.loan.id)),
        &spend(8_500, None),
    )
    .unwrap();
    assert_eq!(edit, DebtJournalEdit { upsert: vec![], delete: vec![id(300)] });
}

/// A debt chosen in the editor for an ordinary expense gets the line the entry line would have
/// written; an operation that always pointed at its debt without one is not given one.
#[test]
fn aDebtChosenInTheEditGetsTheLineTheEntryLineWouldHaveWritten() {
    let d = debts();
    let edit = journal(&d, &[], &spend(8_500, None), &spend(8_500, Some(d.loan.id))).unwrap();
    assert_eq!(edit.upsert.len(), 1);
    assert_eq!(edit.upsert[0].debt_id, d.loan.id);
    assert_eq!(edit.upsert[0].kind, DebtEntryKind::Payment);
    assert_eq!(edit.upsert[0].amount_e4, money(-8_500));
    assert_eq!(edit.upsert[0].transaction_id, Some(id(1)));
    assert_eq!(edit.upsert[0].date, Some(day("2026-03-10")));

    let older = journal(&d, &[], &spend(8_500, Some(d.loan.id)), &spend(8_000, Some(d.loan.id))).unwrap();
    assert!(older.is_empty());
}

/// Money I gave on a debt owed to me grows it; turned into money that came back, the same
/// operation pays it.
#[test]
fn aChangeOfKindChangesWhetherTheMoneyGrowsOrPaysTheDebt() {
    let d = debts();
    let lending = payment_line(5_000, &d.lent, DebtEntryKind::Borrowed);
    let after = operation(5_000, TransactionKind::Reimbursement, "2026-03-10", Some(d.lent.id), None);
    let edit = journal(&d, &[lending], &spend(5_000, Some(d.lent.id)), &after).unwrap();
    assert_eq!(edit.upsert.iter().map(|e| e.kind).collect::<Vec<_>>(), vec![DebtEntryKind::Payment]);
    assert_eq!(edit.upsert.iter().map(|e| e.amount_e4).collect::<Vec<_>>(), vec![money(-5_000)]);
}

/// «В этом месяце больше платежей не будет» is the word of a payment only: a payment that closed
/// its term, edited into money that grows the debt, no longer closes anything.
#[test]
fn aLineThatStopsBeingAPaymentStopsClosingItsTerm() {
    let d = debts();
    let mut closing = payment_line(5_000, &d.loan, DebtEntryKind::Payment);
    closing.closes_term = true;
    let after = operation(5_000, TransactionKind::Income, "2026-03-10", Some(d.loan.id), None);
    let edit = journal(&d, &[closing], &spend(5_000, Some(d.loan.id)), &after).unwrap();
    assert_eq!(edit.upsert.iter().map(|e| e.kind).collect::<Vec<_>>(), vec![DebtEntryKind::Borrowed]);
    assert_eq!(edit.upsert.iter().map(|e| e.closes_term).collect::<Vec<_>>(), vec![false]);
}

#[test]
fn theOpeningLineOfAPurchaseOnCreditFollowsItsPrice() {
    let d = debts();
    let opening = DebtRules::credit_purchase_opening(
        &d.phone,
        money(60_000),
        Some(day("2026-03-10")),
        Some(id(1)),
        None,
        id(301),
    )
    .unwrap();
    let before = operation(60_000, TransactionKind::Expense, "2026-03-10", None, Some(d.phone.id));
    let after = operation(55_000, TransactionKind::Expense, "2026-03-10", None, Some(d.phone.id));
    let edit = journal(&d, &[opening], &before, &after).unwrap();
    assert_eq!(edit.upsert.iter().map(|e| e.id).collect::<Vec<_>>(), vec![id(301)]);
    assert_eq!(edit.upsert.iter().map(|e| e.amount_e4).collect::<Vec<_>>(), vec![money(55_000)]);
    assert_eq!(edit.upsert.iter().map(|e| e.kind).collect::<Vec<_>>(), vec![DebtEntryKind::Borrowed]);
}

#[test]
fn aDebtInAnotherCurrencyIsRefused() {
    let d = debts();
    let result = journal(
        &d,
        &[payment_line(8_500, &d.loan, DebtEntryKind::Payment)],
        &spend(8_500, Some(d.loan.id)),
        &spend(8_500, Some(d.dollars.id)),
    );
    assert_eq!(result, Err(EditRefusal::DebtCurrency));
}

/// The rule of the entry line and of the edit is one rule.
#[test]
fn whetherMoneyGrowsADebtDependsOnItsDirection() {
    let d = debts();
    assert!(DebtRules::operation_grows(TransactionKind::Expense, &d.lent));
    assert!(DebtRules::operation_grows(TransactionKind::Income, &d.loan));
    assert!(!DebtRules::operation_grows(TransactionKind::Expense, &d.loan));
    assert!(!DebtRules::operation_grows(TransactionKind::Reimbursement, &d.lent));
    // Money back on a debt I owe — a loan payment refunded — undoes a payment: the debt grows
    // back. On a debt owed to me money back pays it.
    assert!(DebtRules::operation_grows(TransactionKind::Refund, &d.loan));
    assert!(DebtRules::operation_grows(TransactionKind::Reimbursement, &d.loan));
    assert!(!DebtRules::operation_grows(TransactionKind::Refund, &d.lent));
    assert!(!DebtRules::operation_grows(TransactionKind::Income, &d.lent));
}
