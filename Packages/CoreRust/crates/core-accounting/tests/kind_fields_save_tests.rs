//! Port of CoreAccountingTests/KindFieldsSaveTests.swift: what the save writes is the draft
//! without the fields its kind lacks, while the ↓ panel decides whether «Сохранить» is allowed on
//! the draft as it is. Taking fields away must never turn a draft the panel let through into one
//! the rules refuse.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::dice::MoneyDice;
use common::*;
use core_accounting::category_tree::CategoryTree;
use core_accounting::kind_fields::{KindFields, OperationField};
use core_accounting::split_validator::{SplitProblem, SplitValidator};
use core_kit::model::{ForWhom, PartDraft, Quality, ReimbursementStatus, TransactionDraft, TransactionKind};
use core_kit::{AmountE4, CurrencyCode, Decimal, MonthKey};

/// The problems that stop a save, as the ↓ panel reads them: a missing category is none — an
/// operation may stay uncategorised.
fn blocking(draft: &TransactionDraft, c: &StartingCategories) -> Vec<SplitProblem> {
    SplitValidator::validate(draft, &c.tree)
        .problems
        .into_iter()
        .filter(|p| !matches!(p, SplitProblem::CategoryMissing(_)))
        .collect()
}

/// A draft of `kind` the owner could put together in the panel: categories of its own kind, a goal
/// part filed under the goal's subcategory, a part «за другого» naming who pays it back, and every
/// other field at random.
fn plausible(kind: TransactionKind, dice: &mut MoneyDice, c: &StartingCategories) -> TransactionDraft {
    let count = if kind == TransactionKind::Reimbursement { dice.int(1, 2) } else { dice.int(1, 3) };
    let mut parts = Vec::new();
    for index in 0..count as u64 {
        let mut part = PartDraft { id: id(10 + index), amount: dice.amount(900), ..Default::default() };
        match kind {
            TransactionKind::Income => part.category_id = Some(dice.pick(&[c.salary, c.bonus])),
            TransactionKind::Expense | TransactionKind::Refund => {
                if dice.chance(25) {
                    part.category_id = Some(c.goals_trip);
                    part.goal_id = Some(id(600));
                } else {
                    part.category_id = Some(dice.pick(&[c.groceries, c.fuel, c.education]));
                }
            }
            TransactionKind::Reimbursement => part.for_person_id = Some(id(300)),
        }
        if dice.chance(40) {
            part.event_id = Some(id(400));
        }
        if dice.chance(40) {
            part.for_whom = dice.pick(&[ForWhom::Partner, ForWhom::Friends, ForWhom::Family, ForWhom::Other]);
        }
        if kind != TransactionKind::Reimbursement && dice.chance(30) {
            part.for_person_id = Some(id(302));
        }
        if dice.chance(35) {
            part.reimbursable = true;
            part.debtor_person_id = Some(id(301));
            part.reimbursement_status = Some(ReimbursementStatus::Expected);
        }
        if kind == TransactionKind::Refund && dice.chance(50) {
            part.refund_of_part_id = Some(id(700 + index));
        }
        parts.push(part);
    }
    let currency = dice.pick(&[CurrencyCode::rub(), CurrencyCode::usd()]);
    let place = if dice.chance(50) { Some(id(500)) } else { None };
    let account_currency = if dice.chance(50) { Some(CurrencyCode::rub()) } else { None };
    let period_month =
        if kind == TransactionKind::Income && dice.chance(30) { Some(MonthKey { year: 2026, month: 2 }) } else { None };
    let debt = if dice.chance(10) { Some(id(200)) } else { None };
    let credit = if kind == TransactionKind::Expense && dice.chance(10) { Some(id(201)) } else { None };
    TransactionDraft {
        kind,
        occurred_at: moment("2026-03-02"),
        currency,
        amount: AmountE4::sum(parts.iter().map(|p| p.amount)),
        rate: Some(Decimal::from(90)),
        place_id: place,
        payment_method_id: Some(id(1)),
        account_currency,
        account_amount: None,
        period_month,
        debt_id: debt,
        credit_debt_id: credit,
        parts,
        ..Default::default()
    }
}

