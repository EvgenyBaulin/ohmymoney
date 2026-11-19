//! Port of CoreAccountingTests/BulkEditPropertyTests.swift: bulk changes on random operations.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::dice::MoneyDice;
use common::*;
use core_accounting::bulk_edit_rule::{BulkEdit, BulkEditPlan, BulkEditRule};
use core_accounting::kind_fields::KindFields;
use core_accounting::quality_resolver::ManualQualityHistory;
use core_kit::kit::day_rates::{DayRate, DayRates};
use core_kit::model::{
    CategorySource, ForWhom, PaymentMethod, PaymentMethodKind, Quality, QualitySource, ReimbursementStatus,
    Transaction, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Decimal, Uuid};

fn accounts() -> Vec<PaymentMethod> {
    vec![
        PaymentMethod {
            id: id(82),
            name: "Card".into(),
            currency: Some(CurrencyCode::rub()),
            is_default: true,
            ..Default::default()
        },
        PaymentMethod {
            id: id(83),
            name: "Cash".into(),
            kind: PaymentMethodKind::Cash,
            currency: Some(CurrencyCode::usd()),
            ..Default::default()
        },
        PaymentMethod {
            id: id(84),
            name: "Tenge".into(),
            currency: Some(CurrencyCode::new("KZT")),
            ..Default::default()
        },
    ]
}

fn rates() -> DayRates {
    DayRates::new(HashMap::from([
        (CurrencyCode::usd(), vec![DayRate::new(day("2026-01-01"), Decimal::from(90))]),
        (CurrencyCode::new("KZT"), vec![DayRate::new(day("2026-01-01"), Decimal::from(18) / Decimal::from(100))]),
    ]))
}

pub fn operations(seed: u64) -> Vec<TransactionEntry> {
    let c = StartingCategories::new();
    let mut dice = MoneyDice::new(seed);
    let accounts = accounts();
    let mut result = Vec::new();
    for number in 1..=30u64 {
        let kind = dice.pick(TransactionKind::ALL);
        let currency = dice.pick(&[CurrencyCode::rub(), CurrencyCode::usd()]);
        let at = moment("2026-03-01").adding_seconds(dice.below(30) * 86_400);
        let count = if kind == TransactionKind::Reimbursement { 1 } else { dice.int(1, 3) as u64 };
        let mut parts = Vec::new();
        for index in 0..count {
            let category = match kind {
                TransactionKind::Income => Some(dice.pick(&[c.salary, c.bonus])),
                TransactionKind::Reimbursement => None,
                _ => Some(dice.pick(&[c.groceries, c.fuel, c.goals_trip, c.fines, c.loans_car, c.education])),
            };
            let for_others = kind == TransactionKind::Expense && dice.chance(15);
            let category_source = dice.pick(&[CategorySource::Manual, CategorySource::Model, CategorySource::System]);
            let quality = if kind.has_quality() && dice.chance(40) { Some(dice.pick(Quality::ALL)) } else { None };
            let quality_source = if kind.has_quality() && dice.chance(40) {
                Some(dice.pick(&[QualitySource::Manual, QualitySource::Category]))
            } else {
                None
            };
            let amount = dice.amount(900);
            let for_whom = dice.pick(ForWhom::ALL);
            let for_person = dice.chance(30).then_some(id(300));
            let event = dice.chance(30).then_some(id(400));
            parts.push(TransactionPart {
                id: id(number * 10 + index),
                category_id: category,
                category_source,
                quality,
                quality_source,
                for_whom,
                for_person_id: for_person,
                reimbursable: for_others,
                debtor_person_id: for_others.then_some(id(301)),
                reimbursement_status: for_others.then_some(ReimbursementStatus::Expected),
                event_id: event,
                ..TransactionPart::new(id(number), amount)
            });
        }
        let amount = AmountE4::sum(parts.iter().map(|p| p.amount_e4));
        let account = dice.pick(&accounts);
        let leg = if account.holds(&currency) { None } else { Some((account.main_currency(), dice.amount(90_000))) };
        let place = dice.chance(40).then_some(id(500));
        let debt = (kind == TransactionKind::Expense && dice.chance(10)).then_some(id(200));
        result.push(TransactionEntry {
            transaction: Transaction {
                id: id(number),
                rate: (currency != CurrencyCode::rub()).then(|| Decimal::from(90)),
                place_id: place,
                payment_method_id: Some(account.id),
                account_currency: leg.as_ref().map(|l| l.0.clone()),
                account_amount_e4: leg.map(|l| l.1),
                debt_id: debt,
                created_at: at,
                updated_at: at,
                ..Transaction::new(kind, at, currency, amount)
            },
            parts,
        });
    }
    result
}

