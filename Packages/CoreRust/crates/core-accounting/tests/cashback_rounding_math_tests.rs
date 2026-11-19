//! Port of CoreAccountingTests/CashbackRoundingMathTests.swift: the cashback expected, rounded as
//! the account says.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::cashback::{CashbackFixture, Op};
use common::*;
use core_accounting::cards::cashback::{CashbackMath, CashbackRuleBook, CashbackSource};
use core_kit::model::{
    CashbackPercent, CashbackRounding, Direction, Precision, TransactionDraft, TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, CurrencyCode, Decimal, Money, Uuid};

fn book(f: &CashbackFixture, account: Uuid, rounding: CashbackRounding) -> CashbackRuleBook {
    let mut accounts = f.accounts.clone();
    let index = accounts.iter().position(|a| a.id == account).unwrap();
    accounts[index].cashback_rounding = rounding;
    CashbackRuleBook::new(&f.rules, f.tree.clone(), &f.cards, &accounts, &[])
}

fn whole(direction: Direction) -> CashbackRounding {
    CashbackRounding { precision: Precision::Whole, direction }
}

fn cents() -> CashbackRounding {
    CashbackRounding { precision: Precision::Cents, ..CashbackRounding::standard() }
}

fn with(f: &CashbackFixture, entry: &TransactionEntry, book: &CashbackRuleBook) -> AmountE4 {
    f.expected_with(entry, &HashMap::new(), Some(book)).unwrap().money.amount
}

fn cafes(f: &CashbackFixture, amount: i64) -> TransactionEntry {
    f.operation("09-12", &[(Some(f.cafes), money(amount))], Some(f.alfa), Op::default())
}

#[test]
fn aNewAccountRoundsToWholeUnits() {
    let f = CashbackFixture::new();
    let expectation = f.expected(&cafes(&f, 350)).unwrap();
    assert_eq!(expectation.money.amount, money(18));
    assert_eq!(expectation.rubles, money(18));
}

#[test]
fn downAndUp() {
    let f = CashbackFixture::new();
    let coffee = cafes(&f, 350);
    let down = book(&f, f.alfa, whole(Direction::Down));
    assert_eq!(with(&f, &coffee, &down), money(17));
    let up = book(&f, f.alfa, whole(Direction::Up));
    assert_eq!(with(&f, &coffee, &up), money(18));
    let cheap = cafes(&f, 21);
    assert_eq!(with(&f, &cheap, &down), money(1));
    assert_eq!(with(&f, &cheap, &up), money(2));
    assert_eq!(f.expected(&cheap).unwrap().money.amount, money(1));
}

#[test]
fn aKopeckAccountKeepsTheKopecks() {
    let f = CashbackFixture::new();
    assert_eq!(with(&f, &cafes(&f, 350), &book(&f, f.alfa, cents())), m("17.5"));
}

#[test]
fn aSplitIsRoundedOnce() {
    let f = CashbackFixture::new();
    let split = f.operation(
        "09-12",
        &[(Some(f.cafes), money(110)), (Some(f.supermarkets), money(110))],
        Some(f.alfa),
        Op::default(),
    );
    assert_eq!(f.expected(&split).unwrap().money.amount, money(9));
}

#[test]
fn aRefundIsRoundedLikeAPurchase() {
    let f = CashbackFixture::new();
    let refund = f.operation(
        "09-12",
        &[(Some(f.cafes), money(350))],
        Some(f.alfa),
        Op { kind: TransactionKind::Refund, ..Op::default() },
    );
    assert_eq!(f.expected(&refund).unwrap().money.amount, money(-18));
    assert_eq!(with(&f, &refund, &book(&f, f.alfa, whole(Direction::Down))), money(-17));
}

#[test]
fn aTypedFigureIsNotRounded() {
    let f = CashbackFixture::new();
    let typed = f.operation(
        "09-12",
        &[(Some(f.cafes), money(350))],
        Some(f.alfa),
        Op { cashback: Some(Money::new(m("17.5"), CurrencyCode::rub())), ..Op::default() },
    );
    let expectation = f.expected(&typed).unwrap();
    assert_eq!(expectation.money.amount, m("17.5"));
    assert_eq!(expectation.source, CashbackSource::Override);
}

#[test]
fn aTypedPercentFollowsTheRounding() {
    let f = CashbackFixture::new();
    let draft = TransactionDraft {
        kind: TransactionKind::Expense,
        occurred_at: f.at("09-12"),
        currency: CurrencyCode::rub(),
        amount: m("123.45"),
        payment_method_id: Some(f.alfa),
        ..Default::default()
    };
    let five = CashbackPercent::from_decimal(Decimal::from(5)).unwrap();
    assert_eq!(CashbackMath::amount(five, &draft, &CashbackRounding::standard()).unwrap().amount, money(6));
    assert_eq!(CashbackMath::amount(five, &draft, &cents()).unwrap().amount, m("6.17"));
    assert_eq!(CashbackMath::amount(five, &draft, &whole(Direction::Up)).unwrap().amount, money(7));
}

#[test]
fn aDebtPaymentEarnsNothing() {
    let f = CashbackFixture::new();
    let payment = f.operation("09-25", &[(Some(f.loans), money(15_000))], Some(f.alfa), Op::default());
    assert!(!CashbackMath::earns(&payment, &f.tree));
    assert!(f.expected(&payment).is_none());
    let on_black = f.operation(
        "09-25",
        &[(Some(f.loans), money(15_000))],
        Some(f.t_bank),
        Op { card: Some(f.black), ..Op::default() },
    );
    assert!(f.expected(&on_black).is_none());
}

#[test]
fn aSplitWithADebtPartEarnsOnTheRest() {
    let f = CashbackFixture::new();
    let split =
        f.operation("09-12", &[(Some(f.cafes), money(600)), (Some(f.loans), money(400))], Some(f.alfa), Op::default());
    assert!(CashbackMath::earns(&split, &f.tree));
    assert_eq!(f.expected(&split).unwrap().money.amount, money(30));
}

#[test]
fn creditAndGoalsStillEarnNothing() {
    let f = CashbackFixture::new();
    let on_credit = f.operation(
        "09-12",
        &[(Some(f.cafes), money(350))],
        Some(f.alfa),
        Op { credit: Some(id(700)), ..Op::default() },
    );
    assert!(f.expected(&on_credit).is_none());
    let goal = f.operation("09-12", &[(Some(f.goal_trip), money(350))], Some(f.alfa), Op::default());
    assert!(f.expected(&goal).is_none());
}
