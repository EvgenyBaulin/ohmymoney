//! Port of CoreAccountingTests/OperationEditRuleTests.swift: what an edit of one operation may
//! not do.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::edit_refusal::{EditRefusal, OperationEditRule};
use core_accounting::reimbursement_resolver::ReimbursementCompanions;
use core_kit::CurrencyCode;
use core_kit::model::{ForWhom, ReimbursementStatus, TransactionEntry, TransactionKind};

fn reimbursement(amount: i64, note: Option<&str>) -> TransactionEntry {
    entry_with(
        id(1),
        EntrySpec { kind: TransactionKind::Reimbursement, note: note.map(String::from), ..Default::default() },
        vec![part(id(2), money(amount), None)],
    )
}

fn refusal(before: &TransactionEntry, after: &TransactionEntry, settles: bool) -> Option<EditRefusal> {
    OperationEditRule::refusal_settles(before, after, settles)
}

#[test]
fn theMoneyOfAReimbursementThatSettledPartsStaysAsItWasWorkedOut() {
    let before = reimbursement(1_500, None);
    assert_eq!(refusal(&before, &reimbursement(1_400, None), true), Some(EditRefusal::SettledReimbursement));
    let mut income = before.clone();
    income.transaction.kind = TransactionKind::Income;
    assert_eq!(refusal(&before, &income, true), Some(EditRefusal::SettledReimbursement));
    let mut dollars = before.clone();
    dollars.transaction.currency = CurrencyCode::usd();
    assert_eq!(refusal(&before, &dollars, true), Some(EditRefusal::SettledReimbursement));
    assert_eq!(refusal(&before, &reimbursement(1_500, Some("cash")), true), None);
    assert_eq!(refusal(&before, &reimbursement(1_400, None), false), None);
}

#[test]
fn theSurplusAndTheShortfallOfAReimbursementKeepTheirMoneyToo() {
    let mut shortfall = entry(id(3), vec![part(id(4), money(200), None)]);
    shortfall.transaction.external_id = Some(ReimbursementCompanions::shortfall_key(id(1), id(5)));
    let mut changed = shortfall.clone();
    changed.transaction.amount_e4 = money(100);
    changed.parts[0].amount_e4 = money(100);
    assert_eq!(refusal(&shortfall, &changed, false), Some(EditRefusal::SettledReimbursement));
    let mut surplus = entry_with(
        id(6),
        EntrySpec { kind: TransactionKind::Income, ..Default::default() },
        vec![part(id(7), money(300), None)],
    );
    surplus.transaction.external_id = Some(ReimbursementCompanions::surplus_key(id(1)));
    assert!(OperationEditRule::is_companion(&surplus.transaction));
    assert!(!OperationEditRule::is_companion(&reimbursement(1_500, None).transaction));
}

fn dinner(status: ReimbursementStatus) -> TransactionEntry {
    entry(
        id(1),
        vec![
            part(id(11), money(600), None),
            part_with(
                id(12),
                money(400),
                PartSpec { reimbursable: true, status: Some(status), debtor: Some(id(50)), ..Default::default() },
            ),
        ],
    )
}

#[test]
fn aPartAReimbursementClosedIsNotTakenAway() {
    let without_their_half = |entry: &TransactionEntry| {
        let mut changed = entry.clone();
        changed.parts.pop();
        changed.parts[0].amount_e4 = money(1_000);
        changed
    };
    let closed = dinner(ReimbursementStatus::Returned);
    assert_eq!(refusal(&closed, &without_their_half(&closed), false), Some(EditRefusal::ClosedPartRemoved));
    for status in [ReimbursementStatus::Expected, ReimbursementStatus::WrittenOff] {
        let open = dinner(status);
        assert_eq!(refusal(&open, &without_their_half(&open), false), None);
    }
    let mut renamed = closed.clone();
    renamed.parts[1].note = Some("their half".into());
    assert_eq!(refusal(&closed, &renamed, false), None);
}

#[test]
fn theMoneyOfAPartAReimbursementClosedStaysAsItWas() {
    let closed = dinner(ReimbursementStatus::Returned);
    let mut unticked = closed.clone();
    unticked.parts[1].reimbursable = false;
    unticked.parts[1].reimbursement_status = None;
    let mut resized = closed.clone();
    resized.parts[0].amount_e4 = money(700);
    resized.parts[1].amount_e4 = money(300);
    let mut dollars = closed.clone();
    dollars.transaction.currency = CurrencyCode::usd();
    let mut income = closed.clone();
    income.transaction.kind = TransactionKind::Income;
    for changed in [unticked, resized, dollars, income] {
        assert_eq!(refusal(&closed, &changed, false), Some(EditRefusal::ClosedPartChanged));
    }
    let mut for_family = closed.clone();
    for_family.parts[1].for_whom = ForWhom::Family;
    for_family.parts[0].note = Some("mine".into());
    for_family.transaction.note = Some("dinner".into());
    assert_eq!(refusal(&closed, &for_family, false), None);
    let open = dinner(ReimbursementStatus::Expected);
    let mut open_unticked = open.clone();
    open_unticked.parts[1].reimbursable = false;
    open_unticked.parts[1].reimbursement_status = None;
    assert_eq!(refusal(&open, &open_unticked, false), None);
}
