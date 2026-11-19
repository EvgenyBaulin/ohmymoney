//! Port of CoreAccountingTests/EditRefusalModelPropertyTests.swift: the edit of a saved operation
//! against a model of what refunds and money back lean on.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::dice::MoneyDice;
use common::*;
use core_accounting::edit_refusal::{
    EditFacts, EditRefusal, LinkedEditRefusal, OperationEditError, OperationEditRule, RefundableRemainder,
};
use core_kit::model::{ForWhom, ReimbursementStatus, Transaction, TransactionEntry, TransactionKind, TransactionPart};
use core_kit::{AmountE4, CurrencyCode, Decimal, Uuid};

/// A rule an edit may break.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Rule {
    Edit(EditRefusal),
    Linked(LinkedEditRefusal),
}

struct Case {
    before: TransactionEntry,
    facts: EditFacts,
}

fn rate() -> Decimal {
    Decimal::from(90)
}

fn rubles(amount: AmountE4, currency: &CurrencyCode) -> AmountE4 {
    if *currency == CurrencyCode::rub() { amount } else { MoneyDice::rounded(amount.decimal() * rate()) }
}

fn purchase(dice: &mut MoneyDice) -> Case {
    let currency = dice.pick(&[CurrencyCode::rub(), CurrencyCode::usd()]);
    let mut parts: Vec<TransactionPart> = Vec::new();
    let mut refunded: HashMap<Uuid, AmountE4> = HashMap::new();
    let mut linked: HashMap<Uuid, AmountE4> = HashMap::new();
    let count = dice.int(1, 4);
    for index in 0..count {
        let amount = if currency == CurrencyCode::rub() { dice.amount(5000) } else { dice.amount(60) };
        let for_others = dice.chance(50);
        let status = if for_others {
            Some(dice.pick(&[
                ReimbursementStatus::Expected,
                ReimbursementStatus::Expected,
                ReimbursementStatus::Returned,
                ReimbursementStatus::WrittenOff,
            ]))
        } else {
            None
        };
        let part = TransactionPart {
            id: id(10 + index as u64),
            transaction_id: id(1),
            category_id: Some(id(110)),
            amount_rub_e4: rubles(amount, &currency),
            for_whom: if for_others { ForWhom::Friends } else { ForWhom::Me },
            reimbursable: for_others,
            debtor_person_id: for_others.then_some(id(300)),
            reimbursement_status: status,
            ..TransactionPart::new(id(1), amount)
        };
        if for_others {
            if status == Some(ReimbursementStatus::Expected) && dice.chance(60) {
                linked.insert(part.id, AmountE4::new(dice.int(1, part.amount_rub_e4.raw - 1)));
            }
            if status == Some(ReimbursementStatus::Returned) {
                linked.insert(part.id, part.amount_rub_e4);
            }
        } else if dice.chance(60) {
            refunded.insert(part.id, AmountE4::new(dice.int(1, amount.raw)));
        }
        parts.push(part);
    }
    let amount = AmountE4::sum(parts.iter().map(|p| p.amount_e4));
    let before = TransactionEntry {
        transaction: Transaction {
            id: id(1),
            rate: (currency != CurrencyCode::rub()).then(rate),
            amount_rub_e4: AmountE4::sum(parts.iter().map(|p| p.amount_rub_e4)),
            payment_method_id: Some(id(1)),
            ..Transaction::new(TransactionKind::Expense, moment("2026-03-02"), currency, amount)
        },
        parts,
    };
    Case { before, facts: EditFacts { linked_rub_by_part: linked, refunded_by_part: refunded, ..Default::default() } }
}

fn refund(dice: &mut MoneyDice) -> Case {
    let currency = dice.pick(&[CurrencyCode::rub(), CurrencyCode::usd()]);
    let mut parts: Vec<TransactionPart> = Vec::new();
    let mut left: HashMap<Uuid, RefundableRemainder> = HashMap::new();
    let count = dice.int(1, 2);
    for index in 0..count {
        let amount = if currency == CurrencyCode::rub() { dice.amount(3000) } else { dice.amount(40) };
        let target = id(700 + index as u64);
        parts.push(TransactionPart {
            id: id(20 + index as u64),
            transaction_id: id(2),
            category_id: Some(id(110)),
            amount_rub_e4: rubles(amount, &currency),
            refund_of_part_id: Some(target),
            ..TransactionPart::new(id(2), amount)
        });
        let extra = if dice.chance(50) { dice.amount(50) } else { AmountE4::ZERO };
        left.insert(target, RefundableRemainder { remaining: amount + extra, currency: currency.clone() });
    }
    let total = AmountE4::sum(parts.iter().map(|p| p.amount_e4));
    let before = TransactionEntry {
        transaction: Transaction {
            id: id(2),
            rate: (currency != CurrencyCode::rub()).then(rate),
            amount_rub_e4: AmountE4::sum(parts.iter().map(|p| p.amount_rub_e4)),
            payment_method_id: Some(id(1)),
            ..Transaction::new(TransactionKind::Refund, moment("2026-03-12"), currency, total)
        },
        parts,
    };
    Case { before, facts: EditFacts { refund_of: left, ..Default::default() } }
}

