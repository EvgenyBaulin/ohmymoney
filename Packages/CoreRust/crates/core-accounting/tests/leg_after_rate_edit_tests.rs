//! Port of CoreAccountingTests/LegAfterRateEditTests.swift: «Списано со счёта» of a saved
//! operation when only its rate is edited.
//!
//! A figure in rubles is the operation's rubles: the save works the rate out of it
//! (`TransactionDraft::materialize`). So a figure kept over a new rate throws the rate away, and
//! the edit has no effect at all. A rate typed after the figure is the owner's later word: the
//! figure follows it.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::accounts::account_rules::{AccountRules, LegEdit, LegOutcome};
use core_kit::kit::day_rates::{DayRate, DayRates};
use core_kit::kit::zone::Zone;
use core_kit::model::{
    PaymentMethod, RateSource, Transaction, TransactionDraft, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Decimal};

fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}

fn rates() -> DayRates {
    DayRates::new(HashMap::from([
        (CurrencyCode::usd(), vec![DayRate::new(day("2026-03-01"), Decimal::from(90))]),
        (kzt(), vec![DayRate::new(day("2026-03-01"), Decimal::from(18) / Decimal::from(100))]),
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
fn tenge() -> PaymentMethod {
    PaymentMethod { id: id(1), name: "Tenge".into(), currency: Some(kzt()), ..Default::default() }
}

/// 50 dollars at `rate` on account 1, charged `leg`.
fn dinner(rate: Decimal, source: RateSource, leg: Option<(CurrencyCode, AmountE4)>) -> TransactionEntry {
    let rub = AmountE4::from_decimal(money(50).decimal() * rate).unwrap_or_default();
    TransactionEntry {
        transaction: Transaction {
            id: id(9),
            rate: Some(rate),
            rate_source: Some(source),
            amount_rub_e4: rub,
            payment_method_id: Some(id(1)),
            account_currency: leg.as_ref().map(|l| l.0.clone()),
            account_amount_e4: leg.as_ref().map(|l| l.1),
            ..Transaction::new(TransactionKind::Expense, moment("2026-03-02"), CurrencyCode::usd(), money(50))
        },
        parts: vec![TransactionPart { amount_rub_e4: rub, ..TransactionPart::new(id(9), money(50)) }],
    }
}

fn standard(leg: Option<(CurrencyCode, AmountE4)>) -> TransactionEntry {
    dinner(Decimal::from(90), RateSource::Cbr, leg)
}

fn with_rate(entry: &TransactionEntry, rate: i64) -> TransactionDraft {
    let mut draft = TransactionDraft::from_entry(entry);
    draft.rate = Some(Decimal::from(rate));
    draft.rate_source = Some(RateSource::Manual);
    draft.rate_provisional = false;
    draft
}

fn edit(before: &TransactionEntry, after: &TransactionDraft, account: &PaymentMethod) -> LegEdit {
    AccountRules::leg_after_edit(before, after, account, &rates(), &CalendarContext::utc())
}

/// 50 dollars at 90 charged 4 500 ₽ from the card — the prefill. The owner types the rate from
/// the statement, 92: the charge becomes 4 600, and the save keeps 92.
#[test]
fn anUntouchedRubleChargeFollowsANewRate() {
    let before = standard(Some((CurrencyCode::rub(), money(4500))));
    let after = with_rate(&before, 92);
    let result = edit(&before, &after, &card());
    assert_eq!(result, LegEdit::new(LegOutcome::Prefilled, Some(CurrencyCode::rub()), Some(money(4600))));

    let mut saved = after;
    saved.account_currency = result.currency.clone();
    saved.account_amount = result.amount;
    let entry = saved.materialize(id(9), moment("2026-03-02"), &Zone::utc(), &|a| Ok(a)).unwrap();
    assert_eq!(entry.transaction.rate, Some(Decimal::from(92)));
    assert_eq!(entry.transaction.amount_rub_e4, money(4600));
}

/// A figure in rubles typed from the statement, 4 620 — a rate of 92.4 by hand. A rate typed
/// after it, 93, is the owner's later word: the figure is worked out from it, 4 650.
#[test]
fn aRateTypedAfterATypedRubleChargeIsTheLaterWord() {
    let before =
        dinner(Decimal::from(924) / Decimal::from(10), RateSource::Manual, Some((CurrencyCode::rub(), money(4620))));
    let result = edit(&before, &with_rate(&before, 93), &card());
    assert_eq!(result, LegEdit::new(LegOutcome::Prefilled, Some(CurrencyCode::rub()), Some(money(4650))));
}

/// On a tenge account the untouched charge — 50 dollars at 90 through 0.18 ₽ a tenge: 25 000 —
/// follows a new dollar rate, 92: 25 555.5556. One typed from the statement stays, and the
/// editor asks to check it.
#[test]
fn anotherChargeFollowsWhenUntouchedAndStaysWhenTyped() {
    let prefilled = standard(Some((kzt(), money(25_000))));
    assert_eq!(
        edit(&prefilled, &with_rate(&prefilled, 92), &tenge()),
        LegEdit::new(LegOutcome::Prefilled, Some(kzt()), Some(m("25555.5556")))
    );
    let typed = standard(Some((kzt(), money(24_870))));
    assert_eq!(
        edit(&typed, &with_rate(&typed, 92), &tenge()),
        LegEdit::new(LegOutcome::KeptTyped, Some(kzt()), Some(money(24_870)))
    );
}

/// An edit that leaves the rate as it was — only the note changes here — keeps the charge as it
/// was. The same rate typed again by hand is `LegAfterEditConditionTests`.
#[test]
fn theSameRateChangesNothing() {
    let before = standard(Some((CurrencyCode::rub(), money(4500))));
    let mut after = TransactionDraft::from_entry(&before);
    after.note = Some("dinner".into());
    assert_eq!(
        edit(&before, &after, &card()),
        LegEdit::new(LegOutcome::Kept, Some(CurrencyCode::rub()), Some(money(4500)))
    );
}
