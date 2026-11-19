//! Port of KeptCashbackTests.swift.
#![allow(non_snake_case)]

use core_kit::model::{Transaction, TransactionKind};
use core_kit::{AmountE4, CurrencyCode, Instant, Money};

const AT: Instant = Instant::from_seconds(1_790_000_000);

fn operation(
    kind: TransactionKind,
    currency: CurrencyCode,
    account_currency: Option<CurrencyCode>,
    account_amount: Option<AmountE4>,
    cashback: Option<Money>,
) -> Transaction {
    Transaction {
        account_currency,
        account_amount_e4: account_amount,
        cashback,
        ..Transaction::new(kind, AT, currency, AmountE4::whole(1_000))
    }
}

fn expense(cashback: Option<Money>) -> Transaction {
    operation(TransactionKind::Expense, CurrencyCode::rub(), None, None, cashback)
}

fn money(whole: i64, currency: CurrencyCode) -> Money {
    Money::new(AmountE4::whole(whole), currency)
}

fn rub(whole: i64) -> Money {
    money(whole, CurrencyCode::rub())
}

#[test]
fn anExpenseInTheMovedCurrencyKeepsIt() {
    assert_eq!(expense(Some(rub(45))).kept_cashback(), Some(rub(45)));
    assert_eq!(expense(Some(rub(0))).kept_cashback(), Some(rub(0)));
}

#[test]
fn anotherCurrencyDropsIt() {
    assert_eq!(expense(Some(money(45, CurrencyCode::usd()))).kept_cashback(), None);
}

#[test]
fn theLegIsWhatMoved() {
    let leg = |cashback| {
        operation(
            TransactionKind::Expense,
            CurrencyCode::usd(),
            Some(CurrencyCode::rub()),
            Some(AmountE4::whole(92_000)),
            Some(cashback),
        )
    };
    let paid = leg(rub(920));
    assert_eq!(paid.moved_money().currency, CurrencyCode::rub());
    assert_eq!(paid.kept_cashback(), Some(rub(920)));
    assert_eq!(leg(money(10, CurrencyCode::usd())).kept_cashback(), None);
}

#[test]
fn anotherKindDropsIt() {
    for kind in [TransactionKind::Income, TransactionKind::Refund, TransactionKind::Reimbursement] {
        assert_eq!(operation(kind, CurrencyCode::rub(), None, None, Some(rub(45))).kept_cashback(), None, "{kind}");
    }
}

#[test]
fn noCashbackIsNone() {
    assert_eq!(expense(None).kept_cashback(), None);
}

#[test]
fn belowZeroIsDropped() {
    assert_eq!(expense(Some(Money::new(AmountE4::new(-1), CurrencyCode::rub()))).kept_cashback(), None);
}
