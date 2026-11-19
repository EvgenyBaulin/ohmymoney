//! Port of CoreAccountingTests/CashbackAccountModeTests.swift: none, constant rules, a choice
//! every month.
#![allow(non_snake_case)]

use core_accounting::cards::cashback_account::CashbackAccountMode;
use core_kit::Uuid;
use core_kit::model::{CashbackPercent, CashbackRule, PaymentCard, PaymentMethod, PaymentMethodKind};

fn percent() -> CashbackPercent {
    CashbackPercent::from_e4(10_000).unwrap()
}

fn account(name: &str) -> PaymentMethod {
    PaymentMethod::new(name, PaymentMethodKind::Account)
}

#[test]
fn withoutRulesOrChoiceTheAccountEarnsNoneAndShowsNoBlock() {
    let mode = CashbackAccountMode::of(&account("Cash"), &[], &[]);
    assert_eq!(mode, CashbackAccountMode::None);
    assert!(!mode.shows_block() && !mode.reminds_monthly_choice());
}

#[test]
fn rulesOfTheAccountOrOfItsCardsMakeItConstantWithoutReminders() {
    let black = account("Black");
    let card = PaymentCard { account_id: black.id, name: "Black".into(), ..Default::default() };
    let own = CashbackRule { account_id: black.id, percent: percent(), ..Default::default() };
    let via_card =
        CashbackRule { account_id: black.id, card_id: Some(card.id), percent: percent(), ..Default::default() };
    for rules in [vec![own], vec![via_card]] {
        let mode = CashbackAccountMode::of(&black, std::slice::from_ref(&card), &rules);
        assert_eq!(mode, CashbackAccountMode::Constant);
        assert!(mode.shows_block() && !mode.reminds_monthly_choice());
    }
}

#[test]
fn aRuleOfAnotherAccountChangesNothing() {
    let other = CashbackRule { account_id: Uuid::new_v4(), percent: percent(), ..Default::default() };
    assert_eq!(CashbackAccountMode::of(&account("Black"), &[], &[other]), CashbackAccountMode::None);
}

#[test]
fn aChoiceDayMakesItMonthlyWithTheBlockAndTheReminder() {
    let gold = PaymentMethod { cashback_choice_day: Some(25), ..account("Gold") };
    let mode = CashbackAccountMode::of(&gold, &[], &[]);
    assert_eq!(mode, CashbackAccountMode::Monthly);
    assert!(mode.shows_block() && mode.reminds_monthly_choice());
}
