//! Port of CoreAccountingTests/MoneyBackCurrenciesPropertyTests.swift: money back in any
//! currency, against a model of the rule.
#![allow(non_snake_case)]

mod common;

use std::collections::{HashMap, HashSet};

use common::dice::MoneyDice;
use common::money_back_model::MoneyBackRuleModel;
use common::*;
use core_accounting::money_back::{MoneyBack, MoneyBackPlan, MoneyBackRefusal};
use core_accounting::my_expenses_rule::{MyExpensesRule, OwedPart};
use core_accounting::reimbursement_resolver::ReimbursementAllocation;
use core_kit::model::{Debt, DebtDirection, DebtType, ForWhom};
use core_kit::{AmountE4, CurrencyCode, Decimal, Uuid};

fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}
fn person() -> Uuid {
    id(40)
}
fn stranger() -> Uuid {
    id(41)
}
fn currencies() -> [CurrencyCode; 4] {
    [CurrencyCode::rub(), CurrencyCode::usd(), CurrencyCode::eur(), kzt()]
}
fn ratio(value: i64) -> Decimal {
    Decimal::from(value) / Decimal::from(10_000)
}

struct OwingBook {
    dice: MoneyDice,
    parts: Vec<OwedPart>,
    debts: Vec<Debt>,
}

impl OwingBook {
    fn rate(&mut self, currency: &CurrencyCode) -> Decimal {
        match currency.to_string().as_str() {
            "RUB" => Decimal::from(1),
            "USD" => ratio(self.dice.int(700_000, 1_109_999)),
            "EUR" => ratio(self.dice.int(800_000, 1_199_999)),
            _ => ratio(self.dice.int(1500, 2500)),
        }
    }

    fn amount(&mut self, currency: &CurrencyCode) -> AmountE4 {
        match currency.to_string().as_str() {
            "RUB" => self.dice.amount(9000),
            "USD" | "EUR" => self.dice.amount(120),
            _ => self.dice.amount(50_000),
        }
    }

    fn new(seed: u64, provisional: i64, nothing_owed: i64) -> OwingBook {
        let mut book = OwingBook { dice: MoneyDice::new(seed), parts: Vec::new(), debts: Vec::new() };
        let start = moment("2026-02-01");
        let owes_nothing = book.dice.chance(nothing_owed);
        let count = book.dice.int(1, 6) as u64;
        for index in 0..count {
            let currency = book.dice.pick(&currencies());
            let amount = book.amount(&currency);
            let rub = if currency == CurrencyCode::rub() {
                amount
            } else {
                let rate = book.rate(&currency);
                MoneyDice::rounded(amount.decimal() * rate)
            };
            let returned = if owes_nothing {
                rub
            } else if book.dice.chance(30) {
                AmountE4::new(book.dice.int(0, rub.raw - 1))
            } else {
                AmountE4::ZERO
            };
            let occurred = start.adding_seconds(book.dice.below(40) * 86_400);
            let rate_provisional = book.dice.chance(provisional);
            book.parts.push(OwedPart {
                debtor_person_id: Some(person()),
                for_whom: ForWhom::Friends,
                amount_rub_e4: rub,
                currency,
                rate_provisional,
                returned_rub_e4: returned,
                account_id: Some(id(1)),
                ..OwedPart::new(id(100 + index), id(1100 + index), occurred, amount)
            });
        }
        let debts = book.dice.int(0, 3) as u64;
        for index in 0..debts {
            let direction = book.dice.pick(&[DebtDirection::OwedToMe, DebtDirection::OwedToMe, DebtDirection::IOwe]);
            let name = book.dice.pick(&["Loan to a friend", "Rent share", "Car"]);
            let owner = book.dice.pick(&[person(), person(), stranger()]);
            let closed = book.dice.chance(30);
            book.debts.push(Debt {
                id: id(200 + index),
                person_id: Some(owner),
                closed,
                ..Debt::new(direction, DebtType::Personal, name)
            });
        }
        book
    }

