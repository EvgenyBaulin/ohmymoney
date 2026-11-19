//! Port of CoreAccountingTests/MoneyBackPropertyTests.swift: money back against a model of the
//! rule, and money back settled by hand against the rule.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::dice::MoneyDice;
use common::money_back_model::MoneyBackRuleModel;
use common::*;
use core_accounting::money_back::MoneyBack;
use core_accounting::my_expenses_rule::{MyExpensesRule, OwedPart};
use core_accounting::reimbursement_resolver::{ReimbursementAllocation, ReimbursementError, ReimbursementResolver};
use core_kit::model::ForWhom;
use core_kit::{AmountE4, CurrencyCode, Decimal, Uuid};

fn person() -> Uuid {
    id(40)
}

struct Owing {
    dice: MoneyDice,
    parts: Vec<OwedPart>,
}

impl Owing {
    fn new(seed: u64, rubles_only: bool, dollars_only: bool) -> Owing {
        let mut dice = MoneyDice::new(seed);
        let start = moment("2026-02-01");
        let mut parts = Vec::new();
        let count = dice.int(1, 6) as u64;
        for index in 0..count {
            let currency = if dollars_only {
                CurrencyCode::usd()
            } else if rubles_only {
                CurrencyCode::rub()
            } else {
                dice.pick(&[CurrencyCode::rub(), CurrencyCode::usd()])
            };
            let amount = if currency == CurrencyCode::rub() { dice.amount(9000) } else { dice.amount(120) };
            let rub = if currency == CurrencyCode::rub() {
                amount
            } else {
                MoneyDice::rounded(
                    amount.decimal() * Decimal::from(dice.int(700_000, 1_109_999)) / Decimal::from(10_000),
                )
            };
            let returned = if dice.chance(30) { AmountE4::new(dice.int(0, rub.raw - 1)) } else { AmountE4::ZERO };
            let occurred = start.adding_seconds(dice.below(40) * 86_400);
            parts.push(OwedPart {
                debtor_person_id: Some(person()),
                for_whom: ForWhom::Friends,
                amount_rub_e4: rub,
                currency,
                returned_rub_e4: returned,
                account_id: Some(id(1)),
                ..OwedPart::new(id(100 + index), id(1100 + index), occurred, amount)
            });
        }
        Owing { dice, parts }
    }

    fn total_remaining(&self) -> AmountE4 {
        AmountE4::sum(self.parts.iter().map(|p| p.remaining_rub_e4()))
    }
}

fn plan(
    received: AmountE4,
    currency: &CurrencyCode,
    received_rub: AmountE4,
    owed: &[OwedPart],
) -> core_accounting::money_back::MoneyBackPlan {
    MoneyBack::plan(received, currency.clone(), received_rub, false, person(), owed, &[], &HashMap::new())
}

fn model(received: AmountE4, currency: &CurrencyCode, received_rub: AmountE4, owed: &[OwedPart]) -> MoneyBackRuleModel {
    MoneyBackRuleModel::plan(received, currency, received_rub, false, person(), owed, &[])
}

#[test]
fn inRublesEveryRubleIsAccountedFor() {
    for seed in 1..=60u64 {
        let mut owing = Owing::new(seed, true, false);
        let received = if owing.dice.chance(20) {
            owing.total_remaining() + owing.dice.amount(500)
        } else {
            AmountE4::new(owing.dice.int(1, owing.total_remaining().raw + 10_000))
        };
        let rub = CurrencyCode::rub();
        let p = plan(received, &rub, received, &owing.parts);
        let model = model(received, &rub, received, &owing.parts);
        assert_eq!(p.refusal, None, "seed {seed}");
        assert_eq!(p.allocations, model.allocations, "seed {seed}");
        assert_eq!(p.closes, model.closes, "seed {seed}");
        assert_eq!(p.still_owed, model.still_owed, "seed {seed}");
        assert_eq!(p.surplus, model.surplus, "seed {seed}");
        assert_eq!(p.allocated_rub_e4() + p.surplus, received, "seed {seed}");
        for allocation in &p.allocations {
            let part =
                owing.parts.iter().find(|o| o.part_id == allocation.part_id).expect("a share for a part nobody owes");
            assert!(allocation.amount_e4 <= part.remaining_rub_e4(), "seed {seed}");
            assert_eq!(
                p.closes.contains(&part.part_id),
                allocation.amount_e4 == part.remaining_rub_e4(),
                "seed {seed}: in rubles a part closes exactly when all of it is back"
            );
        }
    }
}

