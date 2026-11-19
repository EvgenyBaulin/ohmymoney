//! Port of CoreAccountingTests/KindFieldsTests.swift: which fields each kind of operation has,
//! and what becomes of the others.
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeSet, HashMap};

use common::*;
use core_accounting::category_tree::CategoryTree;
use core_accounting::kind_fields::{KindFields, OperationField as F};
use core_kit::model::{
    ForWhom, PartDraft, Quality, ReimbursementStatus, TransactionDraft, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CurrencyCode, Money, MonthKey};

fn none() -> CategoryTree {
    CategoryTree::new(&[])
}

fn fields(kind: TransactionKind) -> BTreeSet<F> {
    KindFields::fields(kind)
}

#[test]
fn incomeHasNoneOfTheCutsOfSpending() {
    let income = fields(TransactionKind::Income);
    for field in [F::Place, F::Event, F::ForWhom, F::ForPerson, F::Reimbursable, F::Credit] {
        assert!(!income.contains(&field), "{field:?}");
    }
    for field in [F::Account, F::AccountCharge, F::Category, F::PeriodMonth, F::Split] {
        assert!(income.contains(&field), "{field:?}");
    }
}

#[test]
fn aRefundHasWhatAPurchaseHasButCreditAndDebts() {
    let expense = fields(TransactionKind::Expense);
    let refund = fields(TransactionKind::Refund);
    assert!(!refund.contains(&F::Credit));
    assert!(!refund.contains(&F::Debt));
    assert!(refund.contains(&F::RefundOf));
    let rest: BTreeSet<F> =
        expense.into_iter().filter(|f| ![F::Credit, F::Debt, F::Debtor, F::Cashback].contains(f)).collect();
    assert!(rest.is_subset(&refund));
}

/// Only a purchase has a cashback of its own: income, a refund and money back have none.
#[test]
fn cashbackOnlyOnExpense() {
    for kind in TransactionKind::ALL.iter().copied() {
        assert_eq!(fields(kind).contains(&F::Cashback), kind == TransactionKind::Expense, "{kind:?}");
    }
}

/// A contribution to a goal moves no card money: it earns nothing.
#[test]
fn goalOnlyHasNoCashback() {
    assert!(!KindFields::fields_goal_only(TransactionKind::Expense, true).contains(&F::Cashback));
    assert!(KindFields::fields_goal_only(TransactionKind::Expense, true).contains(&F::Card));
}

/// A purchase, income and a refund name the card that paid or took the money; money back is money
/// from a person onto an account and names none.
#[test]
fn cardWhereverTheAccountIs() {
    assert!(fields(TransactionKind::Expense).contains(&F::Card));
    assert!(fields(TransactionKind::Income).contains(&F::Card));
    assert!(fields(TransactionKind::Refund).contains(&F::Card));
    assert!(!fields(TransactionKind::Reimbursement).contains(&F::Card));
}

/// A draft that turns into income loses its cashback; its card stays. A draft that turns into
/// money back loses its card too.
#[test]
fn strippedDropsCashbackOfIncome() {
    let c = StartingCategories::new();
    let cashback = Money::new(money(35), CurrencyCode::rub());
    let stripped = |d: &TransactionDraft| KindFields::stripped(d, &HashMap::new(), &c.tree).0;
    let mut draft = TransactionDraft {
        kind: TransactionKind::Income,
        amount: money(5000),
        payment_method_id: Some(id(1)),
        parts: vec![PartDraft { category_id: Some(c.salary), amount: money(5000), ..Default::default() }],
        card_id: Some(id(2)),
        cashback: Some(cashback.clone()),
        ..Default::default()
    };
    let s = stripped(&draft);
    assert_eq!(s.cashback, None);
    assert_eq!(s.card_id, Some(id(2)));
    draft.kind = TransactionKind::Reimbursement;
    assert_eq!(stripped(&draft).card_id, None);
    draft.kind = TransactionKind::Expense;
    draft.parts = vec![PartDraft { category_id: Some(c.groceries), amount: money(5000), ..Default::default() }];
    assert_eq!(stripped(&draft).cashback, Some(cashback));
    draft.parts = vec![PartDraft { category_id: Some(c.goals_trip), amount: money(5000), ..Default::default() }];
    assert_eq!(stripped(&draft).cashback, None);
}

