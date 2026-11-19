//! Port of CoreSampleTests/SampleCapitalTests.swift: the capital and the safety cushion the sample
//! adds after the education loan — its own sequence of draws, pinned; every layer under it left as
//! it was, but for the cushion flag and the essential marks; and the car, the brokerage account
//! and the cushion the way the app keeps them.
#![allow(non_snake_case)]

mod common;

use std::collections::BTreeSet;

use common::{FEATURE_SEED, moscow, through_the_capital, through_the_loan_and_savings};
use core_accounting::CategoryTree;
use core_archive::sha256;
use core_kit::model::{AssetKind, CapitalSettings, Category, CategoryKind};
use core_kit::{CurrencyCode, DateOnly};
use core_sample::SampleDataGenerator;

fn digest(set: &core_sample::SampleDataSet) -> String {
    let id = common::lower;
    let mut text = String::new();
    for asset in &set.assets {
        text += &format!("asset {}|{}|{}|{}\n", id(asset.id), asset.kind.raw_value(), asset.currency.code, asset.sort);
    }
    for valuation in &set.asset_valuations {
        text += &format!("value {}|{}|{}", id(valuation.id), id(valuation.asset_id), valuation.day.iso());
        text += &format!("|{}\n", valuation.value_e4.raw);
    }
    sha256::hex_digest(text.as_bytes())
}

#[test]
fn theLayerDrawsTheSameSequence() {
    let set = through_the_capital("en");
    assert_eq!(set.assets.len(), 2);
    assert_eq!(
        digest(&set),
        "3fd86dca3fcebb83064522860da59342cbe05a6cc313069642e284c227180b6a",
        "the capital layer drew a different sequence"
    );
}

/// The layer moves no money and adds no operation: everything under it is kept, but for the
/// cushion flag of the savings account and the essential marks of the categories.
#[test]
fn theLayersUnderItAreKept() {
    let earlier = through_the_loan_and_savings("en");
    let set = through_the_capital("en");
    assert_eq!(set.entries, earlier.entries);
    assert_eq!(set.transfers, earlier.transfers);
    assert_eq!(set.reconciliations, earlier.reconciliations);
    assert_eq!(set.reconciled_balances, earlier.reconciled_balances);
    assert!(set.debts == earlier.debts && set.debt_entries == earlier.debt_entries);
    assert!(set.cards == earlier.cards && set.cashback_rules == earlier.cashback_rules);
    assert_eq!(set.planning(), earlier.planning());
    assert_eq!(set.account_expectations, earlier.account_expectations);
    assert_eq!(set.expectations, earlier.expectations);
    assert!(earlier.assets.is_empty() && earlier.asset_valuations.is_empty());
    let mut unflagged = set.payment_methods.clone();
    for account in &mut unflagged {
        account.cushion = false;
    }
    assert_eq!(unflagged, earlier.payment_methods);
    assert_eq!(
        set.categories.iter().map(|c| c.id).collect::<Vec<_>>(),
        earlier.categories.iter().map(|c| c.id).collect::<Vec<_>>()
    );
    assert!(earlier.categories.iter().all(|c| c.essential.is_none()));
    let mut unmarked = set.categories.clone();
    for category in &mut unmarked {
        category.essential = None;
    }
    assert_eq!(unmarked, earlier.categories);
}

/// The car: a vehicle in rubles, valued three times inside the history, each time for less.
#[test]
fn theCarLosesWorthAtEveryValuation() {
    let set = through_the_capital("ru");
    let car = set.assets.iter().find(|a| a.kind == AssetKind::Vehicle).expect("a car");
    assert!(car.name == "Машина" && car.currency == CurrencyCode::rub() && car.disposed_on.is_none());
    let valuations: Vec<_> = set.asset_valuations.iter().filter(|v| v.asset_id == car.id).collect();
    assert_eq!(valuations.len(), 3);
    let days: Vec<_> = valuations.iter().map(|v| v.day).collect();
    let mut sorted = days.clone();
    sorted.sort();
    assert_eq!(days, sorted);
    assert_eq!(days.iter().collect::<BTreeSet<_>>().len(), 3);
    assert!(valuations.iter().all(|v| v.day >= set.first_day && v.day <= set.last_day));
    for pair in valuations.windows(2) {
        assert!(pair[1].value_e4 < pair[0].value_e4, "{} → {}", pair[0].day.iso(), pair[1].day.iso());
    }
    assert!(valuations.iter().all(|v| v.value_e4.raw > 0));
}

