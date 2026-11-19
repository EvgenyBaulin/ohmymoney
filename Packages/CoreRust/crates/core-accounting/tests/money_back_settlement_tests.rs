//! Port of CoreAccountingTests/MoneyBackSettlementTests.swift: money back when the part changes
//! its rubles, and the property that money back balanced again keeps every ruble.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::dice::MoneyDice;
use common::*;
use core_accounting::money_back::MoneyBack;
use core_accounting::money_back_settlement::{
    MoneyBackSettlement, MoneyBackState, PartState, SettlementCompanion, SettlementLink, SettlementOutcome,
};
use core_kit::model::ReimbursementStatus;
use core_kit::{AmountE4, CurrencyCode, Uuid};

fn back() -> Uuid {
    id(9)
}
fn link() -> Uuid {
    id(90)
}
fn shortfall() -> Uuid {
    id(91)
}

fn state(
    rubles: &str,
    surplus: &str,
    currency: CurrencyCode,
    amount: Option<&str>,
    iso: &str,
    money_back_id: Option<Uuid>,
) -> MoneyBackState {
    MoneyBackState {
        id: money_back_id.unwrap_or(back()),
        occurred_at: moment(iso),
        currency,
        amount_e4: m(amount.unwrap_or(rubles)),
        amount_rub_e4: m(rubles),
        surplus_rub_e4: m(surplus),
    }
}

fn money_back(rubles: &str) -> MoneyBackState {
    state(rubles, "0", CurrencyCode::rub(), None, "2026-09-10", None)
}

fn with_surplus(rubles: &str, surplus: &str) -> MoneyBackState {
    state(rubles, surplus, CurrencyCode::rub(), None, "2026-09-10", None)
}

fn settlement_link(link_id: Uuid, money_back_id: Uuid, rubles: &str) -> SettlementLink {
    SettlementLink { id: link_id, money_back_id, amount_rub_e4: m(rubles) }
}

fn part(rubles: &str, status: ReimbursementStatus, linked: &str, own: Option<&str>) -> PartState {
    PartState {
        companions: own.map(|o| vec![SettlementCompanion { id: shortfall(), amount_rub_e4: m(o) }]).unwrap_or_default(),
        ..PartState::new(id(1), m(rubles), status, true, vec![settlement_link(link(), back(), linked)])
    }
}

fn only(state: MoneyBackState) -> HashMap<Uuid, MoneyBackState> {
    HashMap::from([(back(), state)])
}

fn map(pairs: &[(Uuid, AmountE4)]) -> HashMap<Uuid, AmountE4> {
    pairs.iter().copied().collect()
}

use ReimbursementStatus::{Expected, Returned, WrittenOff};

#[test]
fn aCheaperClosedPartGivesItsRublesToTheSurplus() {
    let outcome =
        MoneyBackSettlement::settle(&part("1800", Returned, "1840", None), &only(with_surplus("2000", "160")));
    assert_eq!(outcome.status, Returned);
    assert_eq!(outcome.links, map(&[(link(), money(1800))]));
    assert_eq!(outcome.surplus_rub, map(&[(back(), money(200))]));
    assert!(outcome.companions.is_empty());
}

#[test]
fn aDearerClosedPartTakesFromTheSurplus() {
    let outcome =
        MoneyBackSettlement::settle(&part("1900", Returned, "1840", None), &only(with_surplus("2000", "160")));
    assert_eq!(outcome.status, Returned);
    assert_eq!(outcome.links, map(&[(link(), money(1900))]));
    assert_eq!(outcome.surplus_rub, map(&[(back(), money(100))]));
}

#[test]
fn aDearerPartWithoutASurplusWaitsAgainBeyondTheDrift() {
    let beyond = MoneyBackSettlement::settle(&part("1900", Returned, "1840", None), &only(money_back("1840")));
    assert_eq!(beyond.status, Expected);
    assert!(beyond.links.is_empty() && beyond.surplus_rub.is_empty() && beyond.companions.is_empty());
    let within = MoneyBackSettlement::settle(&part("1850", Returned, "1840", None), &only(money_back("1840")));
    assert!(within.is_unchanged());
}

