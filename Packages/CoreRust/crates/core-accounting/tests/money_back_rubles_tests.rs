//! Port of CoreAccountingTests/MoneyBackRublesTests.swift: money back in rubles, running out,
//! over mixed parts, and its properties.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::dice::MoneyDice;
use common::*;
use core_accounting::money_back::{MoneyBack, MoneyBackPlan, OwedRemainder};
use core_accounting::my_expenses_rule::OwedPart;
use core_kit::model::ForWhom;
use core_kit::{AmountE4, CurrencyCode, Decimal, Uuid};

fn anya() -> Uuid {
    id(40)
}

fn owed_part(
    part: Uuid,
    transaction: Uuid,
    iso: &str,
    amount: AmountE4,
    rubles: AmountE4,
    currency: CurrencyCode,
) -> OwedPart {
    OwedPart {
        debtor_person_id: Some(anya()),
        category_id: Some(StartingCategories::new().groceries),
        for_whom: ForWhom::Friends,
        amount_rub_e4: rubles,
        currency,
        account_id: Some(id(1)),
        ..OwedPart::new(part, transaction, moment(iso), amount)
    }
}

fn owed(number: u64, rubles: &str, iso: &str) -> OwedPart {
    owed_part(id(number), id(number + 1000), iso, m(rubles), m(rubles), CurrencyCode::rub())
}

fn usd_owed(number: u64, rubles: &str, iso: &str, amount: &str) -> OwedPart {
    owed_part(id(number), id(number + 1000), iso, m(amount), m(rubles), CurrencyCode::usd())
}

fn plan(received: AmountE4, currency: CurrencyCode, rubles: AmountE4, owed: &[OwedPart]) -> MoneyBackPlan {
    MoneyBack::plan(received, currency, rubles, false, anya(), owed, &[], &HashMap::new())
}

fn amounts(plan: &MoneyBackPlan) -> Vec<AmountE4> {
    plan.allocations.iter().map(|a| a.amount_e4).collect()
}

fn rate(dice: &mut MoneyDice) -> Decimal {
    Decimal::from(dice.int(700_000, 1_109_999)) / Decimal::from(10_000)
}

#[test]
fn dollarsOverARublePartLeaveExactlyTheRublesNotSpent() {
    let result = plan(money(50), CurrencyCode::usd(), money(4750), &[owed(1, "4500", "2026-03-01")]);
    assert_eq!(result.closes, vec![id(1)]);
    assert_eq!(result.allocated_rub_e4(), money(4500));
    assert_eq!(result.surplus, m("2.6316"));
    assert_eq!(result.surplus_rub, money(250));
    assert_eq!(result.allocated_rub_e4() + result.surplus_rub, money(4750));
}

#[test]
fn severalRoundedSharesStillAddUpToWhatCameIn() {
    let result = plan(
        money(20),
        CurrencyCode::usd(),
        money(1946),
        &[owed(1, "1000.01", "2026-03-01"), owed(2, "333.33", "2026-03-02")],
    );
    assert_eq!(result.closes, vec![id(1), id(2)]);
    assert_eq!(result.allocated_rub_e4(), m("1333.34"));
    assert_eq!(result.surplus_rub, m("612.66"));
    assert_eq!(result.allocated_rub_e4() + result.surplus_rub, money(1946));
}

#[test]
fn theDriftOfASameCurrencyPartIsNotTurnedIntoIncome() {
    let result = plan(money(60), CurrencyCode::usd(), money(5520), &[usd_owed(1, "4750", "2026-03-01", "50")]);
    assert_eq!(result.closes, vec![id(1)]);
    assert_eq!(result.allocated_rub_e4(), money(4750));
    assert_eq!(result.surplus, money(10));
    assert_eq!(result.surplus_rub, money(920));
}

#[test]
fn rublesOverRublePartsAreTheRublesLeft() {
    let result = plan(
        money(2000),
        CurrencyCode::rub(),
        money(2000),
        &[owed(1, "999.99", "2026-03-01"), owed(2, "0.02", "2026-03-02")],
    );
    assert_eq!(result.surplus, m("999.99"));
    assert_eq!(result.surplus_rub, m("999.99"));
}

