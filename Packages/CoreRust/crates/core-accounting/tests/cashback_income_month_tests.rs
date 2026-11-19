//! Port of CoreAccountingTests/CashbackIncomeMonthTests.swift: the month of a cashback income.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::cards::cashback_account::CashbackIncomeMonth;
use core_accounting::category_tree::CategoryTree;
use core_kit::model::{CashbackPayout, CategoryKind, PaymentMethod};
use core_kit::{CalendarContext, DateOnly, Uuid};

fn t_bank() -> Uuid {
    id(1)
}
fn bonus() -> Uuid {
    id(2)
}
fn alfa() -> Uuid {
    id(3)
}
fn cashback() -> Uuid {
    id(10)
}
fn cashback_card() -> Uuid {
    id(11)
}
fn salary() -> Uuid {
    id(12)
}

fn tree() -> CategoryTree {
    CategoryTree::new(&[
        category(cashback(), None, CategoryKind::Income, "Cashback", None, None),
        category(cashback_card(), Some(cashback()), CategoryKind::Income, "Black", None, None),
        category(salary(), None, CategoryKind::Income, "Salary", None, None),
    ])
}

fn accounts(
    payout: Option<CashbackPayout>,
    points: Option<Uuid>,
    bonus_payout: Option<CashbackPayout>,
) -> Vec<PaymentMethod> {
    vec![
        PaymentMethod {
            id: t_bank(),
            name: "T-Bank".into(),
            cashback_payout: payout,
            cashback_points_account_id: points,
            ..Default::default()
        },
        PaymentMethod { id: bonus(), name: "Bonus".into(), cashback_payout: bonus_payout, ..Default::default() },
        PaymentMethod { id: alfa(), name: "Alfa".into(), ..Default::default() },
    ]
}

#[derive(Default)]
struct Ask {
    category: Option<Uuid>,
    account: Option<Uuid>,
    points: Option<Uuid>,
    bonus_payout: Option<CashbackPayout>,
    categories: Option<Vec<Option<Uuid>>>,
}

fn month_with(day: &str, payout: Option<CashbackPayout>, ask: Ask) -> String {
    let categories = ask.categories.unwrap_or_else(|| vec![Some(ask.category.unwrap_or(cashback()))]);
    CashbackIncomeMonth::month(
        DateOnly::from_iso(day).unwrap(),
        &categories,
        Some(ask.account.unwrap_or(t_bank())),
        Some(cashback()),
        &tree(),
        &accounts(payout, ask.points, ask.bonus_payout),
        &CalendarContext::utc(),
    )
    .iso()
}

fn month(day: &str, payout: Option<CashbackPayout>) -> String {
    month_with(day, payout, Ask::default())
}

#[test]
fn onOrBeforeThePayoutDayItIsTheMonthBefore() {
    let later = CashbackPayout::later(10);
    assert_eq!(month("2026-10-08", later.clone()), "2026-09");
    assert_eq!(month("2026-10-10", later.clone()), "2026-09");
    assert_eq!(month("2026-10-01", later.clone()), "2026-09");
    assert_eq!(month("2026-10-11", later), "2026-10");
}

#[test]
fn theEndOfTheMonthCoversTheWholeMonth() {
    let end = CashbackPayout::later(31);
    assert_eq!(month("2026-10-31", end.clone()), "2026-09");
    assert_eq!(month("2026-10-15", end.clone()), "2026-09");
    assert_eq!(month("2027-02-28", end), "2027-01");
    assert_eq!(month("2027-02-28", CashbackPayout::later(30)), "2027-01");
}

#[test]
fn januaryIsForDecemberOfTheYearBefore() {
    assert_eq!(month("2027-01-05", CashbackPayout::later(10)), "2026-12");
}

#[test]
fn aBankThatPaysWithThePurchaseOrHasNotSaidKeepsTheMonthOfTheDate() {
    assert_eq!(month("2026-10-08", Some(CashbackPayout::IMMEDIATELY)), "2026-10");
    assert_eq!(month("2026-10-08", None), "2026-10");
}

#[test]
fn onlyCashbackMovesBack() {
    let later = CashbackPayout::later(10);
    assert_eq!(month_with("2026-10-08", later.clone(), Ask { category: Some(salary()), ..Ask::default() }), "2026-10");
    assert_eq!(
        month_with("2026-10-08", later.clone(), Ask { category: Some(cashback_card()), ..Ask::default() }),
        "2026-09"
    );
    let both = Ask { categories: Some(vec![Some(cashback()), Some(salary())]), ..Ask::default() };
    assert_eq!(month_with("2026-10-08", later.clone(), both), "2026-10");
    assert_eq!(
        month_with("2026-10-08", later.clone(), Ask { categories: Some(vec![None]), ..Ask::default() }),
        "2026-10"
    );
    assert_eq!(month_with("2026-10-08", later, Ask { categories: Some(vec![]), ..Ask::default() }), "2026-10");
}

#[test]
fn withoutTheSettingOrAnAccountNothingMoves() {
    let later = CashbackPayout::later(10);
    let day = DateOnly::from_iso("2026-10-08").unwrap();
    let all = accounts(later, None, None);
    assert_eq!(
        CashbackIncomeMonth::month(
            day,
            &[Some(cashback())],
            Some(t_bank()),
            None,
            &tree(),
            &all,
            &CalendarContext::utc()
        )
        .iso(),
        "2026-10"
    );
    assert_eq!(
        CashbackIncomeMonth::month(
            day,
            &[Some(cashback())],
            None,
            Some(cashback()),
            &tree(),
            &all,
            &CalendarContext::utc()
        )
        .iso(),
        "2026-10"
    );
}

#[test]
fn onAPointsAccountTheEarningAccountDecides() {
    let later = CashbackPayout::later(10);
    assert_eq!(
        month_with(
            "2026-10-08",
            later.clone(),
            Ask { account: Some(bonus()), points: Some(bonus()), ..Ask::default() }
        ),
        "2026-09"
    );
    assert_eq!(
        month_with(
            "2026-10-08",
            Some(CashbackPayout::IMMEDIATELY),
            Ask { account: Some(bonus()), points: Some(bonus()), bonus_payout: later.clone(), ..Ask::default() }
        ),
        "2026-10"
    );
    assert_eq!(
        month_with("2026-10-08", None, Ask { account: Some(bonus()), bonus_payout: later.clone(), ..Ask::default() }),
        "2026-09"
    );
    assert_eq!(month_with("2026-10-08", later, Ask { account: Some(alfa()), ..Ask::default() }), "2026-10");
}