#[test]
fn moneyBackIsMoneyFromAPersonOntoAnAccount() {
    assert_eq!(
        fields(TransactionKind::Reimbursement),
        BTreeSet::from([F::Account, F::AccountCharge, F::FromPerson, F::Debt, F::Note])
    );
}

#[test]
fn anOperationOnlyForGoalsIsChargedNothing() {
    assert!(!KindFields::fields_goal_only(TransactionKind::Expense, true).contains(&F::AccountCharge));
    assert!(KindFields::fields_goal_only(TransactionKind::Expense, true).contains(&F::Account));
    assert!(KindFields::fields_goal_only(TransactionKind::Expense, false).contains(&F::AccountCharge));
}

/// «+5000 для мамы»: income of 5 000, and «для мамы» goes to the note.
#[test]
fn whatIncomeCannotHaveGoesToTheNote() {
    let c = StartingCategories::new();
    let draft = TransactionDraft {
        kind: TransactionKind::Income,
        currency: CurrencyCode::rub(),
        amount: money(5000),
        place_id: Some(id(51)),
        credit_debt_id: Some(id(200)),
        period_month: Some(MonthKey { year: 2026, month: 3 }),
        parts: vec![PartDraft {
            category_id: Some(c.salary),
            amount: money(5000),
            for_whom: ForWhom::Family,
            for_person_id: Some(id(60)),
            event_id: Some(id(70)),
            ..Default::default()
        }],
        ..Default::default()
    };
    let words = HashMap::from([
        (F::ForPerson, vec!["для".to_string(), "мамы".to_string()]),
        (F::Category, vec!["зарплата".to_string()]),
    ]);
    let (stripped, to_note) = KindFields::stripped(&draft, &words, &c.tree);
    assert_eq!(to_note, vec!["для".to_string(), "мамы".to_string()]);
    assert_eq!(stripped.place_id, None);
    assert_eq!(stripped.credit_debt_id, None);
    assert_eq!(stripped.period_month, Some(MonthKey { year: 2026, month: 3 }));
    assert_eq!(stripped.parts[0].for_whom, ForWhom::Me);
    assert_eq!(stripped.parts[0].for_person_id, None);
    assert_eq!(stripped.parts[0].event_id, None);
    assert_eq!(stripped.parts[0].category_id, Some(c.salary));
}

/// The person money came back from is the person of its part: it stays.
#[test]
fn moneyBackKeepsItsPerson() {
    let c = StartingCategories::new();
    let draft = TransactionDraft {
        kind: TransactionKind::Reimbursement,
        amount: money(700),
        place_id: Some(id(51)),
        parts: vec![PartDraft {
            category_id: Some(c.groceries),
            quality: Some(Quality::Good),
            amount: money(700),
            for_person_id: Some(id(40)),
            reimbursable: true,
            debtor_person_id: Some(id(41)),
            event_id: Some(id(70)),
            goal_id: Some(id(80)),
            ..Default::default()
        }],
        ..Default::default()
    };
    let stripped = KindFields::stripped(&draft, &HashMap::new(), &c.tree).0;
    assert_eq!(stripped.parts[0].for_person_id, Some(id(40)));
    assert_eq!(stripped.place_id, None);
    assert_eq!(stripped.parts[0].event_id, None);
    assert_eq!(stripped.parts[0].goal_id, None);
    assert_eq!(stripped.parts[0].debtor_person_id, None);
    assert!(!stripped.parts[0].reimbursable);
    assert_eq!(stripped.parts[0].category_id, None);
    assert_eq!(stripped.parts[0].quality, None);
}

#[test]
fn moneyBackIsNeverSplit() {
    let draft = TransactionDraft {
        kind: TransactionKind::Reimbursement,
        amount: money(700),
        parts: vec![
            PartDraft { amount: money(500), for_person_id: Some(id(40)), ..Default::default() },
            PartDraft { amount: money(200), ..Default::default() },
        ],
        ..Default::default()
    };
    let stripped = KindFields::stripped(&draft, &HashMap::new(), &none()).0;
    assert_eq!(stripped.parts.len(), 1);
    assert_eq!(stripped.parts[0].amount, money(700));
    assert_eq!(stripped.parts[0].for_person_id, Some(id(40)));
}