#[test]
fn aRefinedPartTheMoneyNowCoversCloses() {
    let covered = MoneyBackSettlement::settle(&part("265.07", Expected, "266", None), &only(money_back("266")));
    assert_eq!(covered.status, Returned);
    assert_eq!(covered.links, map(&[(link(), m("265.07"))]));
    assert_eq!(covered.surplus_rub, map(&[(back(), m("0.93"))]));
    let drift = MoneyBackSettlement::settle(&part("266.23", Expected, "266", None), &only(money_back("266")));
    assert_eq!(drift.status, Returned);
    assert!(drift.links.is_empty() && drift.surplus_rub.is_empty());
    let waits = MoneyBackSettlement::settle(&part("280", Expected, "266", None), &only(money_back("266")));
    assert!(waits.is_unchanged());
}

#[test]
fn aHandSettledPartMovesItsShortfall() {
    let money_backs = only(money_back("900"));
    let at = |rubles: &str| -> SettlementOutcome {
        MoneyBackSettlement::settle(&part(rubles, Returned, "900", Some("100")), &money_backs)
    };
    assert!(at("1010").is_unchanged());
    assert_eq!(at("1020").companions, map(&[(shortfall(), money(120))]));
    assert_eq!(at("1020").status, Returned);
    assert_eq!(at("950").companions, map(&[(shortfall(), money(50))]));
    assert!(at("950").links.is_empty());
    let cheaper = at("850");
    assert_eq!(cheaper.companions, map(&[(shortfall(), AmountE4::ZERO)]));
    assert_eq!(cheaper.links, map(&[(link(), money(850))]));
    assert_eq!(cheaper.surplus_rub, map(&[(back(), money(50))]));
}

#[test]
fn theNewestMoneyBackIsTouchedFirst() {
    let older = id(8);
    let older_link = id(80);
    let part = PartState::new(
        id(1),
        money(900),
        Returned,
        false,
        vec![settlement_link(older_link, older, "600"), settlement_link(link(), back(), "400")],
    );
    let outcome = MoneyBackSettlement::settle(
        &part,
        &HashMap::from([
            (older, state("600", "0", CurrencyCode::rub(), None, "2026-09-05", Some(older))),
            (back(), state("400", "0", CurrencyCode::rub(), None, "2026-09-10", None)),
        ]),
    );
    assert_eq!(outcome.links, map(&[(link(), money(300))]));
    assert_eq!(outcome.surplus_rub, map(&[(back(), money(100))]));
}

#[test]
fn aWrittenOffPartOrOneWithoutLinksIsLeftAlone() {
    assert!(
        MoneyBackSettlement::settle(&part("100", WrittenOff, "500", None), &only(money_back("500"))).is_unchanged()
    );
    let bare = PartState::new(id(1), money(100), Expected, false, vec![]);
    assert!(MoneyBackSettlement::settle(&bare, &HashMap::new()).is_unchanged());
}

#[test]
fn aPartClosedInItsOwnCurrencyStaysClosedAtAnyRate() {
    let dollars = only(state("1860", "0", CurrencyCode::usd(), Some("20"), "2026-09-10", None));
    let at = |rubles: &str, status: ReimbursementStatus, linked: &str| -> SettlementOutcome {
        let part = PartState {
            currency: CurrencyCode::usd(),
            previous_amount_rub_e4: Some(money(1840)),
            ..PartState::new(id(1), m(rubles), status, true, vec![settlement_link(link(), back(), linked)])
        };
        MoneyBackSettlement::settle(&part, &dollars)
    };
    let dearer = at("1900", Returned, "1840");
    assert_eq!(dearer.status, Returned);
    assert_eq!(dearer.links, map(&[(link(), money(1900))]));
    assert!(dearer.surplus_rub.is_empty() && dearer.companions.is_empty());
    let cheaper = at("1800", Returned, "1840");
    assert_eq!(cheaper.status, Returned);
    assert_eq!(cheaper.links, map(&[(link(), money(1800))]));
    assert!(cheaper.surplus_rub.is_empty());
    let half = at("1900", Expected, "920");
    assert_eq!(half.status, Expected);
    assert_eq!(half.links, map(&[(link(), money(950))]));
    assert!(half.surplus_rub.is_empty());
    let unknown = PartState {
        currency: CurrencyCode::usd(),
        ..PartState::new(id(1), money(1900), Returned, true, vec![settlement_link(link(), back(), "1840")])
    };
    assert!(MoneyBackSettlement::settle(&unknown, &dollars).is_unchanged());
}