/// Some random edit of the operation: parts removed, amounts up or down, rubles moved by a new
/// rate, «за другого» switched, a status changed, the currency, the kind or credit changed.
fn edited(before: &TransactionEntry, dice: &mut MoneyDice) -> TransactionEntry {
    let mut after = before.clone();
    let rounds = dice.int(1, 3);
    for _ in 0..rounds {
        if after.parts.is_empty() {
            break;
        }
        let index = dice.below(after.parts.len() as i64) as usize;
        match dice.below(9) {
            0 => {
                after.parts.remove(index);
            }
            1 => {
                let amount = after.parts[index].amount_e4;
                let factor = Decimal::from(dice.int(1, 200)) / Decimal::from(100);
                let new = AmountE4::new(1).max(MoneyDice::rounded(amount.decimal() * factor));
                after.parts[index].amount_e4 = new;
                after.parts[index].amount_rub_e4 = rubles(new, &after.transaction.currency);
            }
            2 => {
                let rub = after.parts[index].amount_rub_e4;
                after.parts[index].amount_rub_e4 =
                    MoneyDice::rounded(rub.decimal() * Decimal::from(dice.int(50, 150)) / Decimal::from(100));
            }
            3 => {
                let part = &mut after.parts[index];
                part.reimbursable = !part.reimbursable;
                part.reimbursement_status = part.reimbursable.then_some(ReimbursementStatus::Expected);
                part.debtor_person_id = part.reimbursable.then_some(id(300));
            }
            4 => {
                if after.parts[index].reimbursable {
                    after.parts[index].reimbursement_status = Some(dice.pick(&[
                        ReimbursementStatus::Expected,
                        ReimbursementStatus::Returned,
                        ReimbursementStatus::WrittenOff,
                    ]));
                }
            }
            5 => {
                after.transaction.currency = if after.transaction.currency == CurrencyCode::rub() {
                    CurrencyCode::usd()
                } else {
                    CurrencyCode::rub()
                };
            }
            6 => {
                let others: Vec<TransactionKind> =
                    TransactionKind::ALL.iter().copied().filter(|k| *k != after.transaction.kind).collect();
                after.transaction.kind = dice.pick(&others);
            }
            7 => after.transaction.credit_debt_id = Some(id(201)),
            _ => {
                after.parts[index].refund_of_part_id = if after.parts[index].refund_of_part_id.is_none() {
                    None
                } else {
                    dice.pick(&[None, Some(id(700)), Some(id(701))])
                };
            }
        }
    }
    after.transaction.amount_e4 = AmountE4::sum(after.parts.iter().map(|p| p.amount_e4));
    after
}