/// A draft of any kind that the panel lets through is still accepted after the fields its kind
/// lacks are taken away: stripping never leaves a part «за другого» without the person who pays it
/// back, nor a goal part without its goal.
#[test]
fn aStrippedDraftOfAnyKindSavesWhenTheDraftDid() {
    let c = StartingCategories::new();
    for seed in 1..=60u64 {
        let mut dice = MoneyDice::new(seed);
        for kind in TransactionKind::ALL.iter().copied() {
            let mut draft = plausible(kind, &mut dice, &c);
            if draft.account_currency.is_some() {
                draft.account_amount = Some(dice.amount(90_000));
            }
            if !blocking(&draft, &c).is_empty() {
                continue;
            }
            let stripped = KindFields::stripped(&draft, &HashMap::new(), &c.tree).0;
            assert!(blocking(&stripped, &c).is_empty(), "seed {seed}, {kind:?}: {:?}", blocking(&stripped, &c));
        }
    }
}

/// A refund of something bought for Аня — «за другого» with Аня as the one who pays it back: the
/// refund has everything a purchase has except credit, so it keeps Аня. Without her the refund
/// would be written as a part «за другого» that names nobody, which every later edit refuses with
/// «нужен тот, кто вернёт».
#[test]
fn aRefundForSomebodyElseKeepsWhoPaysItBack() {
    let c = StartingCategories::new();
    let draft = TransactionDraft {
        kind: TransactionKind::Refund,
        occurred_at: moment("2026-03-02"),
        amount: money(500),
        payment_method_id: Some(id(1)),
        parts: vec![PartDraft {
            category_id: Some(c.groceries),
            amount: money(500),
            for_whom: ForWhom::Friends,
            reimbursable: true,
            debtor_person_id: Some(id(301)),
            reimbursement_status: Some(ReimbursementStatus::Expected),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(blocking(&draft, &c).is_empty());
    let words = HashMap::from([(OperationField::Debtor, vec!["Аня".to_string()])]);
    let (stripped, to_note) = KindFields::stripped(&draft, &words, &CategoryTree::new(&[]));
    assert_eq!(stripped.parts.iter().map(|p| p.debtor_person_id).collect::<Vec<_>>(), vec![Some(id(301))]);
    assert_eq!(stripped.parts.iter().map(|p| p.reimbursable).collect::<Vec<_>>(), vec![true]);
    assert_eq!(
        stripped.parts.iter().map(|p| p.reimbursement_status).collect::<Vec<_>>(),
        vec![Some(ReimbursementStatus::Expected)]
    );
    assert!(to_note.is_empty());
    assert!(blocking(&stripped, &c).is_empty());
    assert!(KindFields::fields(TransactionKind::Refund).contains(&OperationField::Debtor));
}

/// The table of fields: a refund has what a purchase has, less credit, a payment on a debt and a
/// cashback of its own, plus the purchase part it takes back from.
#[test]
fn aRefundHasWhatAPurchaseHasButCreditAndDebt() {
    let purchase = KindFields::fields(TransactionKind::Expense);
    let refund = KindFields::fields(TransactionKind::Refund);
    let mut expected: std::collections::BTreeSet<OperationField> = purchase
        .into_iter()
        .filter(|f| ![OperationField::Credit, OperationField::Debt, OperationField::Cashback].contains(f))
        .collect();
    expected.insert(OperationField::RefundOf);
    assert_eq!(expected, refund);
}

/// Money back is one part. Two parts naming two people — the line and the panel never make such a
/// draft — become one part of the first person: the kind has one person it came from. The second
/// person's words stay where they were typed, since the field is one the kind has.
#[test]
fn aMoneyBackOfTwoPeopleKeepsTheFirst() {
    let draft = TransactionDraft {
        kind: TransactionKind::Reimbursement,
        occurred_at: moment("2026-03-02"),
        amount: money(700),
        payment_method_id: Some(id(1)),
        parts: vec![
            PartDraft { id: id(10), amount: money(300), for_person_id: Some(id(300)), ..Default::default() },
            PartDraft { id: id(11), amount: money(400), for_person_id: Some(id(301)), ..Default::default() },
        ],
        ..Default::default()
    };
    let (stripped, to_note) = KindFields::stripped(&draft, &HashMap::new(), &CategoryTree::new(&[]));
    assert_eq!(stripped.parts.iter().map(|p| p.id).collect::<Vec<_>>(), vec![id(10)]);
    assert_eq!(stripped.parts.iter().map(|p| p.for_person_id).collect::<Vec<_>>(), vec![Some(id(300))]);
    assert_eq!(stripped.parts.iter().map(|p| p.amount).collect::<Vec<_>>(), vec![money(700)]);
    assert!(to_note.is_empty());
    let _ = Quality::Good;
}
