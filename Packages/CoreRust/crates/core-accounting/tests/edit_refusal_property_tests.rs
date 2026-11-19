//! Port of CoreAccountingTests/EditRefusalPropertyTests.swift: edits that refunds and money back
//! lean on, on random operations.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::dice::MoneyDice;
use common::*;
use core_accounting::edit_refusal::{EditFacts, OperationEditRule};
use core_kit::model::{
    ForWhom, Quality, ReimbursementStatus, Transaction, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CurrencyCode};

struct Case {
    purchase: TransactionEntry,
    facts: EditFacts,
}

fn random_case(dice: &mut MoneyDice) -> Case {
    let groceries = StartingCategories::new().groceries;
    let mut parts = Vec::new();
    let mut refunded = HashMap::new();
    let mut linked = HashMap::new();
    let count = dice.int(2, 3) as u64;
    for index in 0..count {
        let amount = dice.amount(5000);
        let for_others = dice.chance(40);
        let part = TransactionPart {
            id: id(10 + index),
            category_id: Some(groceries),
            for_whom: if for_others { ForWhom::Friends } else { ForWhom::Me },
            reimbursable: for_others,
            debtor_person_id: for_others.then_some(id(300)),
            reimbursement_status: for_others.then_some(ReimbursementStatus::Expected),
            ..TransactionPart::new(id(1), amount)
        };
        if for_others {
            if dice.chance(60) {
                linked.insert(part.id, AmountE4::new(dice.int(1, amount.raw - 1)));
            }
        } else if dice.chance(60) {
            refunded.insert(part.id, AmountE4::new(dice.int(1, amount.raw)));
        }
        parts.push(part);
    }
    let purchase = TransactionEntry {
        transaction: Transaction {
            id: id(1),
            payment_method_id: Some(id(1)),
            ..Transaction::new(
                TransactionKind::Expense,
                moment("2026-03-02"),
                CurrencyCode::rub(),
                AmountE4::sum(parts.iter().map(|p| p.amount_e4)),
            )
        },
        parts,
    };
    Case { purchase, facts: EditFacts { linked_rub_by_part: linked, refunded_by_part: refunded, ..Default::default() } }
}

#[test]
fn whatDoesNotTouchTheMoneyIsNeverRefused() {
    let c = StartingCategories::new();
    for seed in 1..=80u64 {
        let mut dice = MoneyDice::new(seed);
        let random = random_case(&mut dice);
        let mut after = random.purchase.clone();
        after.transaction.note = Some("edited".into());
        after.transaction.place_id = Some(id(500));
        after.transaction.payment_method_id = Some(id(2));
        after.transaction.occurred_at = moment("2026-04-15");
        for part in after.parts.iter_mut() {
            part.category_id = Some(c.fuel);
            part.quality = Some(Quality::Bad);
            part.event_id = Some(id(400));
            if !part.reimbursable {
                part.for_whom = ForWhom::Partner;
            }
        }
        assert_eq!(OperationEditRule::refusal(&random.purchase, &after, &random.facts), None, "seed {seed}");
    }
}

#[test]
fn whatARefundOrMoneyBackLeansOnIsKept() {
    for seed in 1..=80u64 {
        let mut dice = MoneyDice::new(seed);
        let random = random_case(&mut dice);
        let facts = &random.facts;
        let leans = |part: &TransactionPart| {
            facts.refunded_by_part.get(&part.id).is_some_and(|a| a.raw > 0)
                || facts.linked_rub_by_part.get(&part.id).is_some_and(|a| a.raw > 0)
        };
        let Some(index) = random.purchase.parts.iter().position(leans) else { continue };
        let target = random.purchase.parts[index].clone();
        let refunded_amount = facts.refunded_by_part.get(&target.id).copied().unwrap_or_default();
        let mut edits = Vec::new();
        let mut gone = random.purchase.clone();
        gone.parts.remove(index);
        edits.push(gone);
        let mut currency = random.purchase.clone();
        currency.transaction.currency = CurrencyCode::usd();
        edits.push(currency);
        let mut kind = random.purchase.clone();
        kind.transaction.kind = TransactionKind::Income;
        edits.push(kind);
        if refunded_amount.raw > 0 {
            let mut cheaper = random.purchase.clone();
            cheaper.parts[index].amount_e4 = AmountE4::new(refunded_amount.raw - 1);
            edits.push(cheaper);
            let mut credit = random.purchase.clone();
            credit.transaction.credit_debt_id = Some(id(201));
            edits.push(credit);
        } else {
            let mut other = random.purchase.clone();
            other.parts[index].amount_e4 = AmountE4::new(target.amount_e4.raw + 100);
            edits.push(other);
            let mut mine = random.purchase.clone();
            mine.parts[index].reimbursable = false;
            edits.push(mine);
        }
        for edit in &edits {
            assert!(OperationEditRule::refusal(&random.purchase, edit, facts).is_some(), "seed {seed}");
        }
        if refunded_amount.raw > 0 {
            let mut same = random.purchase.clone();
            same.parts[index].amount_e4 = refunded_amount;
            let may_grow =
                random.purchase.parts.iter().all(|p| facts.linked_rub_by_part.get(&p.id).is_none_or(|a| a.raw == 0));
            if may_grow {
                assert_eq!(OperationEditRule::refusal(&random.purchase, &same, facts), None, "seed {seed}");
            }
        }
    }
}