    fn money(&mut self) -> (AmountE4, CurrencyCode, AmountE4) {
        let currency = self.dice.pick(&currencies());
        let received = match currency.to_string().as_str() {
            "RUB" => self.dice.amount(30_000),
            "USD" | "EUR" => self.dice.amount(400),
            _ => self.dice.amount(150_000),
        };
        let rub = if currency == CurrencyCode::rub() {
            received
        } else {
            let rate = self.rate(&currency);
            MoneyDice::rounded(received.decimal() * rate)
        };
        (received, currency, rub)
    }
}

fn plan(
    received: AmountE4,
    currency: &CurrencyCode,
    rub: AmountE4,
    provisional: bool,
    owed: &[OwedPart],
    debts: &[Debt],
) -> MoneyBackPlan {
    MoneyBack::plan(received, currency.clone(), rub, provisional, person(), owed, debts, &HashMap::new())
}

#[test]
fn thePlanIsWhatTheRuleSaysInAnyCurrency() {
    for seed in 1..=150u64 {
        let mut book = OwingBook::new(seed, 20, 10);
        let (received, currency, rub) = book.money();
        let provisional = book.dice.chance(10);
        let p = plan(received, &currency, rub, provisional, &book.parts, &book.debts);
        let model = MoneyBackRuleModel::plan(received, &currency, rub, provisional, person(), &book.parts, &book.debts);
        assert_eq!(MoneyBackRuleModel::from(&p), model, "seed {seed}");
        assert_eq!(p.currency, currency, "seed {seed}");
    }
}

#[test]
fn whatIsWrittenKeepsToTheRule() {
    for seed in 1..=150u64 {
        let mut book = OwingBook::new(seed, 20, 10);
        let (received, currency, rub) = book.money();
        let p = plan(received, &currency, rub, false, &book.parts, &book.debts);
        if p.refusal.is_some() {
            assert!(p.allocations.is_empty() && p.closes.is_empty(), "seed {seed}");
            assert_eq!(p.surplus, AmountE4::ZERO, "seed {seed}");
            continue;
        }
        let passed: HashSet<Uuid> = p.skipped_provisional.iter().copied().collect();
        let expected: HashSet<Uuid> = book
            .parts
            .iter()
            .filter(|o| o.rate_provisional && o.remaining_rub_e4().raw > 0)
            .map(|o| o.part_id)
            .collect();
        assert_eq!(passed, expected, "seed {seed}");
        for allocation in &p.allocations {
            let part =
                book.parts.iter().find(|o| o.part_id == allocation.part_id).expect("a link to a part nobody owes");
            assert!(!passed.contains(&part.part_id), "seed {seed}");
            assert!(allocation.amount_e4.raw > 0, "seed {seed}");
            assert!(allocation.amount_e4 <= part.remaining_rub_e4(), "seed {seed}");
            if p.closes.contains(&part.part_id) {
                let foreign = part.currency != CurrencyCode::rub() || currency != CurrencyCode::rub();
                assert!(
                    part.remaining_rub_e4() - allocation.amount_e4
                        <= MoneyBackRuleModel::drift(part.amount_rub_e4, foreign),
                    "seed {seed}"
                );
            }
        }
        if p.surplus.raw > 0 {
            assert!(p.still_owed.is_empty(), "seed {seed}");
            assert!(p.surplus_rub.raw > 0, "seed {seed}");
        }
    }
}

#[test]
fn aPersonWhoOwesNoPartIsSentToTheirDebtOrToIncome() {
    for seed in 1..=150u64 {
        let mut book = OwingBook::new(seed, 20, 100);
        let (received, currency, rub) = book.money();
        let provisional = book.dice.chance(50);
        let p = plan(received, &currency, rub, provisional, &book.parts, &book.debts);
        let theirs = book
            .debts
            .iter()
            .filter(|d| d.person_id == Some(person()) && d.direction == DebtDirection::OwedToMe && !d.closed)
            .min_by(|a, b| (&a.name, a.id.to_string()).cmp(&(&b.name, b.id.to_string())));
        match theirs {
            Some(debt) => assert_eq!(p.refusal, Some(MoneyBackRefusal::OwesOnDebt(debt.id)), "seed {seed}"),
            None => assert_eq!(p.refusal, Some(MoneyBackRefusal::OwesNothing), "seed {seed}"),
        }
        assert!(p.allocations.is_empty(), "seed {seed}");
    }
}

