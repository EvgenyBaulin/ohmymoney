//! Port of CoreAccountingTests/EditRefusalTests.swift: edits a refund or a partial money back
//! leans on, and edits of a count's difference.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::*;
use core_accounting::edit_refusal::{
    DifferenceEditRefusal, EditFacts, EditRefusal, LinkedEditRefusal, OperationEditError, OperationEditRule,
    RefundableRemainder,
};
use core_accounting::money_back::MoneyBack;
use core_accounting::operation_link::OperationLink;
use core_kit::model::{
    ForWhom, Quality, QualitySource, ReimbursementStatus, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{CurrencyCode, Decimal};

fn purchase() -> TransactionEntry {
    let c = StartingCategories::new();
    entry(id(1), vec![part(id(11), money(600), Some(c.groceries)), part(id(12), money(400), Some(c.groceries))])
}

fn refunded() -> EditFacts {
    EditFacts { refunded_by_part: HashMap::from([(id(11), money(200))]), ..Default::default() }
}

fn refusal(before: &TransactionEntry, after: &TransactionEntry, facts: &EditFacts) -> Option<LinkedEditRefusal> {
    match OperationEditRule::refusal(before, after, facts) {
        Some(OperationEditError::Linked(r)) => Some(r),
        _ => None,
    }
}

#[test]
fn aRefundedPartCannotGo() {
    let mut after = purchase();
    after.parts.remove(0);
    after.parts[0].amount_e4 = money(1000);
    assert_eq!(refusal(&purchase(), &after, &refunded()), Some(LinkedEditRefusal::RefundedPartRemoved));
}

#[test]
fn aRefundedPartCannotBeCheaperThanItsRefunds() {
    let mut after = purchase();
    after.parts[0].amount_e4 = money(150);
    after.parts[1].amount_e4 = money(850);
    assert_eq!(refusal(&purchase(), &after, &refunded()), Some(LinkedEditRefusal::RefundedPartReduced));
    after.parts[0].amount_e4 = money(200);
    after.parts[1].amount_e4 = money(800);
    assert_eq!(refusal(&purchase(), &after, &refunded()), None);
}

#[test]
fn whatARefundWasWorkedOutFromStays() {
    let mut dollars = purchase();
    dollars.transaction.currency = CurrencyCode::usd();
    assert_eq!(refusal(&purchase(), &dollars, &refunded()), Some(LinkedEditRefusal::RefundedPartChanged));
    let mut for_friend = purchase();
    for_friend.parts[0].reimbursable = true;
    for_friend.parts[0].reimbursement_status = Some(ReimbursementStatus::Expected);
    assert_eq!(refusal(&purchase(), &for_friend, &refunded()), Some(LinkedEditRefusal::RefundedPartChanged));
    let mut on_credit = purchase();
    on_credit.transaction.credit_debt_id = Some(id(201));
    assert_eq!(refusal(&purchase(), &on_credit, &refunded()), Some(LinkedEditRefusal::RefundedPartChanged));
    assert_eq!(refusal(&purchase(), &dollars, &EditFacts::default()), None);
}

#[test]
fn aPartSomeMoneyCameBackForKeepsItsMoney() {
    let dinner = entry(
        id(1),
        vec![
            part(id(11), money(1000), None),
            part_with(id(12), money(1500), PartSpec { reimbursable: true, debtor: Some(id(40)), ..Default::default() }),
        ],
    );
    let facts = EditFacts { linked_rub_by_part: HashMap::from([(id(12), money(700))]), ..Default::default() };
    let mut cheaper = dinner.clone();
    cheaper.parts[1].amount_e4 = money(1400);
    cheaper.parts[0].amount_e4 = money(1100);
    assert_eq!(refusal(&dinner, &cheaper, &facts), Some(LinkedEditRefusal::PartlyReturnedPartChanged));
    let mut mine = dinner.clone();
    mine.parts[1].reimbursable = false;
    mine.parts[1].reimbursement_status = None;
    assert_eq!(refusal(&dinner, &mine, &facts), Some(LinkedEditRefusal::PartlyReturnedPartChanged));
    let mut dollars = dinner.clone();
    dollars.transaction.currency = CurrencyCode::usd();
    assert_eq!(refusal(&dinner, &dollars, &facts), Some(LinkedEditRefusal::PartlyReturnedPartChanged));
    let mut renamed = dinner.clone();
    renamed.transaction.note = Some("dinner".into());
    assert_eq!(refusal(&dinner, &renamed, &facts), None);
}

#[test]
fn aNewRateMayLeaveAPartAtOrBelowWhatCameBack() {
    let mut dinner = entry(
        id(1),
        vec![part_with(id(12), money(50), PartSpec { reimbursable: true, debtor: Some(id(40)), ..Default::default() })],
    );
    dinner.transaction.currency = CurrencyCode::usd();
    dinner.transaction.rate = Some(Decimal::from(90));
    dinner.transaction.amount_rub_e4 = money(4500);
    dinner.parts[0].amount_rub_e4 = money(4500);
    let facts = EditFacts { linked_rub_by_part: HashMap::from([(id(12), money(1800))]), ..Default::default() };
    let rated = |rate: i64, rubles: i64| {
        let mut edited = dinner.clone();
        edited.transaction.rate = Some(Decimal::from(rate));
        edited.transaction.amount_rub_e4 = money(rubles);
        edited.parts[0].amount_rub_e4 = money(rubles);
        edited
    };
    assert_eq!(refusal(&dinner, &rated(30, 1500), &facts), None);
    assert_eq!(refusal(&dinner, &rated(36, 1800), &facts), None);
    assert_eq!(refusal(&dinner, &rated(92, 4600), &facts), None);
}

#[test]
fn aRefundGoesNoFurtherThanWhatIsLeftOfItsPurchase() {
    let refund = entry_with(
        id(2),
        EntrySpec { kind: TransactionKind::Refund, ..Default::default() },
        vec![TransactionPart {
            id: id(21),
            category_id: Some(StartingCategories::new().groceries),
            refund_of_part_id: Some(id(11)),
            ..TransactionPart::new(id(2), money(200))
        }],
    );
    let facts = EditFacts {
        refund_of: HashMap::from([(
            id(11),
            RefundableRemainder { remaining: money(400), currency: CurrencyCode::rub() },
        )]),
        ..Default::default()
    };
    let mut more = refund.clone();
    more.transaction.amount_e4 = money(400);
    more.parts[0].amount_e4 = money(400);
    assert_eq!(refusal(&refund, &more, &facts), None);
    more.transaction.amount_e4 = money(401);
    more.parts[0].amount_e4 = money(401);
    assert_eq!(refusal(&refund, &more, &facts), Some(LinkedEditRefusal::LinkedRefundChanged));
    let mut dollars = refund.clone();
    dollars.transaction.currency = CurrencyCode::usd();
    assert_eq!(refusal(&refund, &dollars, &facts), Some(LinkedEditRefusal::LinkedRefundChanged));
    let mut expense = refund.clone();
    expense.transaction.kind = TransactionKind::Expense;
    assert_eq!(refusal(&refund, &expense, &facts), Some(LinkedEditRefusal::LinkedRefundChanged));
}

#[test]
fn aRemainderWrittenOffIsNotEditedInPlace() {
    let mut write_off = entry(id(3), vec![part(id(31), money(800), None)]);
    write_off.transaction.external_id = Some(MoneyBack::write_off_key(id(12), id(3)));
    let mut cheaper = write_off.clone();
    cheaper.transaction.amount_e4 = money(700);
    cheaper.parts[0].amount_e4 = money(700);
    assert_eq!(
        OperationEditRule::refusal(&write_off, &cheaper, &EditFacts::default()),
        Some(OperationEditError::Edit(EditRefusal::SettledReimbursement))
    );
}

fn difference() -> TransactionEntry {
    let mut lost = entry(id(1), vec![part(id(11), money(8_000), Some(StartingCategories::new().other))]);
    lost.transaction.external_id =
        Some(OperationLink::ReconciledBalance { reconciliation: id(6), balance: id(7) }.external_id());
    lost.transaction.payment_method_id = Some(id(300));
    lost
}

fn system_facts() -> EditFacts {
    let c = StartingCategories::new();
    EditFacts {
        system_categories: HashSet::from([c.goals, c.goals_trip, c.loans, c.loans_car, c.surcharges, c.unknown]),
        ..Default::default()
    }
}

fn difference_refusal(after: &TransactionEntry) -> Option<DifferenceEditRefusal> {
    match OperationEditRule::refusal(&difference(), after, &system_facts()) {
        Some(OperationEditError::Difference(r)) => Some(r),
        _ => None,
    }
}

#[test]
fn aDifferenceOperationKeepsItsMoney() {
    let c = StartingCategories::new();
    let edit = |change: &dyn Fn(&mut TransactionEntry)| {
        let mut e = difference();
        change(&mut e);
        e
    };
    let changes = [
        edit(&|e| {
            e.transaction.amount_e4 = money(5_000);
            e.parts[0].amount_e4 = money(5_000);
        }),
        edit(&|e| e.transaction.kind = TransactionKind::Income),
        edit(&|e| e.transaction.payment_method_id = Some(id(301))),
        edit(&|e| e.transaction.currency = CurrencyCode::usd()),
        edit(&|e| e.transaction.occurred_at = e.transaction.occurred_at.adding_seconds(3_600)),
        edit(&|e| {
            e.transaction.account_currency = Some(CurrencyCode::usd());
            e.transaction.account_amount_e4 = Some(money(90));
        }),
        edit(&|e| e.transaction.debt_id = Some(id(400))),
    ];
    for changed in &changes {
        assert_eq!(difference_refusal(changed), Some(DifferenceEditRefusal::ReconciliationDifference));
    }
    let owners = edit(&|e| {
        e.transaction.note = Some("lost at the market".into());
        e.parts[0].category_id = Some(c.groceries);
        e.parts[0].for_whom = ForWhom::Family;
        e.parts[0].quality = Some(Quality::Bad);
        e.parts[0].quality_source = Some(QualitySource::Manual);
    });
    assert_eq!(OperationEditRule::refusal(&difference(), &owners, &system_facts()), None);
}

#[test]
fn aDifferenceCannotMoveIntoGoals() {
    let c = StartingCategories::new();
    for target in [c.goals, c.goals_trip, c.loans, c.loans_car, c.unknown] {
        let mut filed = difference();
        filed.parts[0].category_id = Some(target);
        assert_eq!(difference_refusal(&filed), Some(DifferenceEditRefusal::ReconciliationDifference));
    }
    let mut goal = difference();
    goal.parts[0].goal_id = Some(id(500));
    assert_eq!(difference_refusal(&goal), Some(DifferenceEditRefusal::ReconciliationDifference));
    let mut old = difference();
    old.parts[0].category_id = Some(c.unknown);
    let mut noted = old.clone();
    noted.transaction.note = Some("cash".into());
    assert_eq!(OperationEditRule::refusal(&old, &noted, &system_facts()), None);
}

#[test]
fn anyOtherOperationIsNotAsked() {
    let mut plain = difference();
    plain.transaction.external_id = None;
    let mut moved = plain.clone();
    moved.transaction.payment_method_id = Some(id(301));
    moved.parts[0].category_id = Some(StartingCategories::new().goals_trip);
    assert_eq!(OperationEditRule::difference_refusal(&plain, &moved, &system_facts().system_categories), None);
}
