//! Port of ApproximateAmountTests.swift.
#![allow(non_snake_case)]

use core_kit::model::{ApproximateAmount, RateSource, Transaction, TransactionKind};
use core_kit::{AmountE4, CurrencyCode, DateOnly, Decimal, Instant};

fn the_day() -> DateOnly {
    DateOnly::new(2026, 10, 7)
}

fn dollars(
    rate: Option<i64>,
    source: Option<RateSource>,
    rate_date: Option<DateOnly>,
    provisional: bool,
) -> Transaction {
    let mut transaction =
        Transaction::new(TransactionKind::Expense, Instant::now(), CurrencyCode::usd(), AmountE4::whole(10));
    transaction.amount_rub_e4 = rate.map(|r| AmountE4::whole(10 * r)).unwrap_or(AmountE4::ZERO);
    transaction.rate = rate.map(Decimal::from);
    transaction.rate_source = source;
    transaction.rate_date = Some(rate_date.unwrap_or(the_day()));
    transaction.rate_provisional = provisional;
    transaction
}

fn standard() -> Transaction {
    dollars(Some(90), Some(RateSource::Cbr), None, false)
}

fn rub() -> CurrencyCode {
    CurrencyCode::rub()
}

#[test]
fn theBanksRateOfTheDayIsApproximate() {
    assert_eq!(
        ApproximateAmount::of(&standard(), the_day(), &rub(), None),
        Some(ApproximateAmount::Approximate(AmountE4::whole(900), rub(), None))
    );
}

#[test]
fn anEarlierOrProvisionalRateSaysItsDay() {
    let earlier = DateOnly::new(2026, 10, 5);
    assert_eq!(
        ApproximateAmount::of(&dollars(Some(90), Some(RateSource::Cbr), Some(earlier), false), the_day(), &rub(), None),
        Some(ApproximateAmount::Approximate(AmountE4::whole(900), rub(), Some(earlier)))
    );
    assert_eq!(
        ApproximateAmount::of(&dollars(Some(90), Some(RateSource::Cbr), None, true), the_day(), &rub(), None),
        Some(ApproximateAmount::Approximate(AmountE4::whole(900), rub(), Some(the_day())))
    );
}

#[test]
fn aTypedRateOrAChargeIsExact() {
    assert_eq!(
        ApproximateAmount::of(&dollars(Some(90), Some(RateSource::Manual), None, false), the_day(), &rub(), None),
        Some(ApproximateAmount::Exact(AmountE4::whole(900), rub()))
    );
    let mut charged = standard();
    charged.account_currency = Some(rub());
    charged.account_amount_e4 = Some(AmountE4::whole(912));
    assert_eq!(
        ApproximateAmount::of(&charged, the_day(), &rub(), None),
        Some(ApproximateAmount::Exact(AmountE4::whole(912), rub()))
    );
}

#[test]
fn theDefaultCurrencyOrNoRateShowsNothing() {
    let mut rubles = standard();
    rubles.currency = rub();
    assert_eq!(ApproximateAmount::of(&rubles, the_day(), &rub(), None), None);
    assert_eq!(
        ApproximateAmount::of(&dollars(None, Some(RateSource::Cbr), None, false), the_day(), &rub(), None),
        None
    );
}

#[test]
fn anotherDefaultCurrencyIsConverted() {
    assert_eq!(
        ApproximateAmount::of(&standard(), the_day(), &CurrencyCode::eur(), Some(Decimal::from(100))),
        Some(ApproximateAmount::Approximate(AmountE4::whole(9), CurrencyCode::eur(), None))
    );
}

#[test]
fn itIsDisplayOnly() {
    let transaction = standard();
    let copy = transaction.clone();
    let _ = ApproximateAmount::of(&transaction, the_day(), &rub(), None);
    assert_eq!(transaction, copy);
}