#[test]
fn thePartTheMoneyRunsOutOnTakesTheRublesLeft() {
    let result = plan(
        money(20),
        CurrencyCode::usd(),
        money(1850),
        &[owed(1, "1000", "2026-03-01"), owed(2, "1500", "2026-03-02")],
    );
    assert_eq!(result.closes, vec![id(1)]);
    assert_eq!(amounts(&result), vec![money(1000), money(850)]);
    assert_eq!(result.still_owed, vec![OwedRemainder { part_id: id(2), remaining_rub_e4: money(650) }]);
    assert_eq!(result.allocated_rub_e4(), money(1850));
}

#[test]
fn moneyEndingExactlyOnAPartsNeedLeavesOnlyTheDrift() {
    let result = plan(
        m("10.5263"),
        CurrencyCode::usd(),
        m("1000.003"),
        &[owed(1, "1000", "2026-03-01"), owed(2, "500", "2026-03-02")],
    );
    assert_eq!(result.closes, vec![id(1)]);
    assert_eq!(amounts(&result), vec![money(1000)]);
    assert_eq!(result.still_owed, vec![OwedRemainder { part_id: id(2), remaining_rub_e4: money(500) }]);
    assert_eq!(result.surplus, AmountE4::ZERO);
    assert_eq!(result.surplus_rub, AmountE4::ZERO);
    let drift = m("1000.003") - result.allocated_rub_e4();
    assert_eq!(drift, m("0.003"));
    assert!(drift <= MoneyBack::tolerance(money(1000), true));
}

#[test]
fn aDollarPartAndARublePartClosedByDollars() {
    let result = plan(
        money(30),
        CurrencyCode::usd(),
        money(2850),
        &[usd_owed(1, "920", "2026-03-01", "10"), owed(2, "1000", "2026-03-02")],
    );
    assert_eq!(result.closes, vec![id(1), id(2)]);
    assert_eq!(amounts(&result), vec![money(920), money(1000)]);
    assert_eq!(result.surplus, m("9.4737"));
    assert_eq!(result.surplus_rub, money(900));
    assert_eq!(money(1000) + money(950) + result.surplus_rub, money(2850));
}

fn dice_part(dice: &mut MoneyDice, index: u64, in_dollars: bool) -> OwedPart {
    let amount = if in_dollars { dice.amount(150) } else { dice.amount(9000) };
    let rate = rate(dice);
    let rubles = if in_dollars { MoneyDice::rounded(amount.decimal() * rate) } else { amount };
    let currency = if in_dollars { CurrencyCode::usd() } else { CurrencyCode::rub() };
    owed_part(id(index + 1), id(index + 100), &format!("2026-03-0{}", index + 1), amount, rubles, currency)
}

#[test]
fn theRublesReceivedAreTheLinksAtTheMoneysRateAndTheSurplus() {
    for seed in 1..=300u64 {
        let mut dice = MoneyDice::new(seed);
        let count = dice.int(2, 4) as u64;
        let mut parts = Vec::new();
        for index in 0..count {
            let in_dollars = if index == 0 {
                true
            } else if index == 1 {
                false
            } else {
                dice.chance(50)
            };
            parts.push(dice_part(&mut dice, index, in_dollars));
        }
        let rate = rate(&mut dice);
        let received = dice.fine_amount(400);
        let received_rub = MoneyDice::rounded(received.decimal() * rate);
        let plan = plan(received, CurrencyCode::usd(), received_rub, &parts);
        if plan.refusal.is_some() || plan.surplus.raw <= 0 {
            continue;
        }
        let moneys_rate = received_rub.decimal() / received.decimal();
        let mut closes = plan.closes.clone();
        closes.sort();
        let mut all: Vec<Uuid> = parts.iter().map(|p| p.part_id).collect();
        all.sort();
        assert_eq!(closes, all, "seed {seed}");
        assert!(plan.still_owed.is_empty(), "seed {seed}");
        let links: HashMap<Uuid, AmountE4> = plan.allocations.iter().map(|a| (a.part_id, a.amount_e4)).collect();
        let mut at_the_moneys_rate = AmountE4::ZERO;
        for part in &parts {
            assert_eq!(links.get(&part.part_id), Some(&part.amount_rub_e4), "seed {seed}");
            at_the_moneys_rate += if part.currency == CurrencyCode::usd() {
                MoneyDice::rounded(part.amount_e4.decimal() * moneys_rate)
            } else {
                part.amount_rub_e4
            };
        }
        assert_eq!(at_the_moneys_rate + plan.surplus_rub, received_rub, "seed {seed}");
        let again = MoneyDice::rounded(plan.surplus.decimal() * moneys_rate);
        let half_rate = i64::try_from((rate / Decimal::from(2)).trunc().mantissa()).unwrap();
        let crumbs = (parts.len() as i64 + 1) * (half_rate + 2);
        assert!((plan.surplus_rub - again).magnitude().raw <= crumbs, "seed {seed}: surplus");
    }
}