/// The brokerage account: an investment valued at the end of every month of the history.
#[test]
fn theBrokerageAccountIsValuedEveryMonth() {
    let set = through_the_capital("ru");
    let brokerage = set.assets.iter().find(|a| a.kind == AssetKind::Investment).expect("brokerage");
    assert!(brokerage.name == "Брокерский счёт" && brokerage.currency == CurrencyCode::rub());
    let days: Vec<DateOnly> =
        set.asset_valuations.iter().filter(|v| v.asset_id == brokerage.id).map(|v| v.day).collect();
    let mut expected = Vec::new();
    let mut month = set.first_day.month_key();
    while month <= set.last_day.month_key() {
        let end = DateOnly::new(month.year, month.month, moscow().days_in_month(month));
        if end >= set.first_day && end <= set.last_day {
            expected.push(end);
        }
        month = month.next();
    }
    assert_eq!(days, expected);
    assert!(days.len() >= 5);
    assert!(set.asset_valuations.iter().all(|v| v.value_e4.raw > 0));
}

/// The savings account of the loan layer is the cushion, and no other account is.
#[test]
fn theSavingsAccountIsTheCushion() {
    let set = through_the_capital("ru");
    let cushion: Vec<_> = set.payment_methods.iter().filter(|m| m.cushion).collect();
    assert_eq!(cushion.len(), 1);
    let savings = cushion[0];
    assert!(savings.name == "Накопительный счёт" && savings.interest.is_some() && !savings.archived);
}

/// Groceries, utilities, the phone, the home internet, transport and health are essential; sport
/// under health is marked not, and the rest of health inherits.
#[test]
fn theEssentialSpendingIsMarked() {
    let set = through_the_capital("ru");
    let tree = CategoryTree::new(&set.categories);
    let category = |name: &str| -> &Category {
        set.categories
            .iter()
            .find(|c| c.name == name && c.kind == CategoryKind::Expense)
            .unwrap_or_else(|| panic!("{name}"))
    };
    for name in ["Продукты", "Коммунальные услуги", "Мобильная связь", "Домашний интернет", "Транспорт", "Здоровье"]
    {
        assert_eq!(category(name).essential, Some(true), "{name}");
        assert!(tree.is_essential(Some(category(name).id)), "{name}");
    }
    assert_eq!(category("Спорт").essential, Some(false));
    assert!(!tree.is_essential(Some(category("Спорт").id)));
    assert_eq!(category("Аптека").essential, None);
    assert!(tree.is_essential(Some(category("Аптека").id)));
    assert_eq!(category("Такси").essential, None);
    assert!(tree.is_essential(Some(category("Такси").id)));
    assert!(!tree.is_essential(Some(category("Рестораны").id)));
    assert!(!set.categories.iter().any(|c| c.system_role.is_some() && c.essential == Some(true)));
    assert!(!set.categories.iter().any(|c| c.kind != CategoryKind::Expense && c.essential.is_some()));
}

/// The cushion goal: six months, no month to be complete by.
#[test]
fn theCushionGoalIsSixMonths() {
    let set = through_the_capital("en");
    let settings = CapitalSettings::from_stored_values(&set.settings);
    assert_eq!(settings.target_months, Some(6));
    assert!(settings.target_month.is_none() && settings.out_of_free_money);
}

/// The same seed gives the same assets; the layer is applied once.
#[test]
fn theLayerIsAppliedOnce() {
    let first = through_the_capital("en");
    assert_eq!(through_the_capital("en").asset_valuations, first.asset_valuations);
    let again = first.with_every_feature(FEATURE_SEED, &moscow(), "en", None, false);
    assert!(again.assets == first.assets && again.asset_valuations == first.asset_valuations);
}

/// A history of a month gets the cushion and the marks, but no car and no brokerage account.
#[test]
fn aShortHistoryGetsNoAssets() {
    let day = DateOnly::new(2026, 9, 1);
    let history = SampleDataGenerator::new(3).generate(1, day, None, &moscow(), "en", 1);
    let set = history.with_every_feature(3, &moscow(), "en", None, false);
    assert!(set.assets.is_empty() && set.asset_valuations.is_empty());
    assert_eq!(CapitalSettings::from_stored_values(&set.settings).target_months, Some(6));
}