#[test]
fn withDollarsThePlanIsWhatTheRuleSays() {
    for seed in 1..=60u64 {
        let mut owing = Owing::new(seed, false, false);
        let in_dollars = owing.dice.chance(60);
        let rate = Decimal::from(owing.dice.int(700_000, 1_109_999)) / Decimal::from(10_000);
        let received = if in_dollars { owing.dice.amount(400) } else { owing.dice.amount(30_000) };
        let received_rub = if in_dollars { MoneyDice::rounded(received.decimal() * rate) } else { received };
        let currency = if in_dollars { CurrencyCode::usd() } else { CurrencyCode::rub() };
        let p = plan(received, &currency, received_rub, &owing.parts);
        let model = model(received, &currency, received_rub, &owing.parts);
        assert_eq!(p.refusal, None, "seed {seed}");
        assert_eq!(p.allocations, model.allocations, "seed {seed}");
        assert_eq!(p.closes, model.closes, "seed {seed}");
        assert_eq!(p.still_owed, model.still_owed, "seed {seed}");
        assert_eq!(p.surplus, model.surplus, "seed {seed}");
        assert_eq!(p.surplus_rub, model.surplus_rub, "seed {seed}");
    }
}

#[test]
fn theSpreadKeepsItsPromises() {
    for seed in 1..=60u64 {
        let mut owing = Owing::new(seed, false, false);
        let currency = owing.dice.pick(&[CurrencyCode::rub(), CurrencyCode::usd()]);
        let received = if currency == CurrencyCode::rub() { owing.dice.amount(40_000) } else { owing.dice.amount(500) };
        let received_rub = if currency == CurrencyCode::rub() {
            received
        } else {
            MoneyDice::rounded(received.decimal() * Decimal::from(owing.dice.int(60, 120)))
        };
        let p = plan(received, &currency, received_rub, &owing.parts);
        let waiting: HashSet<Uuid> =
            owing.parts.iter().filter(|o| o.remaining_rub_e4().raw > 0).map(|o| o.part_id).collect();
        let closed: HashSet<Uuid> = p.closes.iter().copied().collect();
        let open: HashSet<Uuid> = p.still_owed.iter().map(|o| o.part_id).collect();
        assert!(closed.is_disjoint(&open), "seed {seed}");
        assert_eq!(closed.union(&open).copied().collect::<HashSet<_>>(), waiting, "seed {seed}");
        let allocated_set: HashSet<Uuid> = p.allocations.iter().map(|a| a.part_id).collect();
        assert!(closed.is_subset(&allocated_set), "seed {seed}");
        let mut sorted = owing.parts.clone();
        sorted.sort_by(MyExpensesRule::oldest_first_order);
        let allocated: Vec<Uuid> = p.allocations.iter().map(|a| a.part_id).collect();
        let order: Vec<Uuid> = sorted.iter().map(|o| o.part_id).filter(|i| allocated.contains(i)).collect();
        assert_eq!(allocated, order, "seed {seed}: oldest first");
        for allocation in &p.allocations {
            let part = owing.parts.iter().find(|o| o.part_id == allocation.part_id);
            assert!(allocation.amount_e4.raw > 0, "seed {seed}");
            assert!(allocation.amount_e4 <= part.map(|o| o.remaining_rub_e4()).unwrap_or_default(), "seed {seed}");
        }
        for remainder in &p.still_owed {
            let part = owing.parts.iter().find(|o| o.part_id == remainder.part_id);
            let link =
                p.allocations.iter().find(|a| a.part_id == remainder.part_id).map(|a| a.amount_e4).unwrap_or_default();
            assert_eq!(
                remainder.remaining_rub_e4,
                part.map(|o| o.remaining_rub_e4()).unwrap_or_default() - link,
                "seed {seed}"
            );
        }
        if p.surplus.raw > 0 {
            assert!(open.is_empty(), "seed {seed}");
        }
        let outcome = MoneyBack::outcome(&p, id(9), Some(id(7)), &mut Uuid::new_v4);
        assert!(outcome.shortfalls.is_empty(), "seed {seed}");
        assert_eq!(outcome.links.iter().map(|l| l.part_id).collect::<Vec<_>>(), allocated, "seed {seed}");
        assert_eq!(
            outcome.links.iter().map(|l| l.amount_e4).collect::<Vec<_>>(),
            p.allocations.iter().map(|a| a.amount_e4).collect::<Vec<_>>(),
            "seed {seed}"
        );
        assert_eq!(outcome.closed_part_ids, p.closes, "seed {seed}");
        if p.surplus.raw > 0 {
            let surplus = outcome.surplus.clone().unwrap();
            assert_eq!(surplus.account_id, Some(id(7)), "seed {seed}");
            assert_eq!(surplus.currency, currency, "seed {seed}");
            assert_eq!(surplus.amount_e4, p.surplus, "seed {seed}");
        } else {
            assert!(outcome.surplus.is_none(), "seed {seed}");
        }
    }
}

