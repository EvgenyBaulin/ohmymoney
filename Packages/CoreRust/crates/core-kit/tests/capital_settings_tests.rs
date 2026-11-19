//! Port of CapitalSettingsTests.swift.
#![allow(non_snake_case)]

mod common;

use std::collections::BTreeMap;

use common::{day, whole};
use core_kit::MonthKey;
use core_kit::model::{Asset, AssetKind, CapitalSettings, PastCash};

fn stored(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn rows(settings: &CapitalSettings) -> BTreeMap<String, String> {
    settings.stored_values().into_iter().filter_map(|(k, v)| v.map(|v| (k, v))).collect()
}

#[test]
fn theKeys() {
    assert_eq!(
        CapitalSettings::STORAGE_KEYS,
        [
            "cushion.targetMonths",
            "cushion.targetMonth",
            "cushion.outOfFreeMoney",
            "cushion.historyMonths",
            "capital.pastCash",
            "capital.pastCash.on",
        ]
    );
}

#[test]
fn nothingStoredIsTheDefaults() {
    let settings = CapitalSettings::from_stored_values(&BTreeMap::new());
    assert_eq!(settings, CapitalSettings::standard());
    assert_eq!(settings.target_months, None);
    assert_eq!(settings.target_month, None);
    assert!(settings.out_of_free_money);
    assert_eq!(settings.history_months, 6);
}

#[test]
fn writtenValuesReadBack() {
    let settings = CapitalSettings {
        target_months: Some(6),
        target_month: Some(MonthKey { year: 2027, month: 3 }),
        out_of_free_money: true,
        history_months: 12,
        ..CapitalSettings::standard()
    };
    let rows = rows(&settings);
    assert_eq!(rows.get(CapitalSettings::TARGET_MONTH_KEY).map(String::as_str), Some("2027-03"));
    assert_eq!(rows.get(CapitalSettings::OUT_OF_FREE_MONEY_KEY).map(String::as_str), Some("1"));
    assert_eq!(CapitalSettings::from_stored_values(&rows), settings);
}

#[test]
fn theRoughCashBeforeTheBooksReadsBackAndADamagedOneIsNotSaid() {
    let said = PastCash { day: day(2024, 5, 1), amount_e4: whole(150_000) };
    let settings = CapitalSettings { past_cash: Some(said.clone()), ..CapitalSettings::standard() };
    let rows = rows(&settings);
    assert_eq!(rows.get(CapitalSettings::PAST_CASH_DAY_KEY).map(String::as_str), Some("2024-05-01"));
    assert_eq!(CapitalSettings::from_stored_values(&rows).past_cash, Some(said));
    assert_eq!(CapitalSettings::from_stored_values(&BTreeMap::new()).past_cash, None);
    // Half an answer, a sum below zero and a day that is not one are «not said».
    assert_eq!(
        CapitalSettings::from_stored_values(&stored(&[(CapitalSettings::PAST_CASH_KEY, "1000")])).past_cash,
        None
    );
    assert_eq!(
        CapitalSettings::from_stored_values(&stored(&[
            (CapitalSettings::PAST_CASH_KEY, "-5"),
            (CapitalSettings::PAST_CASH_DAY_KEY, "2024-05-01"),
        ]))
        .past_cash,
        None
    );
    assert_eq!(
        CapitalSettings::from_stored_values(&stored(&[
            (CapitalSettings::PAST_CASH_KEY, "5"),
            (CapitalSettings::PAST_CASH_DAY_KEY, "later"),
        ]))
        .past_cash,
        None
    );
    // No answer writes no keys at all.
    assert_eq!(CapitalSettings::standard().stored_values().get(CapitalSettings::PAST_CASH_KEY), Some(&None));
}

#[test]
fn anExplicitCushionChoiceIsPreserved() {
    for excluded in [true, false] {
        let settings = CapitalSettings { out_of_free_money: excluded, ..CapitalSettings::standard() };
        assert_eq!(CapitalSettings::from_stored_values(&rows(&settings)), settings);
    }
}

#[test]
fn noGoalDeletesItsKeys() {
    let stored = CapitalSettings::standard().stored_values();
    assert_eq!(stored.get(CapitalSettings::TARGET_MONTHS_KEY), Some(&None));
    assert_eq!(stored.get(CapitalSettings::TARGET_MONTH_KEY), Some(&None));
    assert_eq!(stored.get(CapitalSettings::HISTORY_MONTHS_KEY), Some(&Some("6".to_string())));
}

#[test]
fn damagedValuesKeepTheirDefaults() {
    let settings = CapitalSettings::from_stored_values(&stored(&[
        (CapitalSettings::TARGET_MONTHS_KEY, "25"),
        (CapitalSettings::TARGET_MONTH_KEY, "2027-03-01"),
        (CapitalSettings::OUT_OF_FREE_MONEY_KEY, "maybe"),
        (CapitalSettings::HISTORY_MONTHS_KEY, "2"),
    ]));
    assert_eq!(settings, CapitalSettings::standard());
    let zero = CapitalSettings::from_stored_values(&stored(&[
        (CapitalSettings::TARGET_MONTHS_KEY, "0"),
        (CapitalSettings::TARGET_MONTH_KEY, "2027-13"),
        (CapitalSettings::HISTORY_MONTHS_KEY, "thirteen"),
    ]));
    assert_eq!(zero, CapitalSettings::standard());
}

#[test]
fn theEdgesOfTheRangesRead() {
    let low = CapitalSettings::from_stored_values(&stored(&[
        (CapitalSettings::TARGET_MONTHS_KEY, " 1 "),
        (CapitalSettings::HISTORY_MONTHS_KEY, "3"),
        (CapitalSettings::OUT_OF_FREE_MONEY_KEY, "true"),
    ]));
    assert_eq!(low.target_months, Some(1));
    assert_eq!(low.history_months, 3);
    assert!(low.out_of_free_money);
    let high = CapitalSettings::from_stored_values(&stored(&[
        (CapitalSettings::TARGET_MONTHS_KEY, "24"),
        (CapitalSettings::HISTORY_MONTHS_KEY, "12"),
        (CapitalSettings::OUT_OF_FREE_MONEY_KEY, "0"),
    ]));
    assert_eq!(high.target_months, Some(24));
    assert_eq!(high.history_months, 12);
    assert!(!high.out_of_free_money);
}

#[test]
fn anAssetIsGoneFromTheDayItWasDisposedOf() {
    let sold = Asset {
        name: "Машина".into(),
        kind: AssetKind::Vehicle,
        disposed_on: Some(day(2026, 5, 10)),
        ..Default::default()
    };
    assert!(!sold.is_disposed(day(2026, 5, 9)));
    assert!(sold.is_disposed(day(2026, 5, 10)));
    let flat = Asset { name: "Квартира".into(), kind: AssetKind::Realty, ..Default::default() };
    assert!(!flat.is_disposed(day(2099, 1, 1)));
    assert_eq!(
        AssetKind::ALL.iter().map(|k| k.raw_value()).collect::<Vec<_>>(),
        ["vehicle", "realty", "equipment", "investment", "other"]
    );
}