/// The rules the edit breaks, written out from what leans on the operation.
fn broken(before: &TransactionEntry, after: &TransactionEntry, facts: &EditFacts) -> HashSet<Rule> {
    let mut rules = HashSet::new();
    let old = &before.transaction;
    let new = &after.transaction;
    let kind_or_currency = old.kind != new.kind || old.currency != new.currency;
    let now: HashMap<Uuid, &TransactionPart> = after.parts.iter().map(|p| (p.id, p)).collect();
    for part in &before.parts {
        let edited = now.get(&part.id).copied();
        // Closed by money back: stays, and stays as it was.
        if part.reimbursement_status == Some(ReimbursementStatus::Returned) {
            match edited {
                None => {
                    rules.insert(Rule::Edit(EditRefusal::ClosedPartRemoved));
                    continue;
                }
                Some(edited) => {
                    if kind_or_currency
                        || !edited.reimbursable
                        || edited.reimbursement_status != Some(ReimbursementStatus::Returned)
                        || edited.amount_e4 != part.amount_e4
                    {
                        rules.insert(Rule::Edit(EditRefusal::ClosedPartChanged));
                    }
                }
            }
        }
        // Refunds took money back from it: stays, keeps its currency and kind, goes on no credit,
        // becomes no part «za drugogo», and never cheaper than what came back.
        let refunded = facts.refunded_by_part.get(&part.id).copied().unwrap_or_default();
        if refunded.raw > 0 {
            let Some(edited) = edited else {
                rules.insert(Rule::Linked(LinkedEditRefusal::RefundedPartRemoved));
                continue;
            };
            if kind_or_currency
                || (old.credit_debt_id.is_none() && new.credit_debt_id.is_some())
                || (edited.reimbursable && !part.reimbursable)
            {
                rules.insert(Rule::Linked(LinkedEditRefusal::RefundedPartChanged));
            }
            if edited.amount_e4 < refunded {
                rules.insert(Rule::Linked(LinkedEditRefusal::RefundedPartReduced));
            }
        }
        // Some money back came for it while it still waits: its money stays as it was.
        let linked = facts.linked_rub_by_part.get(&part.id).copied().unwrap_or_default();
        if part.reimbursable
            && part.reimbursement_status.unwrap_or(ReimbursementStatus::Expected) == ReimbursementStatus::Expected
            && linked.raw > 0
        {
            if kind_or_currency {
                rules.insert(Rule::Linked(LinkedEditRefusal::PartlyReturnedPartChanged));
            } else if let Some(edited) = edited {
                if edited.amount_e4 != part.amount_e4 || edited.reimbursable != part.reimbursable {
                    rules.insert(Rule::Linked(LinkedEditRefusal::PartlyReturnedPartChanged));
                }
            } else {
                rules.insert(Rule::Linked(LinkedEditRefusal::PartlyReturnedPartChanged));
            }
        }
    }
    // A refund taken back from a purchase stays a refund in the purchase's currency, and asks
    // no more of any part than is left of it.
    if before.parts.iter().any(|p| p.refund_of_part_id.is_some()) && new.kind != TransactionKind::Refund {
        rules.insert(Rule::Linked(LinkedEditRefusal::LinkedRefundChanged));
    }
    let mut asked: HashMap<Uuid, AmountE4> = HashMap::new();
    for part in &after.parts {
        if let Some(target) = part.refund_of_part_id {
            *asked.entry(target).or_default() += part.amount_e4;
        }
    }
    for (target, amount) in asked {
        let Some(left) = facts.refund_of.get(&target) else { continue };
        if new.kind != TransactionKind::Refund || new.currency != left.currency || amount > left.remaining {
            rules.insert(Rule::Linked(LinkedEditRefusal::LinkedRefundChanged));
        }
    }
    rules
}

fn rule(error: Option<OperationEditError>) -> Option<Rule> {
    match error {
        Some(OperationEditError::Edit(r)) => Some(Rule::Edit(r)),
        Some(OperationEditError::Linked(r)) => Some(Rule::Linked(r)),
        _ => None,
    }
}

fn check(random: &Case, dice: &mut MoneyDice, seed: u64) {
    for _ in 0..8 {
        let after = edited(&random.before, dice);
        let rules = broken(&random.before, &after, &random.facts);
        let refusal = rule(OperationEditRule::refusal(&random.before, &after, &random.facts));
        match refusal {
            Some(refusal) => assert!(rules.contains(&refusal), "seed {seed}: {refusal:?} is none of {rules:?}"),
            None => assert!(rules.is_empty(), "seed {seed}: let through, breaking {rules:?}"),
        }
    }
}

#[test]
fn aPurchaseEditIsRefusedExactlyWhenItBreaksARule() {
    for seed in 1..=150u64 {
        let mut dice = MoneyDice::new(seed);
        let random = purchase(&mut dice);
        check(&random, &mut dice, seed);
    }
}

#[test]
fn aRefundEditIsRefusedExactlyWhenItBreaksARule() {
    for seed in 1..=150u64 {
        let mut dice = MoneyDice::new(seed);
        let random = refund(&mut dice);
        check(&random, &mut dice, seed);
    }
}

#[test]
fn theRandomEditsReachEveryRule() {
    let mut seen: HashSet<Rule> = HashSet::new();
    let mut allowed = 0;
    for seed in 1..=150u64 {
        let mut dice = MoneyDice::new(seed);
        let first = purchase(&mut dice);
        let second = refund(&mut dice);
        for random in [first, second] {
            for _ in 0..8 {
                let after = edited(&random.before, &mut dice);
                let rules = broken(&random.before, &after, &random.facts);
                if rules.is_empty() {
                    allowed += 1;
                }
                seen.extend(rules);
            }
        }
    }
    let every = [
        Rule::Edit(EditRefusal::ClosedPartRemoved),
        Rule::Edit(EditRefusal::ClosedPartChanged),
        Rule::Linked(LinkedEditRefusal::RefundedPartRemoved),
        Rule::Linked(LinkedEditRefusal::RefundedPartReduced),
        Rule::Linked(LinkedEditRefusal::RefundedPartChanged),
        Rule::Linked(LinkedEditRefusal::PartlyReturnedPartChanged),
        Rule::Linked(LinkedEditRefusal::LinkedRefundChanged),
    ];
    for rule in every {
        assert!(seen.contains(&rule), "{rule:?}");
    }
    assert!(allowed > 100, "{allowed}");
}