#[test]
fn dollarsBackForDollarPartsCloseThemAtAnyRate() {
    for seed in 1..=60u64 {
        let mut owing = Owing::new(seed, false, true);
        for part in owing.parts.iter_mut() {
            part.returned_rub_e4 = AmountE4::ZERO;
        }
        let owed_dollars = AmountE4::sum(owing.parts.iter().map(|o| o.amount_e4));
        let rate = Decimal::from(owing.dice.int(300_000, 2_000_000)) / Decimal::from(10_000);
        let p =
            plan(owed_dollars, &CurrencyCode::usd(), MoneyDice::rounded(owed_dollars.decimal() * rate), &owing.parts);
        assert_eq!(
            p.closes.iter().copied().collect::<HashSet<_>>(),
            owing.parts.iter().map(|o| o.part_id).collect::<HashSet<_>>(),
            "seed {seed}"
        );
        assert!(p.still_owed.is_empty(), "seed {seed}");
        assert_eq!(p.surplus, AmountE4::ZERO, "seed {seed}");
        assert_eq!(p.allocated_rub_e4(), AmountE4::sum(owing.parts.iter().map(|o| o.amount_rub_e4)), "seed {seed}");
    }
}

#[test]
fn inRublesInstalmentsAddUpToTheWhole() {
    for seed in 1..=60u64 {
        let mut owing = Owing::new(seed, true, false);
        let mut parts = owing.parts.clone();
        let mut linked: HashMap<Uuid, AmountE4> = HashMap::new();
        let mut surplus = AmountE4::ZERO;
        let mut paid = AmountE4::ZERO;
        let mut closed: HashSet<Uuid> = HashSet::new();
        let rounds = owing.dice.int(1, 5);
        for _ in 0..rounds {
            let received = owing.dice.amount(6000);
            paid += received;
            let open: Vec<OwedPart> = parts.iter().filter(|o| !closed.contains(&o.part_id)).cloned().collect();
            let p = plan(received, &CurrencyCode::rub(), received, &open);
            if p.refusal == Some(core_accounting::money_back::MoneyBackRefusal::OwesNothing) {
                surplus += received;
                continue;
            }
            assert_eq!(p.refusal, None, "seed {seed}");
            for allocation in &p.allocations {
                *linked.entry(allocation.part_id).or_default() += allocation.amount_e4;
                if let Some(part) = parts.iter_mut().find(|o| o.part_id == allocation.part_id) {
                    part.returned_rub_e4 += allocation.amount_e4;
                }
            }
            closed.extend(p.closes.iter().copied());
            surplus += p.surplus;
        }
        let whole = plan(paid, &CurrencyCode::rub(), paid, &owing.parts);
        assert_eq!(whole.closes.iter().copied().collect::<HashSet<_>>(), closed, "seed {seed}");
        for allocation in &whole.allocations {
            assert_eq!(linked.get(&allocation.part_id), Some(&allocation.amount_e4), "seed {seed}");
        }
        assert_eq!(whole.surplus, surplus, "seed {seed}");
        for part in &parts {
            assert!(part.returned_rub_e4 <= part.amount_rub_e4, "seed {seed}: more back than paid");
        }
    }
}