#[test]
fn aContributionToAGoalHasNoCharge() {
    let c = StartingCategories::new();
    let draft = TransactionDraft {
        kind: TransactionKind::Expense,
        currency: CurrencyCode::usd(),
        amount: money(100),
        payment_method_id: Some(id(1)),
        account_currency: Some(CurrencyCode::rub()),
        account_amount: Some(money(9500)),
        parts: vec![PartDraft { category_id: Some(c.goals_trip), amount: money(100), ..Default::default() }],
        ..Default::default()
    };
    let stripped = KindFields::stripped(&draft, &HashMap::new(), &c.tree).0;
    assert_eq!(stripped.account_currency, None);
    assert_eq!(stripped.account_amount, None);
    assert_eq!(stripped.payment_method_id, Some(id(1)));
}

#[test]
fn aPurchaseKeepsEverything() {
    let c = StartingCategories::new();
    let draft = TransactionDraft {
        kind: TransactionKind::Expense,
        amount: money(700),
        place_id: Some(id(51)),
        credit_debt_id: Some(id(200)),
        parts: vec![PartDraft {
            category_id: Some(c.groceries),
            amount: money(700),
            for_whom: ForWhom::Friends,
            for_person_id: Some(id(40)),
            reimbursable: true,
            debtor_person_id: Some(id(41)),
            event_id: Some(id(70)),
            ..Default::default()
        }],
        ..Default::default()
    };
    let words = HashMap::from([(F::Place, vec!["в".to_string(), "кафе".to_string()])]);
    let (stripped, to_note) = KindFields::stripped(&draft, &words, &c.tree);
    assert_eq!(stripped, draft);
    assert!(to_note.is_empty());
}

/// Income stored with a place, an event and a person keeps them in the database; the rules read it
/// without them.
#[test]
fn incomeIsReadWithoutWhatItCannotHave() {
    let c = StartingCategories::new();
    let stored_part = TransactionPart {
        id: id(11),
        transaction_id: id(1),
        category_id: Some(c.salary),
        for_whom: ForWhom::Family,
        for_person_id: Some(id(60)),
        reimbursable: true,
        debtor_person_id: Some(id(61)),
        reimbursement_status: Some(ReimbursementStatus::Expected),
        event_id: Some(id(70)),
        ..TransactionPart::new(id(1), money(5000))
    };
    let mut with_place = entry_with(
        id(1),
        EntrySpec { kind: TransactionKind::Income, credit_debt_id: Some(id(200)), ..Default::default() },
        vec![stored_part],
    );
    with_place.transaction.place_id = Some(id(51));
    let masked = KindFields::masked(&with_place).into_owned();
    assert_eq!(masked.transaction.place_id, None);
    assert_eq!(masked.transaction.credit_debt_id, None);
    assert_eq!(masked.parts[0].for_whom, ForWhom::Me);
    assert_eq!(masked.parts[0].for_person_id, None);
    assert_eq!(masked.parts[0].debtor_person_id, None);
    assert_eq!(masked.parts[0].event_id, None);
    assert!(!masked.parts[0].reimbursable);
    assert_eq!(masked.parts[0].reimbursement_status, None);
    assert_eq!(masked.parts[0].category_id, Some(c.salary));
    assert_eq!(masked.parts[0].amount_e4, money(5000));
}

#[test]
fn everyOtherKindIsReadAsStored() {
    let friends = part_with(
        id(11),
        money(100),
        PartSpec { for_whom: ForWhom::Friends, reimbursable: true, ..Default::default() },
    );
    let refund = entry_with(id(1), EntrySpec { kind: TransactionKind::Refund, ..Default::default() }, vec![friends]);
    let back = entry_with(
        id(2),
        EntrySpec { kind: TransactionKind::Reimbursement, ..Default::default() },
        vec![part(id(21), money(100), None)],
    );
    assert_eq!(*KindFields::masked(&refund), refund);
    assert_eq!(*KindFields::masked(&back), back);
    let _ = AmountE4::ZERO;
}