#[test]
fn onlyMoneyInAnotherCurrencyIsBalancedAgain() {
    let rubles = id(8);
    let ruble_link = id(80);
    let part = PartState {
        currency: CurrencyCode::usd(),
        previous_amount_rub_e4: Some(money(1840)),
        ..PartState::new(
            id(1),
            money(1900),
            Returned,
            true,
            vec![settlement_link(link(), back(), "920"), settlement_link(ruble_link, rubles, "920")],
        )
    };
    let outcome = MoneyBackSettlement::settle(
        &part,
        &HashMap::from([
            (back(), state("930", "0", CurrencyCode::usd(), Some("10"), "2026-09-05", None)),
            (rubles, state("1000", "80", CurrencyCode::rub(), None, "2026-09-10", Some(rubles))),
        ]),
    );
    assert_eq!(outcome.status, Returned);
    assert_eq!(outcome.links, map(&[(link(), money(950)), (ruble_link, money(950))]));
    assert_eq!(outcome.surplus_rub, map(&[(rubles, money(50))]));
}

#[test]
fn aSurplusIsInTheMoneyBacksCurrency() {
    let dollars = state("2200", "0", CurrencyCode::usd(), Some("22"), "2026-09-10", None);
    assert_eq!(MoneyBackSettlement::surplus_amount(money(200), &dollars), money(2));
    assert_eq!(MoneyBackSettlement::surplus_amount(money(200), &money_back("2000")), money(200));
}

#[test]
fn theMoneyThatCameBackIsWrittenOnce() {
    for seed in 1..=300u64 {
        let mut dice = MoneyDice::new(seed);
        let count = dice.int(1, 3);
        let mut money_backs: HashMap<Uuid, MoneyBackState> = HashMap::new();
        let mut links: Vec<SettlementLink> = Vec::new();
        for index in 0..count as u64 {
            let linked = dice.amount(3000);
            let surplus = if dice.chance(50) { dice.amount(500) } else { AmountE4::ZERO };
            let back_id = id(100 + index);
            money_backs.insert(
                back_id,
                MoneyBackState {
                    id: back_id,
                    occurred_at: moment(&format!("2026-09-0{}", index + 1)),
                    currency: CurrencyCode::rub(),
                    amount_e4: linked + surplus,
                    amount_rub_e4: linked + surplus,
                    surplus_rub_e4: surplus,
                },
            );
            links.push(SettlementLink { id: id(200 + index), money_back_id: back_id, amount_rub_e4: linked });
        }
        let covered = AmountE4::sum(links.iter().map(|l| l.amount_rub_e4));
        let status = if dice.chance(60) { Returned } else { Expected };
        let hand_settled = status == Returned && dice.chance(30);
        let own = if hand_settled { dice.amount(800) } else { AmountE4::ZERO };
        let price = AmountE4::new(1).max(covered + own + AmountE4::new(dice.int(-2_000_000, 2_000_000)));
        let foreign = dice.chance(50);
        let part = PartState {
            companions: if hand_settled {
                vec![SettlementCompanion { id: id(300), amount_rub_e4: own }]
            } else {
                vec![]
            },
            ..PartState::new(id(1), price, status, foreign, links.clone())
        };
        let outcome = MoneyBackSettlement::settle(&part, &money_backs);
        for link in &links {
            let surplus_before =
                money_backs.get(&link.money_back_id).map(|b| b.surplus_rub_e4).unwrap_or(AmountE4::ZERO);
            let before = link.amount_rub_e4 + surplus_before;
            let linked_after = outcome.links.get(&link.id).copied().unwrap_or(link.amount_rub_e4);
            let after = linked_after + outcome.surplus_rub.get(&link.money_back_id).copied().unwrap_or(surplus_before);
            assert_eq!(before, after, "seed {seed}: money back {:?}", link.money_back_id);
            assert!(linked_after.raw >= 0, "seed {seed}");
        }
        for surplus in outcome.surplus_rub.values() {
            assert!(surplus.raw >= 0, "seed {seed}");
        }
        let linked_after =
            AmountE4::sum(links.iter().map(|l| outcome.links.get(&l.id).copied().unwrap_or(l.amount_rub_e4)));
        let own_after = AmountE4::sum(
            part.companions.iter().map(|c| outcome.companions.get(&c.id).copied().unwrap_or(c.amount_rub_e4)),
        );
        assert!(own_after.raw >= 0, "seed {seed}");
        if outcome.status == Returned {
            assert!(linked_after <= price.max(covered), "seed {seed}");
            let tolerance = MoneyBack::tolerance(price, foreign);
            assert!((price - linked_after - own_after).magnitude() <= tolerance || own_after.raw > 0, "seed {seed}");
            if price <= covered + own {
                assert_eq!(linked_after + own_after, price, "seed {seed}");
            }
        }
    }
}