#[test]
fn theToleranceIsOnePercentBetweenOneAndFiftyRubles() {
    for seed in 1..=60u64 {
        let mut dice = MoneyDice::new(seed);
        let part_rub = if dice.chance(30) { dice.fine_amount(200) } else { dice.fine_amount(20_000) };
        assert_eq!(MoneyBack::tolerance(part_rub, false), AmountE4::ZERO);
        assert_eq!(MoneyBack::tolerance(part_rub, true), MoneyBackRuleModel::drift(part_rub, true), "seed {seed}");
    }
}

#[test]
fn everyTickedPartIsSettledAndTheMoneyAddsUp() {
    for seed in 1..=60u64 {
        let mut owing = Owing::new(seed, false, false);
        let parts: Vec<OwedPart> = owing.parts.iter().map(|o| o.in_rubles()).collect();
        let mut shares = Vec::new();
        for part in &parts {
            let share = AmountE4::new(owing.dice.int(0, part.amount_e4.raw));
            shares.push(ReimbursementAllocation { part_id: part.part_id, amount_e4: share });
        }
        let given = AmountE4::sum(shares.iter().map(|s| s.amount_e4));
        let received = given + if owing.dice.chance(40) { owing.dice.amount(500) } else { AmountE4::ZERO };
        let outcome =
            ReimbursementResolver::resolve(id(9), received, &parts, Some(&shares), Some(id(7)), &mut Uuid::new_v4)
                .unwrap();
        assert_eq!(
            outcome.closed_part_ids.iter().copied().collect::<HashSet<_>>(),
            parts.iter().map(|p| p.part_id).collect::<HashSet<_>>(),
            "seed {seed}"
        );
        assert_eq!(outcome.allocated_e4() + outcome.surplus_e4(), received, "seed {seed}");
        assert_eq!(
            outcome.allocated_e4() + outcome.shortfall_total_e4(),
            AmountE4::sum(owing.parts.iter().map(|o| o.remaining_rub_e4())),
            "seed {seed}"
        );
        for shortfall in &outcome.shortfalls {
            let part = owing.parts.iter().find(|o| o.part_id == shortfall.part_id);
            let share = shares.iter().find(|s| s.part_id == shortfall.part_id).map(|s| s.amount_e4).unwrap_or_default();
            assert_eq!(
                shortfall.amount_e4,
                part.map(|o| o.remaining_rub_e4()).unwrap_or_default() - share,
                "seed {seed}"
            );
            assert_eq!(shortfall.account_id, part.and_then(|o| o.account_id), "seed {seed}");
        }
        if outcome.surplus_e4().raw > 0 {
            assert_eq!(outcome.surplus.as_ref().and_then(|s| s.account_id), Some(id(7)), "seed {seed}");
        }
    }
}

#[test]
fn tooMuchIsRefused() {
    for seed in 1..=60u64 {
        let owing = Owing::new(seed, false, false);
        let parts: Vec<OwedPart> = owing.parts.iter().map(|o| o.in_rubles()).collect();
        let Some(first) = parts.first() else { continue };
        let over =
            [ReimbursementAllocation { part_id: first.part_id, amount_e4: AmountE4::new(first.amount_e4.raw + 1) }];
        assert_eq!(
            ReimbursementResolver::resolve(
                id(9),
                AmountE4::new(first.amount_e4.raw + 1),
                &parts,
                Some(&over),
                None,
                &mut Uuid::new_v4
            )
            .err(),
            Some(ReimbursementError::AllocationExceedsPart(first.part_id))
        );
        let whole = [ReimbursementAllocation { part_id: first.part_id, amount_e4: first.amount_e4 }];
        assert_eq!(
            ReimbursementResolver::resolve(
                id(9),
                AmountE4::new(first.amount_e4.raw - 1),
                &parts,
                Some(&whole),
                None,
                &mut Uuid::new_v4
            )
            .err(),
            Some(ReimbursementError::AllocationExceedsAmount)
        );
    }
}
