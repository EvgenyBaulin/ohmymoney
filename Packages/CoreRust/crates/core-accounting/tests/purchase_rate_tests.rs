//! Port of CoreAccountingTests/PurchaseRateTests.swift: a purchase in another currency at the
//! rate it cost, and written again at a rate typed from the statement.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::my_expenses_rule::OwedPart;
use core_accounting::purchase_rate::PurchaseRate;
use core_kit::model::{RateSource, Transaction, TransactionEntry, TransactionKind, TransactionPart};
use core_kit::{AmountE4, CurrencyCode, Decimal};

fn purchase(amount: &str, rubles: &str, parts: Option<&[&str]>, leg: Option<(CurrencyCode, &str)>) -> TransactionEntry {
    let amounts: Vec<&str> = parts.map(|p| p.to_vec()).unwrap_or_else(|| vec![amount]);
    let weights: Vec<AmountE4> = amounts.iter().map(|a| m(a)).collect();
    let shares = m(rubles).allocated(&weights, m(amount));
    TransactionEntry {
        transaction: Transaction {
            id: id(1),
            rate: Some(Decimal::from(92)),
            rate_date: Some(day("2026-09-01")),
            rate_source: Some(RateSource::Cbr),
            rate_provisional: true,
            amount_rub_e4: m(rubles),
            payment_method_id: Some(id(2)),
            account_currency: leg.as_ref().map(|l| l.0.clone()),
            account_amount_e4: leg.as_ref().map(|l| m(l.1)),
            ..Transaction::new(TransactionKind::Expense, moment("2026-09-01"), CurrencyCode::usd(), m(amount))
        },
        parts: amounts
            .iter()
            .zip(shares.iter())
            .enumerate()
            .map(|(index, (amount, share))| TransactionPart {
                id: id(10 + index as u64),
                amount_rub_e4: *share,
                ..TransactionPart::new(id(1), m(amount))
            })
            .collect(),
    }
}

/// 20 $ charged 1,800 ₽ on the ruble card cost 90 a dollar; typed 88, it is 1,760 ₽ — the part,
/// and what the card was charged — at a manual rate that is no longer provisional.
#[test]
fn repricingRewritesRublesPartsAndARubleLeg() {
    let entry = purchase("20", "1800", None, Some((CurrencyCode::rub(), "1800")));
    assert_eq!(PurchaseRate::cost_rate(&entry.transaction), Some(Decimal::from(90)));
    let repriced = PurchaseRate::repriced(&entry, Decimal::from(88), day("2026-09-20")).unwrap();
    assert_eq!(repriced.transaction.amount_rub_e4, money(1760));
    assert_eq!(repriced.transaction.account_amount_e4, Some(money(1760)));
    assert_eq!(repriced.transaction.rate, Some(Decimal::from(88)));
    assert_eq!(repriced.transaction.rate_source, Some(RateSource::Manual));
    assert!(!repriced.transaction.rate_provisional);
    assert_eq!(repriced.transaction.rate_date, Some(day("2026-09-20")));
    assert_eq!(repriced.parts.iter().map(|p| p.amount_rub_e4).collect::<Vec<_>>(), vec![money(1760)]);

    let split = purchase("10", "900", Some(&["3.33", "3.33", "3.34"]), None);
    let three = PurchaseRate::repriced(&split, "88.8888".parse::<Decimal>().unwrap(), day("2026-09-20")).unwrap();
    assert_eq!(three.transaction.amount_rub_e4, m("888.888"));
    assert_eq!(AmountE4::sum(three.parts.iter().map(|p| p.amount_rub_e4)), three.transaction.amount_rub_e4);
}

/// A charge in tenge on the account stays what the account was charged.
#[test]
fn aNonRubleLegStaysWhenRepriced() {
    let entry = purchase("20", "1800", None, Some((CurrencyCode::new("KZT"), "10000")));
    let repriced = PurchaseRate::repriced(&entry, Decimal::from(91), day("2026-09-20")).unwrap();
    assert_eq!(repriced.transaction.amount_rub_e4, money(1820));
    assert_eq!(repriced.transaction.account_currency, Some(CurrencyCode::new("KZT")));
    assert_eq!(repriced.transaction.account_amount_e4, Some(money(10000)));
}

#[test]
fn costRateIsRublesOverAmount() {
    assert_eq!(
        PurchaseRate::cost_rate(&purchase("3", "271", None, None).transaction),
        Some(Decimal::from(271) / Decimal::from(3))
    );
    let mut rubles = purchase("20", "1800", None, None).transaction;
    rubles.currency = CurrencyCode::rub();
    assert_eq!(PurchaseRate::cost_rate(&rubles), None);
}

/// The owed parts of the repriced purchase take its rubles; others stay.
#[test]
fn owedPartsFollowTheRepricedPurchase() {
    let entry = purchase("20", "1800", None, None);
    let repriced = PurchaseRate::repriced(&entry, Decimal::from(88), day("2026-09-20")).unwrap();
    let mine = OwedPart {
        amount_rub_e4: money(1800),
        currency: CurrencyCode::usd(),
        rate_provisional: true,
        ..OwedPart::new(id(10), id(1), moment("2026-09-01"), money(20))
    };
    let other = OwedPart::new(id(30), id(3), moment("2026-09-02"), money(500));
    let after = PurchaseRate::repriced_parts(&[mine, other.clone()], &repriced);
    assert_eq!(after[0].amount_rub_e4, money(1760));
    assert!(!after[0].rate_provisional);
    assert_eq!(after[1], other);
}
