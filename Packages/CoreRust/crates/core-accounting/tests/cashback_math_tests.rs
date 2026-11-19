//! Port of CoreAccountingTests/CashbackMathTests.swift: expected cashback of an operation.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::cashback::{CashbackFixture, Op, kopecks};
use common::*;
use core_accounting::cards::cashback::{CashbackHolder, CashbackMath, CashbackRuleBook, CashbackSource};
use core_kit::model::{CashbackPercent, CashbackRounding, CashbackRule, PartDraft, TransactionDraft, TransactionKind};
use core_kit::{CalendarContext, CurrencyCode, Money};

fn rub(text: &str) -> Money {
    Money::new(m(text), CurrencyCode::rub())
}

fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}

#[test]
fn simplePurchase() {
    let f = CashbackFixture::new();
    let coffee = f.operation(
        "09-12",
        &[(Some(f.coffee), money(350))],
        Some(f.t_bank),
        Op { card: Some(f.black), ..Op::default() },
    );
    let expected = f.expected(&coffee).unwrap();
    assert_eq!(expected.money, rub("35"));
    assert_eq!(expected.rubles, money(35));
    assert_eq!(expected.holder, Some(CashbackHolder::Card(f.black)));
    assert_eq!(expected.source, CashbackSource::Rules(vec![id(303)]));
}

#[test]
fn splitSumsExactlyThenRounds() {
    let f = CashbackFixture::new();
    let split = f.operation(
        "09-15",
        &[(Some(f.supermarkets), money(2000)), (Some(f.home), money(1000))],
        Some(f.t_bank),
        Op { card: Some(f.black), ..Op::default() },
    );
    let expected = f.expected(&split).unwrap();
    assert_eq!(expected.money, rub("70"));
    assert_eq!(expected.source, CashbackSource::Rules(vec![id(304), id(306)]));
}

#[test]
fn rubleLegIsTheBase() {
    let f = CashbackFixture::new();
    let netflix = f.operation(
        "09-16",
        &[(Some(f.subscriptions), money(20))],
        Some(f.t_bank),
        Op { currency: CurrencyCode::usd(), card: Some(f.black), leg: Some(rub("1850")), ..Op::default() },
    );
    let expected = f.expected(&netflix).unwrap();
    assert_eq!(expected.money, rub("18.5"));
    assert_eq!(expected.rubles, m("18.5"));
}

#[test]
fn accountInTenge() {
    let f = CashbackFixture::new();
    let taxi = f.operation(
        "09-17",
        &[(Some(f.cinema), money(5000))],
        Some(f.kaspi),
        Op { currency: kzt(), rubles: Some(money(900)), ..Op::default() },
    );
    let expected = f.expected(&taxi).unwrap();
    assert_eq!(expected.money, Money::new(money(100), kzt()));
    assert_eq!(expected.rubles, money(18));
    assert_eq!(expected.holder, Some(CashbackHolder::Account(f.kaspi)));
}

#[test]
fn splitWithForeignLeg() {
    let f = CashbackFixture::new();
    let dinner = f.operation(
        "09-18",
        &[(Some(f.cafes), money(30)), (Some(f.home), money(20))],
        Some(f.t_bank),
        Op { currency: CurrencyCode::usd(), card: Some(f.black), leg: Some(rub("4600")), ..Op::default() },
    );
    assert_eq!(f.expected(&dinner).unwrap().money, rub("294.4"));
}

#[test]
fn roundsOnceHalfAwayFromZero() {
    let f = CashbackFixture::new();
    let pharmacy = f.operation(
        "09-14",
        &[(Some(f.pharmacy), m("1234.56"))],
        Some(f.t_bank),
        Op { card: Some(f.black), ..Op::default() },
    );
    assert_eq!(f.expected(&pharmacy).unwrap().money, rub("12.35"));
    let tiny = CashbackRuleBook::new(
        &[CashbackRule {
            account_id: f.t_bank,
            card_id: Some(f.black),
            percent: CashbackPercent::from_e4(100).unwrap(),
            ..Default::default()
        }],
        f.tree.clone(),
        &f.cards,
        &f.accounts,
        &[],
    );
    let bread =
        f.operation("09-14", &[(Some(f.home), money(50))], Some(f.t_bank), Op { card: Some(f.black), ..Op::default() });
    assert_eq!(f.expected_with(&bread, &HashMap::new(), Some(&tiny)).unwrap().money, rub("0.01"));
}

#[test]
fn tiedRefundLowersThePurchase() {
    let f = CashbackFixture::new();
    let jacket = f.operation(
        "09-20",
        &[(Some(f.clothes), money(10000))],
        Some(f.t_bank),
        Op { card: Some(f.black), ..Op::default() },
    );
    let expected = f.expected_with(&jacket, &HashMap::from([(id(1000), money(4000))]), None).unwrap();
    assert_eq!(expected.money, rub("60"));
}

#[test]
fn overrideScaledByRefund() {
    let f = CashbackFixture::new();
    let jacket = f.operation(
        "09-20",
        &[(Some(f.clothes), money(10000))],
        Some(f.t_bank),
        Op { card: Some(f.black), cashback: Some(rub("120")), ..Op::default() },
    );
    let whole = f.expected(&jacket).unwrap();
    assert!(whole.money == rub("120") && whole.source == CashbackSource::Override);
    let after = f.expected_with(&jacket, &HashMap::from([(id(1000), money(4000))]), None).unwrap();
    assert_eq!(after.money, rub("72"));
}

