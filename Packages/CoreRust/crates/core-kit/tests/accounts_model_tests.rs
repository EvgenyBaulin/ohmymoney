//! Port of AccountsModelTests.swift.
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeMap, HashMap};

use common::{day, dec, whole};
use core_kit::kit::day_rates::{DayRate, DayRates};
use core_kit::model::{
    AccountSettings, BalanceKey, PaymentMethod, PaymentMethodKind, ReconciledBalance, Setup, Transaction,
    TransactionKind, Transfer,
};
use core_kit::{AmountE4, CurrencyCode, Decimal, Instant, Money, Uuid};

fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}

fn stored(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

// An account holds an ordered set of currencies

#[test]
fn theMainCurrencyComesFirstAndEachCurrencyOnce() {
    let freedom = PaymentMethod {
        currency: Some(CurrencyCode::eur()),
        other_currencies: vec![
            CurrencyCode::usd(),
            CurrencyCode::rub(),
            CurrencyCode::eur(),
            CurrencyCode::new("kzt"),
            CurrencyCode::usd(),
        ],
        ..PaymentMethod::new("Freedom", PaymentMethodKind::Account)
    };
    assert_eq!(freedom.main_currency(), CurrencyCode::eur());
    assert_eq!(freedom.currencies(), vec![CurrencyCode::eur(), CurrencyCode::usd(), CurrencyCode::rub(), kzt()]);
    assert!(freedom.holds(&kzt()));
    assert!(freedom.holds(&CurrencyCode::eur()));
    assert!(!freedom.holds(&CurrencyCode::new("GEL")));
}

#[test]
fn anAccountWithoutACurrencyHoldsRubles() {
    let card = PaymentMethod::new("Card", PaymentMethodKind::Card);
    assert_eq!(card.currency, None);
    assert_eq!(card.main_currency(), CurrencyCode::rub());
    assert_eq!(card.currencies(), vec![CurrencyCode::rub()]);
    assert!(card.holds(&CurrencyCode::rub()));
    assert!(!card.holds(&CurrencyCode::usd()));
}

#[test]
fn theMainAccountIsTheDefaultOne() {
    assert!(PaymentMethod { is_default: true, ..PaymentMethod::new("Card", PaymentMethodKind::Card) }.is_main());
    assert!(!PaymentMethod::new("Cash", PaymentMethodKind::Cash).is_main());
}

// Balances, transfers and legs

#[test]
fn balanceKeysAreOrderedByAccountThenCurrency() {
    let first = Uuid::parse("00000000-0000-0000-0000-000000000001").unwrap();
    let second = Uuid::parse("00000000-0000-0000-0000-000000000002").unwrap();
    let mut keys = vec![
        BalanceKey::new(second, CurrencyCode::rub()),
        BalanceKey::new(first, CurrencyCode::usd()),
        BalanceKey::new(first, CurrencyCode::eur()),
    ];
    keys.sort();
    assert_eq!(
        keys,
        vec![
            BalanceKey::new(first, CurrencyCode::eur()),
            BalanceKey::new(first, CurrencyCode::usd()),
            BalanceKey::new(second, CurrencyCode::rub()),
        ]
    );
}

fn transfer(
    from: Uuid,
    from_currency: CurrencyCode,
    from_e4: AmountE4,
    to: Uuid,
    to_currency: CurrencyCode,
    to_e4: AmountE4,
) -> Transfer {
    Transfer {
        occurred_at: Instant::from_seconds(0),
        from_account_id: from,
        from_currency,
        from_amount_e4: from_e4,
        to_account_id: to,
        to_currency,
        to_amount_e4: to_e4,
        ..Default::default()
    }
}

#[test]
fn anExchangeImpliesItsRate() {
    let account = Uuid::new_v4();
    let exchange = transfer(account, CurrencyCode::rub(), whole(10_000), account, kzt(), whole(56_000));
    assert!(exchange.is_exchange());
    assert_eq!(exchange.implied_rate(), Some(dec("5.6")));
    assert_eq!(exchange.from(), BalanceKey::new(account, CurrencyCode::rub()));
    assert_eq!(exchange.to(), BalanceKey::new(account, kzt()));

    let plain = transfer(
        Uuid::new_v4(),
        CurrencyCode::rub(),
        AmountE4::ZERO,
        Uuid::new_v4(),
        CurrencyCode::rub(),
        AmountE4::ZERO,
    );
    assert!(!plain.is_exchange());
    assert_eq!(plain.implied_rate(), None);
}

#[test]
fn theMoneyMovedIsTheLegWhenThereIsOne() {
    let mut purchase =
        Transaction::new(TransactionKind::Expense, Instant::from_seconds(0), CurrencyCode::usd(), whole(10));
    assert_eq!(purchase.moved_money(), Money::new(whole(10), CurrencyCode::usd()));
    purchase.account_currency = Some(CurrencyCode::rub());
    purchase.account_amount_e4 = Some(whole(950));
    assert_eq!(purchase.moved_money(), Money::new(whole(950), CurrencyCode::rub()));
}

#[test]
fn aCountWithoutAnExpectedBalanceIsTheStartingPoint() {
    let start = ReconciledBalance {
        reconciliation_id: Uuid::new_v4(),
        account_id: Uuid::new_v4(),
        currency: CurrencyCode::rub(),
        actual_e4: whole(1),
        ..Default::default()
    };
    assert!(start.is_starting_point());
    assert_eq!(start.key(), BalanceKey::new(start.account_id, CurrencyCode::rub()));
    let later = ReconciledBalance {
        reconciliation_id: Uuid::new_v4(),
        account_id: Uuid::new_v4(),
        currency: CurrencyCode::rub(),
        actual_e4: whole(1),
        expected_e4: Some(whole(2)),
        difference_e4: Some(whole(-1)),
        ..Default::default()
    };
    assert!(!later.is_starting_point());
}

// The settings of the accounts read from their rows

#[test]
fn nothingStoredMeansTheDefaults() {
    let settings = AccountSettings::from_stored_values(&BTreeMap::new());
    assert_eq!(settings.default_currency, CurrencyCode::rub());
    assert_eq!(settings.setup, None);
    assert_eq!(settings.transfer_fee_category_id, None);
    assert_eq!(settings, AccountSettings::default());
}

#[test]
fn storedValuesAreRead() {
    let category = Uuid::new_v4();
    let interest = Uuid::new_v4();
    let settings = AccountSettings::from_stored_values(&stored(&[
        (AccountSettings::DEFAULT_CURRENCY_KEY, "kzt"),
        (AccountSettings::SETUP_KEY, "done"),
        (AccountSettings::TRANSFER_FEE_CATEGORY_KEY, &category.uuid_string()),
        (AccountSettings::INTEREST_CATEGORY_KEY, &format!(" {} ", interest.uuid_string())),
    ]));
    assert_eq!(settings.default_currency, kzt());
    assert_eq!(settings.setup, Some(Setup::Done));
    assert_eq!(settings.transfer_fee_category_id, Some(category));
    assert_eq!(settings.interest_category_id, Some(interest));
    assert_eq!(
        AccountSettings::from_stored_values(&stored(&[(AccountSettings::SETUP_KEY, "later")])).setup,
        Some(Setup::Later)
    );
}

#[test]
fn anUnreadableValueKeepsItsDefault() {
    let settings = AccountSettings::from_stored_values(&stored(&[
        (AccountSettings::DEFAULT_CURRENCY_KEY, "rubles"),
        (AccountSettings::SETUP_KEY, "maybe"),
        (AccountSettings::TRANSFER_FEE_CATEGORY_KEY, "fees"),
        (AccountSettings::INTEREST_CATEGORY_KEY, "interest"),
    ]));
    assert_eq!(settings, AccountSettings::default());
    assert_eq!(
        AccountSettings::from_stored_values(&stored(&[(AccountSettings::DEFAULT_CURRENCY_KEY, "U$D")]))
            .default_currency,
        CurrencyCode::rub()
    );
}

#[test]
fn theKeysAreTheOnesOfTheSettingsTable() {
    assert_eq!(
        AccountSettings::STORAGE_KEYS,
        ["currencies.default", "accounts.setup", "transfers.feeCategory", "accounts.interestCategory"]
    );
}

// Rates of a day, for one unit

fn rates() -> DayRates {
    let mut series = HashMap::new();
    series.insert(
        CurrencyCode::usd(),
        vec![
            DayRate::new(day(2026, 9, 16), dec("81.2")),
            DayRate::new(day(2026, 9, 10), dec("80.1")),
            DayRate::new(day(2026, 9, 12), dec("80.5")),
        ],
    );
    // A rate quoted for 100 tenge is kept for one.
    series.insert(kzt(), vec![DayRate::new(day(2026, 9, 12), dec("0.1563"))]);
    DayRates::new(series)
}

fn september(d: i64) -> core_kit::DateOnly {
    day(2026, 9, d)
}

#[test]
fn theRubleIsOne() {
    assert_eq!(rates().per_unit(&CurrencyCode::rub(), day(2000, 1, 1)), Some(Decimal::ONE));
    assert_eq!(DayRates::empty().per_unit(&CurrencyCode::rub(), day(2026, 1, 1)), Some(Decimal::ONE));
}

#[test]
fn theNearestDayOnOrBeforeIsTaken() {
    let rates = rates();
    assert_eq!(rates.per_unit(&CurrencyCode::usd(), september(12)), Some(dec("80.5")));
    assert_eq!(rates.per_unit(&CurrencyCode::usd(), september(14)), Some(dec("80.5")));
    assert_eq!(rates.per_unit(&CurrencyCode::usd(), september(30)), Some(dec("81.2")));
    assert_eq!(rates.per_unit(&kzt(), september(20)), Some(dec("0.1563")));
}

#[test]
fn aDayBeforeEveryRateTakesTheFirst() {
    assert_eq!(rates().per_unit(&CurrencyCode::usd(), september(1)), Some(dec("80.1")));
}

#[test]
fn aCurrencyWithoutRatesHasNone() {
    assert_eq!(rates().per_unit(&CurrencyCode::eur(), day(2026, 9, 16)), None);
    assert_eq!(DayRates::empty().per_unit(&CurrencyCode::usd(), day(2026, 9, 16)), None);
}
