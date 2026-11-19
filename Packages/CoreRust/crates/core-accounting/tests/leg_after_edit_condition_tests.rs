//! Port of CoreAccountingTests/LegAfterEditConditionTests.swift: «Списано со счёта» follows a new
//! rate only when the rate is really new, of the same currency, and the operation's own.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::accounts::account_rules::{AccountRules, LegEdit, LegOutcome};
use core_kit::kit::day_rates::{DayRate, DayRates};
use core_kit::model::{
    PaymentMethod, RateSource, Transaction, TransactionDraft, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Decimal};

fn rates() -> DayRates {
    DayRates::new(HashMap::from([
        (CurrencyCode::usd(), vec![DayRate::new(day("2026-03-01"), Decimal::from(90))]),
        (CurrencyCode::eur(), vec![DayRate::new(day("2026-03-01"), Decimal::from(100))]),
    ]))
}

fn card() -> PaymentMethod {
    PaymentMethod {
        id: id(1),
        name: "Card".into(),
        currency: Some(CurrencyCode::rub()),
        is_default: true,
        ..Default::default()
    }
}

/// 50 dollars (or `amount`) at `rate` on the ruble card, charged `leg` rubles; a refund taken
/// back from purchase part 700 when `refund` is set.
fn dollars(rate: Decimal, source: RateSource, leg: AmountE4, refund: bool, amount: AmountE4) -> TransactionEntry {
    let rub = AmountE4::from_decimal(amount.decimal() * rate).unwrap_or_default();
    let kind = if refund { TransactionKind::Refund } else { TransactionKind::Expense };
    TransactionEntry {
        transaction: Transaction {
            id: id(9),
            rate: Some(rate),
            rate_source: Some(source),
            amount_rub_e4: rub,
            payment_method_id: Some(id(1)),
            account_currency: Some(CurrencyCode::rub()),
            account_amount_e4: Some(leg),
            ..Transaction::new(kind, moment("2026-03-02"), CurrencyCode::usd(), amount)
        },
        parts: vec![TransactionPart {
            amount_rub_e4: rub,
            refund_of_part_id: refund.then(|| id(700)),
            ..TransactionPart::new(id(9), amount)
        }],
    }
}

fn plain(leg: i64) -> TransactionEntry {
    dollars(Decimal::from(90), RateSource::Cbr, money(leg), false, money(50))
}

fn edit(before: &TransactionEntry, change: impl FnOnce(&mut TransactionDraft)) -> LegEdit {
    let mut after = TransactionDraft::from_entry(before);
    change(&mut after);
    AccountRules::leg_after_edit(before, &after, &card(), &rates(), &CalendarContext::utc())
}

fn rub_edit(outcome: LegOutcome, amount: i64) -> LegEdit {
    LegEdit::new(outcome, Some(CurrencyCode::rub()), Some(money(amount)))
}

/// A refund of 50 dollars taken back from a purchase at 90, which the bank credited as 4 700 ₽
/// on the day it came. A draft with another rate — 92 — does not move that figure: the refund's
/// rate is the purchase's, and what its account received never follows it.
#[test]
fn aLinkedRefundsChargeIgnoresARateOnTheDraft() {
    let before = dollars(Decimal::from(90), RateSource::Cbr, money(4700), true, money(50));
    let result = edit(&before, |d| {
        d.rate = Some(Decimal::from(92));
        d.rate_source = Some(RateSource::Manual);
    });
    assert_eq!(result, rub_edit(LegOutcome::Kept, 4700));
}

/// 50 dollars at 90, 4 500 ₽ charged. The owner types the same rate, 90, by hand: nothing moved,
/// the charge stays as it was and nothing asks to check it.
#[test]
fn theSameRateTypedByHandChangesNothing() {
    let before = plain(4500);
    let result = edit(&before, |d| {
        d.rate = Some(Decimal::from(90));
        d.rate_source = Some(RateSource::Manual);
        d.rate_provisional = false;
    });
    assert_eq!(result, rub_edit(LegOutcome::Kept, 4500));
}

/// 4 620 ₽ typed from the statement for 50 dollars (a rate of 92.4 by hand). The rate field is
/// cleared and the bank has no dollar rate at all: no rate is no new rate, and the figure from the
/// statement stays as it was.
#[test]
fn aRateClearedWithNoBankRateKeepsTheTypedRubles() {
    let before = dollars(Decimal::from(924) / Decimal::from(10), RateSource::Manual, money(4620), false, money(50));
    let mut draft = TransactionDraft::from_entry(&before);
    draft.rate = None;
    draft.rate_source = None;
    let result = AccountRules::leg_after_edit(&before, &draft, &card(), &DayRates::empty(), &CalendarContext::utc());
    assert_eq!(result, rub_edit(LegOutcome::Kept, 4620));
}

/// The currency is corrected from dollars to euros together with a rate of 100. A figure typed
/// from the statement, 4 620 ₽, stays and the editor asks to check it; the prefill of an
/// untouched one, 4 500 ₽, follows: 50 euros at 100 — 5 000 ₽.
#[test]
fn aNewCurrencyWithItsRateRefillsOnlyAnUntouchedCharge() {
    let typed = dollars(Decimal::from(924) / Decimal::from(10), RateSource::Manual, money(4620), false, money(50));
    let euros = |d: &mut TransactionDraft| {
        d.currency = CurrencyCode::eur();
        d.rate = Some(Decimal::from(100));
        d.rate_source = Some(RateSource::Manual);
    };
    assert_eq!(edit(&typed, euros), rub_edit(LegOutcome::KeptTyped, 4620));
    let untouched = plain(4500);
    assert_eq!(edit(&untouched, euros), rub_edit(LegOutcome::Prefilled, 5000));
}

/// The euros without a rate typed take the bank's rate of the day for an untouched charge.
#[test]
fn aNewCurrencyWithoutARateTakesTheBanksRate() {
    let untouched = plain(4500);
    let result = edit(&untouched, |d| {
        d.currency = CurrencyCode::eur();
        d.rate = None;
        d.rate_source = None;
    });
    assert_eq!(result, rub_edit(LegOutcome::Prefilled, 5000));
}

/// A linked refund whose amount is cut to 20 dollars: its charge was untouched — the prefill of
/// its own day, 50 × 90 = 4 500 ₽ — and is worked out again at the rates of that day, 1 800 ₽,
/// never at the purchase's rate the refund carries (here 80).
#[test]
fn aLinkedRefundCutToLessIsRefilledAtItsOwnDaysRate() {
    let before = dollars(Decimal::from(80), RateSource::Cbr, money(4500), true, money(50));
    let result = edit(&before, |d| {
        d.amount = money(20);
        d.parts[0].amount = money(20);
    });
    assert_eq!(result, rub_edit(LegOutcome::Prefilled, 1800));
}