#[test]
fn untiedRefundIsNegative() {
    let f = CashbackFixture::new();
    let refund = f.operation(
        "09-22",
        &[(Some(f.clothes), money(500))],
        Some(f.t_bank),
        Op { kind: TransactionKind::Refund, card: Some(f.black), ..Op::default() },
    );
    let expected = f.expected(&refund).unwrap();
    assert_eq!(expected.money, rub("-5"));
    assert_eq!(expected.rubles, money(-5));
}

#[test]
fn tiedRefundItselfIsZero() {
    let f = CashbackFixture::new();
    let refund = f.operation(
        "10-05",
        &[(Some(f.clothes), money(4000))],
        Some(f.t_bank),
        Op { kind: TransactionKind::Refund, card: Some(f.black), refund_of: Some(id(1000)), ..Op::default() },
    );
    assert!(f.expected(&refund).is_none());
}

#[test]
fn goalCreditBookkeepingFeeIncomeMoneyBackEarnNothing() {
    let f = CashbackFixture::new();
    let on =
        |category: core_kit::Uuid, kind: TransactionKind, credit: Option<core_kit::Uuid>, external: Option<String>| {
            f.operation(
                "09-10",
                &[(Some(category), money(5000))],
                Some(f.t_bank),
                Op { kind, card: Some(f.black), credit, external_id: external, ..Op::default() },
            )
        };
    let lower = |u: core_kit::Uuid| u.to_string().to_lowercase();
    let e = TransactionKind::Expense;
    assert!(f.expected(&on(f.goal_trip, e, None, None)).is_none());
    assert!(f.expected(&on(f.home, e, Some(id(500)), None)).is_none());
    assert!(
        f.expected(&on(f.home, e, None, Some(format!("reconcile:{}:{}", lower(id(600)), lower(id(601)))))).is_none()
    );
    assert!(f.expected(&on(f.home, e, None, Some(format!("transfer:{}:fee", lower(id(602)))))).is_none());
    assert!(f.expected(&on(f.salary, TransactionKind::Income, None, None)).is_none());
    assert!(f.expected(&on(f.home, TransactionKind::Reimbursement, None, None)).is_none());
    assert!(f.expected(&on(f.home, e, None, Some(format!("sched:{}:2026-09-10", lower(id(603)))))).is_some());
}

#[test]
fn overrideInAnotherCurrencyIsIgnored() {
    let f = CashbackFixture::new();
    let coffee = f.operation(
        "09-12",
        &[(Some(f.coffee), money(350))],
        Some(f.t_bank),
        Op { card: Some(f.black), cashback: Some(Money::new(money(1), CurrencyCode::usd())), ..Op::default() },
    );
    let expected = f.expected(&coffee).unwrap();
    assert!(expected.money == rub("35") && expected.source == CashbackSource::Rules(vec![id(303)]));
}

#[test]
fn overrideZeroMeansZero() {
    let f = CashbackFixture::new();
    let coffee = f.operation(
        "09-12",
        &[(Some(f.coffee), money(350))],
        Some(f.t_bank),
        Op { card: Some(f.black), cashback: Some(rub("0")), ..Op::default() },
    );
    let expected = f.expected(&coffee).unwrap();
    assert!(expected.money == rub("0") && expected.source == CashbackSource::Override);
}

#[test]
fn noRuleForAnyPartIsNil() {
    let f = CashbackFixture::new();
    let cash = f.operation("09-12", &[(Some(f.coffee), money(200))], Some(f.cash), Op::default());
    assert!(f.expected(&cash).is_none());
    let t_bank = f.operation("09-12", &[(Some(f.coffee), money(300))], Some(f.t_bank), Op::default());
    assert!(f.expected(&t_bank).is_none());
}

#[test]
fn aDraftIsPricedLikeTheSavedOperation() {
    let f = CashbackFixture::new();
    let draft = TransactionDraft {
        occurred_at: f.at("09-12"),
        amount: money(350),
        payment_method_id: Some(f.t_bank),
        parts: vec![PartDraft { category_id: Some(f.coffee), amount: money(350), ..Default::default() }],
        card_id: Some(f.black),
        ..Default::default()
    };
    let expected = CashbackMath::expected_draft(
        &draft,
        Some(CashbackHolder::Card(f.black)),
        &f.book,
        &f.tree,
        &CalendarContext::utc(),
    )
    .unwrap();
    assert_eq!(expected.money, rub("35"));
}

#[test]
fn aTypedPercentOfTheDraftsBase() {
    let f = CashbackFixture::new();
    let mut draft = TransactionDraft {
        occurred_at: f.at("09-14"),
        amount: money(1000),
        payment_method_id: Some(f.t_bank),
        parts: vec![PartDraft { category_id: Some(f.pharmacy), amount: money(1000), ..Default::default() }],
        ..Default::default()
    };
    let seven = CashbackPercent::from_e4(70_000).unwrap();
    assert_eq!(CashbackMath::amount(seven, &draft, &kopecks()), Some(rub("70")));
    draft.currency = CurrencyCode::usd();
    draft.amount = money(20);
    draft.account_currency = Some(CurrencyCode::rub());
    draft.account_amount = Some(money(1850));
    assert_eq!(CashbackMath::amount(seven, &draft, &kopecks()), Some(rub("129.5")));
    assert_eq!(CashbackMath::amount(seven, &draft, &CashbackRounding::standard()), Some(rub("130")));
}