fn edits(dice: &mut MoneyDice) -> Vec<BulkEdit> {
    let c = StartingCategories::new();
    let category = dice.pick(&[c.groceries, c.fuel, c.bonus, c.goals]);
    let quality = dice.pick(Quality::ALL);
    let for_whom = dice.pick(ForWhom::ALL);
    let event = dice.chance(50).then_some(id(401));
    let place = dice.chance(50).then_some(id(501));
    let account = dice.pick(&[id(82), id(83), id(84)]);
    vec![
        BulkEdit::Category(category),
        BulkEdit::Refile { from: HashSet::from([c.groceries, c.fuel]), to: c.pharmacy },
        BulkEdit::Quality(quality),
        BulkEdit::ForWhom(for_whom),
        BulkEdit::ForPerson(id(302)),
        BulkEdit::Event(event),
        BulkEdit::Place(place),
        BulkEdit::PaymentMethod(Some(account)),
    ]
}

fn apply(edit: &BulkEdit, entries: &[TransactionEntry]) -> BulkEditPlan {
    BulkEditRule::plan(
        edit,
        entries,
        &StartingCategories::new().tree,
        &ManualQualityHistory::new(&[]),
        &accounts(),
        &rates(),
        &CalendarContext::utc(),
    )
}

#[test]
fn undoGivesBackExactlyWhatWasThere() {
    for seed in 1..=30u64 {
        let mut dice = MoneyDice::new(seed.wrapping_add(1000));
        let entries = operations(seed);
        let by_id: HashMap<Uuid, TransactionEntry> = entries.iter().map(|e| (e.id(), e.clone())).collect();
        for edit in edits(&mut dice) {
            for changed in apply(&edit, &entries).changed {
                let Some(original) = by_id.get(&changed.id()) else { continue };
                assert_eq!(&BulkEditRule::revert(&changed, original), original, "seed {seed}, {edit:?}");
            }
        }
    }
}

#[test]
fn aSecondTimeChangesNothing() {
    for seed in 1..=30u64 {
        let mut dice = MoneyDice::new(seed.wrapping_add(2000));
        let entries = operations(seed);
        for edit in edits(&mut dice) {
            let once = apply(&edit, &entries);
            let twice = apply(&edit, &once.changed);
            assert!(twice.changed.is_empty(), "seed {seed}, {edit:?}");
        }
    }
}

#[test]
fn aChangeKeepsToWhatTheKindHas() {
    let tree = StartingCategories::new().tree;
    let accounts = accounts();
    for seed in 1..=30u64 {
        let mut dice = MoneyDice::new(seed.wrapping_add(3000));
        let entries = operations(seed);
        let by_id: HashMap<Uuid, TransactionEntry> = entries.iter().map(|e| (e.id(), e.clone())).collect();
        for edit in edits(&mut dice) {
            for changed in apply(&edit, &entries).changed {
                let Some(original) = by_id.get(&changed.id()) else { continue };
                let t = &changed.transaction;
                assert_eq!(t.amount_e4, original.transaction.amount_e4);
                assert_eq!(t.amount_rub_e4, original.transaction.amount_rub_e4);
                assert_eq!(
                    changed.parts.iter().map(|p| p.amount_e4).collect::<Vec<_>>(),
                    original.parts.iter().map(|p| p.amount_e4).collect::<Vec<_>>()
                );
                assert_eq!(
                    changed.parts.iter().map(|p| p.reimbursable).collect::<Vec<_>>(),
                    original.parts.iter().map(|p| p.reimbursable).collect::<Vec<_>>()
                );
                assert!(t.payment_method_id.is_some());
                match t.kind {
                    TransactionKind::Income => {
                        assert_eq!(t.place_id, original.transaction.place_id, "seed {seed}, {edit:?}");
                        for (now, was) in changed.parts.iter().zip(&original.parts) {
                            assert!(now.event_id == was.event_id && now.for_whom == was.for_whom, "seed {seed}");
                            assert_eq!(now.for_person_id, was.for_person_id, "seed {seed}");
                            assert_eq!(now.quality, None, "seed {seed}: income is not rated");
                        }
                    }
                    TransactionKind::Reimbursement => {
                        assert_eq!(t.place_id, original.transaction.place_id, "seed {seed}, {edit:?}");
                        let field = |e: &TransactionEntry| {
                            e.parts.iter().map(|p| (p.category_id, p.event_id, p.quality)).collect::<Vec<_>>()
                        };
                        assert_eq!(field(&changed), field(original));
                    }
                    _ => {}
                }
                if let BulkEdit::PaymentMethod(Some(account_id)) = &edit
                    && let Some(account) = accounts.iter().find(|a| a.id == *account_id)
                {
                    if account.holds(&t.currency) || KindFields::is_goal_only(&changed, &tree) {
                        assert!(t.account_currency.is_none() && t.account_amount_e4.is_none());
                    } else {
                        assert_eq!(t.account_currency, Some(account.main_currency()), "seed {seed}");
                        assert!(t.account_amount_e4.map(|a| a.raw).unwrap_or(0) > 0, "seed {seed}");
                    }
                }
            }
        }
    }
}