#[test]
fn tengeBackForTengePartsCloseThemAtAnyRate() {
    for seed in 1..=60u64 {
        let mut dice = MoneyDice::new(seed);
        let mut parts = Vec::new();
        let count = dice.int(1, 5) as u64;
        for index in 0..count {
            let amount = dice.amount(50_000);
            let rub =
                MoneyDice::rounded(amount.decimal() * Decimal::from(dice.int(1500, 2500)) / Decimal::from(10_000));
            parts.push(OwedPart {
                debtor_person_id: Some(id(40)),
                amount_rub_e4: rub,
                currency: kzt(),
                ..OwedPart::new(
                    id(100 + index),
                    id(1100 + index),
                    moment("2026-02-01").adding_seconds(index as i64 * 86_400),
                    amount,
                )
            });
        }
        let owed = AmountE4::sum(parts.iter().map(|o| o.amount_e4));
        let rate = ratio(dice.int(1000, 3000));
        let p = MoneyBack::plan(
            owed,
            kzt(),
            MoneyDice::rounded(owed.decimal() * rate),
            false,
            id(40),
            &parts,
            &[],
            &HashMap::new(),
        );
        assert_eq!(
            p.closes.iter().copied().collect::<HashSet<_>>(),
            parts.iter().map(|o| o.part_id).collect::<HashSet<_>>(),
            "seed {seed}"
        );
        assert!(p.still_owed.is_empty() && p.surplus == AmountE4::ZERO, "seed {seed}");
        assert_eq!(p.allocated_rub_e4(), AmountE4::sum(parts.iter().map(|o| o.amount_rub_e4)), "seed {seed}");
    }
}

#[test]
fn aPartWithNothingLeftInTheMoneysCurrencyClosesWithItsCrumbs() {
    let older = OwedPart {
        debtor_person_id: Some(id(40)),
        amount_rub_e4: money(450),
        currency: CurrencyCode::usd(),
        ..OwedPart::new(id(100), id(1100), moment("2026-02-01"), money(5))
    };
    let crumbs = OwedPart {
        debtor_person_id: Some(id(40)),
        amount_rub_e4: money(900),
        currency: CurrencyCode::usd(),
        returned_rub_e4: m("899.998"),
        ..OwedPart::new(id(101), id(1101), moment("2026-02-02"), money(10))
    };
    let p = MoneyBack::plan(
        money(5),
        CurrencyCode::usd(),
        money(460),
        false,
        id(40),
        &[older, crumbs],
        &[],
        &HashMap::new(),
    );
    assert_eq!(p.closes, vec![id(100), id(101)]);
    assert_eq!(
        p.allocations,
        vec![
            ReimbursementAllocation { part_id: id(100), amount_e4: money(450) },
            ReimbursementAllocation { part_id: id(101), amount_e4: m("0.002") },
        ]
    );
    assert!(p.still_owed.is_empty() && p.surplus == AmountE4::ZERO);
}

#[test]
fn eurosForADollarPartGoThroughRubles() {
    let part = OwedPart {
        debtor_person_id: Some(id(40)),
        amount_rub_e4: money(5000),
        currency: CurrencyCode::usd(),
        ..OwedPart::new(id(100), id(1100), moment("2026-02-01"), m("55.56"))
    };
    let p = MoneyBack::plan(money(50), CurrencyCode::eur(), money(5000), false, id(40), &[part], &[], &HashMap::new());
    assert_eq!(p.closes, vec![id(100)]);
    assert_eq!(p.allocations, vec![ReimbursementAllocation { part_id: id(100), amount_e4: money(5000) }]);
    assert!(p.surplus == AmountE4::ZERO && p.still_owed.is_empty());
}

struct NearAPart {
    plan: MoneyBackPlan,
    model: MoneyBackRuleModel,
    parts: Vec<OwedPart>,
    over: bool,
}

