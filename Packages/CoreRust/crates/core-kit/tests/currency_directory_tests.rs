//! Port of CurrencyDirectoryTests.swift.
#![allow(non_snake_case)]

use core_kit::kit::currency_catalog::CurrencyCatalog;
use core_kit::kit::currency_directory::{CurrencyDirectory, CurrencyRateInfo, RateOrigin};
use core_kit::model::{CustomCurrency, Rate, RateSource};
use core_kit::{CurrencyCode, DateOnly, Decimal};

fn tether() -> CustomCurrency {
    CustomCurrency {
        code: CurrencyCode::new("UST"),
        name: "Tether".into(),
        symbol: Some("₮".into()),
        fraction_digits: 4,
        sort: 0,
        ..Default::default()
    }
}

fn bonus() -> CustomCurrency {
    CustomCurrency { code: CurrencyCode::new("BON"), name: "Бонусы".into(), sort: 1, ..Default::default() }
}

fn catalog() -> CurrencyCatalog {
    CurrencyCatalog::new(vec![tether(), bonus()])
}

fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}

#[test]
fn aFlagIsTwoRegionalIndicators() {
    assert_eq!(CurrencyDirectory::flag_for_region("KZ").as_deref(), Some("🇰🇿"));
    assert_eq!(CurrencyDirectory::flag_for_region("us").as_deref(), Some("🇺🇸"));
    assert_eq!(CurrencyDirectory::flag_for_region("USA"), None);
    assert_eq!(CurrencyDirectory::flag_for_region("1Z"), None);
}

#[test]
fn theRegionIsReadFromTheCodeWithItsExceptions() {
    assert_eq!(CurrencyDirectory::region(&kzt()).as_deref(), Some("KZ"));
    assert_eq!(CurrencyDirectory::region(&CurrencyCode::usd()).as_deref(), Some("US"));
    assert_eq!(CurrencyDirectory::region(&CurrencyCode::eur()).as_deref(), Some("EU"));
    assert_eq!(CurrencyDirectory::region(&CurrencyCode::new("XDR")), None);
    assert_eq!(CurrencyDirectory::region(&CurrencyCode::new("XOF")), None);
    // BTC is no ISO currency: «BT» (Bhutan) is not its country.
    assert_eq!(CurrencyDirectory::region(&CurrencyCode::new("BTC")), None);
}

#[test]
fn aBankCurrencyHasFlagCountryAndFullNameInTheLanguage() {
    let empty = CurrencyCatalog::empty();
    let tenge = CurrencyDirectory::entry(&kzt(), &empty, "ru");
    assert_eq!(tenge.flag.as_deref(), Some("🇰🇿"));
    assert_eq!(tenge.country.as_deref(), Some("Казахстан"));
    assert_eq!(tenge.name, "Казахстанский тенге");
    let dollar = CurrencyDirectory::entry(&CurrencyCode::usd(), &empty, "ru");
    assert_eq!(dollar.name, "Доллар США");
    assert_eq!(dollar.country.as_deref(), Some("США"));
    let euro = CurrencyDirectory::entry(&CurrencyCode::eur(), &empty, "ru");
    assert_eq!(euro.flag.as_deref(), Some("🇪🇺"));
    assert_eq!(euro.country.as_deref(), Some("Еврозона"));
    assert_eq!(euro.name, "Евро");
    let english = CurrencyDirectory::entry(&kzt(), &empty, "en");
    assert_eq!(english.name, "Kazakhstani Tenge");
    assert_eq!(english.country.as_deref(), Some("Kazakhstan"));
}

#[test]
fn aCustomCurrencyKeepsTheOwnersWordsAndHasNoFlag() {
    let coin = CurrencyDirectory::entry(&tether().code, &catalog(), "ru");
    assert_eq!(coin.flag, None);
    assert_eq!(coin.country, None);
    assert!(coin.is_custom);
    assert_eq!(coin.name, "Tether");
    assert_eq!(coin.badge, "₮");
    let points = CurrencyDirectory::entry(&bonus().code, &catalog(), "en");
    assert_eq!(points.name, "Бонусы");
    assert_eq!(points.badge, "Б");
}

#[test]
fn theSearchFindsByCountryCodeAndNameInEitherLanguage() {
    let codes = [kzt(), CurrencyCode::usd(), CurrencyCode::eur(), tether().code, bonus().code];
    let found = |query: &str, language: &str| -> Vec<String> {
        CurrencyDirectory::filter(&codes, query, &catalog(), language).into_iter().map(|c| c.code).collect()
    };
    assert_eq!(found("Казахстан", "ru"), ["KZT"]);
    assert_eq!(found("казах", "ru"), ["KZT"]);
    assert_eq!(found("dollar", "ru"), ["USD"]);
    assert_eq!(found("сша", "ru"), ["USD"]);
    assert_eq!(found("eur", "ru"), ["EUR"]);
    assert_eq!(found("tether", "ru"), ["UST"]);
    assert_eq!(found("₮", "ru"), ["UST"]);
    assert_eq!(found("бонус", "ru"), ["BON"]);
    assert_eq!(found("тенге", "en"), ["KZT"]);
    assert_eq!(found("  ", "ru"), codes.iter().map(|c| c.code.clone()).collect::<Vec<_>>());
    assert!(found("нет такой", "ru").is_empty());
}

#[test]
fn theLatestRateIsOfTheLatestDayAndAHandRateWinsADay() {
    let day1 = DateOnly::from_iso("2026-11-01").unwrap();
    let day3 = DateOnly::from_iso("2026-11-03").unwrap();
    let rate = |date, currency: CurrencyCode, rub: i64, source| Rate {
        source,
        ..Rate::new(date, currency, Decimal::from(rub), 1)
    };
    let rates = [
        rate(day1, CurrencyCode::usd(), 90, RateSource::Cbr),
        rate(day3, CurrencyCode::usd(), 94, RateSource::Cbr),
        rate(day3, CurrencyCode::usd(), 95, RateSource::Manual),
        rate(day3, CurrencyCode::eur(), 100, RateSource::Cbr),
    ];
    let latest = CurrencyRateInfo::latest(&CurrencyCode::usd(), &rates).unwrap();
    assert_eq!(latest.rub_per_unit, Decimal::from(95));
    assert_eq!(latest.source, RateSource::Manual);
    assert_eq!(CurrencyRateInfo::latest(&kzt(), &rates), None);
    assert_eq!(CurrencyRateInfo::origin(RateSource::CbrMirror), RateOrigin::Bank);
    assert_eq!(CurrencyRateInfo::origin(RateSource::Coingecko), RateOrigin::Network);
}

#[test]
fn theListIsTheEnabledOnesUntilAskedForMore() {
    let gel = CurrencyCode::new("GEL");
    let offered = [CurrencyCode::usd(), CurrencyCode::eur(), kzt(), gel];
    let enabled = [CurrencyCode::rub(), CurrencyCode::usd(), kzt()];
    let list = |query: &str, all: bool| -> Vec<String> {
        CurrencyDirectory::listed(&enabled, &offered, &catalog(), query, all, "ru")
            .into_iter()
            .map(|c| c.code)
            .collect()
    };
    assert_eq!(list("", false), ["USD", "KZT", "UST", "BON"]);
    assert_eq!(list("", true), ["RUB", "USD", "EUR", "KZT", "GEL", "UST", "BON"]);
    // A search reaches the currencies that are off, and the ruble.
    assert_eq!(list("грузия", false), ["GEL"]);
    assert_eq!(list("россия", false), ["RUB"]);
    assert_eq!(list("тенге", false), ["KZT"]);
}
