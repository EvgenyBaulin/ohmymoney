//! Port of CoreAccountingTests/CashbackInputTests.swift: the cashback field's text.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::cards::cashback::{CashbackInput, CashbackInputProblem as Problem};
use core_kit::AmountE4;
use core_kit::model::CashbackPercent;

fn percent(e4: i64) -> Option<CashbackInput> {
    Some(CashbackInput::Percent(CashbackPercent::from_e4(e4).unwrap()))
}

fn unreadable(problem: Problem) -> Option<CashbackInput> {
    Some(CashbackInput::Unreadable(problem))
}

#[test]
fn anAmount() {
    assert_eq!(CashbackInput::read("45"), Some(CashbackInput::Amount(money(45))));
    assert_eq!(CashbackInput::read(" 12,50 "), Some(CashbackInput::Amount(m("12.5"))));
    assert_eq!(CashbackInput::read("1,500"), Some(CashbackInput::Amount(money(1500))));
    assert_eq!(CashbackInput::read("0"), Some(CashbackInput::Amount(AmountE4::ZERO)));
}

#[test]
fn aPercent() {
    assert_eq!(CashbackInput::read("5%"), percent(50_000));
    assert_eq!(CashbackInput::read("5 %"), percent(50_000));
    assert_eq!(CashbackInput::read("1,5%"), percent(15_000));
    assert_eq!(CashbackInput::read("0.75%"), percent(7_500));
    assert_eq!(CashbackInput::read("100%"), percent(1_000_000));
}

#[test]
fn whatDoesNotRead() {
    assert_eq!(CashbackInput::read("150%"), unreadable(Problem::PercentAboveHundred));
    assert_eq!(CashbackInput::read("1.23456%"), unreadable(Problem::PercentTooPrecise));
    assert_eq!(CashbackInput::read("-3"), unreadable(Problem::Negative));
    assert_eq!(CashbackInput::read("-3%"), unreadable(Problem::Negative));
    assert_eq!(CashbackInput::read("abc"), unreadable(Problem::Malformed));
    assert_eq!(CashbackInput::read("%"), unreadable(Problem::Malformed));
    assert_eq!(CashbackInput::read(&format!("9{}", "9".repeat(400))), unreadable(Problem::TooLarge));
    assert_eq!(CashbackInput::read("2000000000000"), unreadable(Problem::TooLarge));
}

#[test]
fn anEmptyFieldIsNothing() {
    assert_eq!(CashbackInput::read(""), None);
    assert_eq!(CashbackInput::read("   "), None);
}