fn near_a_part(seed: u64) -> NearAPart {
    let mut book = OwingBook::new(seed, 0, 0);
    let currency = book.dice.pick(&currencies());
    let rate = book.rate(&currency);
    let unit = AmountE4::whole(1000);
    let unit_rub = if currency == CurrencyCode::rub() { unit } else { MoneyDice::rounded(unit.decimal() * rate) };
    let mut parts: Vec<OwedPart> = book.parts.iter().filter(|o| o.remaining_rub_e4().raw > 0).cloned().collect();
    parts.sort_by(MyExpensesRule::oldest_first_order);
    let needs: Vec<AmountE4> = parts.iter().map(|o| MoneyBackRuleModel::need(o, &currency, unit, unit_rub)).collect();
    let stop = book.dice.below(parts.len() as i64) as usize;
    let up_to = AmountE4::sum(needs[..(stop + 1).min(needs.len())].iter().copied());
    let rubles = Decimal::from(book.dice.int(-8000, 2000)) / Decimal::from(100);
    let shift = if currency == CurrencyCode::rub() { rubles } else { rubles / rate };
    let received = AmountE4::new(1).max(MoneyDice::rounded(up_to.decimal() + shift));
    let received_rub = if currency == CurrencyCode::rub() {
        received
    } else {
        MoneyDice::rounded(received.decimal() * unit_rub.decimal() / unit.decimal())
    };
    let plan = plan(received, &currency, received_rub, false, &book.parts, &[]);
    let model = MoneyBackRuleModel::plan(received, &currency, received_rub, false, person(), &book.parts, &[]);
    NearAPart { plan, model, parts: book.parts, over: received > AmountE4::sum(needs.iter().copied()) }
}

#[test]
fn moneyRunningOutNearAPartIsWhatTheRuleSays() {
    for seed in 1..=150u64 {
        let near = near_a_part(seed);
        assert_eq!(MoneyBackRuleModel::from(&near.plan), near.model, "seed {seed}");
    }
}

#[test]
fn moneyRunningOutNearAPartReachesTheDrift() {
    let (mut closed_within, mut left_just_over, mut over_is_income) = (0, 0, 0);
    for seed in 1..=150u64 {
        let near = near_a_part(seed);
        for allocation in &near.plan.allocations {
            let Some(part) = near.parts.iter().find(|o| o.part_id == allocation.part_id) else { continue };
            let rest = part.remaining_rub_e4() - allocation.amount_e4;
            if near.plan.closes.contains(&part.part_id) && rest.raw > 0 {
                closed_within += 1;
            }
            if !near.plan.closes.contains(&part.part_id) && rest <= AmountE4::whole(100) {
                left_just_over += 1;
            }
        }
        if near.over && near.plan.surplus.raw > 0 {
            over_is_income += 1;
        }
    }
    assert!(
        closed_within > 5 && left_just_over > 5 && over_is_income > 5,
        "{closed_within}, {left_just_over}, {over_is_income}"
    );
}

#[test]
fn theRandomBooksReachEveryCase() {
    let mut refusals: HashSet<String> = HashSet::new();
    let (mut passed_over, mut third, mut surplus) = (0, 0, 0);
    for seed in 1..=150u64 {
        let mut book = OwingBook::new(seed, 20, 10);
        let (received, currency, rub) = book.money();
        let provisional = book.dice.chance(10);
        let p = plan(received, &currency, rub, provisional, &book.parts, &book.debts);
        refusals.insert(p.refusal.map(|r| format!("{r:?}")).unwrap_or_else(|| "none".into()));
        if !p.skipped_provisional.is_empty() && p.refusal.is_none() {
            passed_over += 1;
        }
        if p.surplus.raw > 0 {
            surplus += 1;
        }
        if p.refusal.is_none()
            && book.parts.iter().any(|o| o.currency != currency && o.currency != CurrencyCode::rub())
            && currency != CurrencyCode::rub()
        {
            third += 1;
        }
    }
    for wanted in ["none", "OwesNothing", "OnlyProvisional", "ProvisionalRate", "ProvisionalPartsOwed"] {
        assert!(refusals.iter().any(|r| r.starts_with(wanted)), "{wanted} never happens: {refusals:?}");
    }
    assert!(refusals.iter().any(|r| r.starts_with("OwesOnDebt")), "{refusals:?}");
    assert!(passed_over > 5 && third > 5 && surplus > 5, "{passed_over}, {third}, {surplus}");
}
