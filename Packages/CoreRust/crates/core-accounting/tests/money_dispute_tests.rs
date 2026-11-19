//! Port of CoreAccountingTests/MoneyDisputeTests.swift: the cases put to the owner, with their
//! numbers.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::dice::MoneyDice;
use common::*;
use core_accounting::accounts::account_rules::{AccountRules, LegEdit, LegOutcome};
use core_accounting::money_back::{MoneyBack, MoneyBackPlan, OwedRemainder};
use core_accounting::my_expenses_rule::OwedPart;
use core_accounting::reimbursement_resolver::ReimbursementAllocation;
use core_kit::kit::day_rates::DayRates;
use core_kit::model::{
    PaymentMethod, RateSource, Transaction, TransactionDraft, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{CalendarContext, CurrencyCode, Decimal, Uuid, Zone};

fn anya() -> OwedPart {
    OwedPart {
        debtor_person_id: Some(id(40)),
        amount_rub_e4: money(5000),
        currency: CurrencyCode::usd(),
        ..OwedPart::new(id(1), id(11), moment("2026-03-01"), m("55.56"))
    }
}

fn dollars_back(amount: &str) -> MoneyBackPlan {
    let received = m(amount);
    MoneyBack::plan(
        received,
        CurrencyCode::usd(),
        MoneyDice::rounded(received.decimal() * Decimal::from(90)),
        false,
        id(40),
        &[anya()],
        &[],
        &HashMap::new(),
    )
}

#[test]
fn fiftySixDollarsCloseThePartAndTheRestIsIncome() {
    let plan = dollars_back("56");
    assert_eq!(plan.closes, vec![id(1)]);
    assert_eq!(plan.allocations, vec![ReimbursementAllocation { part_id: id(1), amount_e4: money(5000) }]);
    assert_eq!(plan.surplus, m("0.44"));
    assert_eq!(plan.surplus_rub, m("39.6"));
}

#[test]
fn fiftyFiveTwentyCloseThePartWithNoShortfall() {
    let plan = dollars_back("55.20");
    assert_eq!(plan.closes, vec![id(1)]);
    assert_eq!(plan.allocations, vec![ReimbursementAllocation { part_id: id(1), amount_e4: m("4967.6026") }]);
    assert!(plan.still_owed.is_empty());
    assert!(MoneyBack::outcome(&plan, id(9), Some(id(7)), &mut Uuid::new_v4).shortfalls.is_empty());
}

#[test]
fn fiftyFiveDollarsLeaveThePartWaiting() {
    let plan = dollars_back("55");
    assert!(plan.closes.is_empty());
    assert_eq!(plan.allocations, vec![ReimbursementAllocation { part_id: id(1), amount_e4: m("4949.604") }]);
    assert_eq!(plan.still_owed, vec![OwedRemainder { part_id: id(1), remaining_rub_e4: m("50.396") }]);
}

#[test]
fn aTypedRateLooksLikeATypedChargeOnceSaved() {
    let before = TransactionEntry {
        transaction: Transaction {
            id: id(9),
            rate: Some(Decimal::from(92)),
            rate_source: Some(RateSource::Manual),
            amount_rub_e4: money(4600),
            payment_method_id: Some(id(1)),
            account_currency: Some(CurrencyCode::rub()),
            account_amount_e4: Some(money(4600)),
            ..Transaction::new(TransactionKind::Expense, moment("2026-03-02"), CurrencyCode::usd(), money(50))
        },
        parts: vec![TransactionPart { amount_rub_e4: money(4600), ..TransactionPart::new(id(9), money(50)) }],
    };
    let mut after = TransactionDraft::from_entry(&before);
    after.amount = money(60);
    after.parts[0].amount = money(60);
    let card = PaymentMethod {
        id: id(1),
        name: "Card".into(),
        currency: Some(CurrencyCode::rub()),
        is_default: true,
        ..Default::default()
    };
    let edit = AccountRules::leg_after_edit(&before, &after, &card, &DayRates::default(), &CalendarContext::utc());
    assert_eq!(edit, LegEdit::new(LegOutcome::KeptTyped, Some(CurrencyCode::rub()), Some(money(4600))));
    after.account_currency = edit.currency.clone();
    after.account_amount = edit.amount;
    let saved = after.materialize(id(9), moment("2026-03-03"), &Zone::utc(), &|a| Ok(a)).unwrap();
    assert_eq!(saved.transaction.amount_rub_e4, money(4600));
    assert_eq!(saved.transaction.rate.map(MoneyDice::rounded), Some(m("76.6667")));
}