#[test]
fn whatTheLinksMissIsOnlyTheDrift() {
    for seed in 1..=200u64 {
        let mut dice = MoneyDice::new(seed);
        let count = dice.int(2, 4) as u64;
        let parts: Vec<OwedPart> = (0..count)
            .map(|index| {
                let amount = dice.amount(9000);
                owed_part(
                    id(index + 1),
                    id(index + 100),
                    &format!("2026-03-0{}", index + 1),
                    amount,
                    amount,
                    CurrencyCode::rub(),
                )
            })
            .collect();
        let rate = rate(&mut dice);
        let covered = dice.int(1, parts.len() as i64 - 1) as usize;
        let received = parts[..covered]
            .iter()
            .fold(AmountE4::ZERO, |sum, p| sum + MoneyDice::rounded(p.amount_rub_e4.decimal() / rate));
        let received_rub = MoneyDice::rounded(received.decimal() * rate);
        let plan = plan(received, CurrencyCode::usd(), received_rub, &parts);
        assert_eq!(plan.refusal, None, "seed {seed}");
        assert_eq!(plan.closes, parts[..covered].iter().map(|p| p.part_id).collect::<Vec<_>>(), "seed {seed}");
        assert_eq!(plan.surplus, AmountE4::ZERO, "seed {seed}");
        assert_eq!(
            plan.still_owed.iter().map(|o| o.part_id).collect::<Vec<_>>(),
            parts[covered..].iter().map(|p| p.part_id).collect::<Vec<_>>(),
            "seed {seed}"
        );
        let tolerance = MoneyBack::tolerance(parts[covered - 1].amount_rub_e4, true);
        assert!((plan.allocated_rub_e4() - received_rub).magnitude() <= tolerance, "seed {seed}");
    }
}

#[test]
fn theRublesReceivedAreWrittenOnce() {
    for seed in 1..=300u64 {
        let mut dice = MoneyDice::new(seed);
        let count = dice.int(1, 4) as u64;
        let mut parts = Vec::new();
        for index in 0..count {
            let in_dollars = dice.chance(40);
            parts.push(dice_part(&mut dice, index, in_dollars));
        }
        let in_dollars = dice.chance(70);
        let received = if in_dollars { dice.fine_amount(300) } else { dice.amount(20_000) };
        let rate = rate(&mut dice);
        let received_rub = if in_dollars { MoneyDice::rounded(received.decimal() * rate) } else { received };
        let currency = if in_dollars { CurrencyCode::usd() } else { CurrencyCode::rub() };
        let plan = plan(received, currency.clone(), received_rub, &parts);
        if plan.refusal.is_some() || plan.allocations.is_empty() {
            continue;
        }
        if parts.iter().any(|p| p.currency == currency && currency != CurrencyCode::rub()) {
            continue;
        }
        let links = plan.allocated_rub_e4();
        if plan.surplus.raw > 0 {
            assert_eq!(links + plan.surplus_rub, received_rub, "seed {seed}");
        } else if !plan.still_owed.is_empty() {
            let last_linked = plan.allocations.last().and_then(|link| parts.iter().find(|p| p.part_id == link.part_id));
            match last_linked {
                Some(last) if plan.closes.contains(&last.part_id) => {
                    let drift = MoneyBack::tolerance(last.amount_rub_e4, true);
                    assert!((links - received_rub).magnitude() <= drift, "seed {seed}");
                }
                _ => assert_eq!(links, received_rub, "seed {seed}"),
            }
        } else {
            let last = parts.iter().max_by(|a, b| {
                (a.occurred_at, a.part_id.to_string().to_uppercase())
                    .cmp(&(b.occurred_at, b.part_id.to_string().to_uppercase()))
            });
            let drift = MoneyBack::tolerance(last.map(|p| p.amount_rub_e4).unwrap_or(AmountE4::ZERO), true);
            assert!((links - received_rub).magnitude() <= drift, "seed {seed}");
        }
        for allocation in &plan.allocations {
            assert!(allocation.amount_e4.raw > 0, "seed {seed}");
        }
    }
}
