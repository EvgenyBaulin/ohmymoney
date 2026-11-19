//! Port of CurrencyCatalogTests.swift.
#![allow(non_snake_case)]

use core_kit::CurrencyCode;
use core_kit::kit::currency_catalog::{CurrencyCatalog, CustomCurrencyRefusal as Refusal};
use core_kit::kit::iso_currencies::IsoCurrencies;
use core_kit::model::CustomCurrency;

fn custom(
    code: &str,
    name: &str,
    symbol: Option<&str>,
    fraction_digits: i64,
    archived: bool,
    sort: i64,
) -> CustomCurrency {
    CustomCurrency {
        code: CurrencyCode::new(code),
        name: name.into(),
        symbol: symbol.map(String::from),
        fraction_digits,
        archived,
        sort,
        ..Default::default()
    }
}

fn tether() -> CustomCurrency {
    custom("UST", "Tether", Some("₮"), 4, false, 0)
}

fn points() -> CustomCurrency {
    custom("PTS", "баллы", None, 0, true, 1)
}

fn catalog() -> CurrencyCatalog {
    CurrencyCatalog::new(vec![tether(), points()])
}

#[test]
fn aCustomCurrencyIsKnownByItsCodeArchivedOrNot() {
    let catalog = catalog();
    assert!(catalog.is_custom(&tether().code));
    assert!(catalog.is_custom(&points().code));
    assert!(!catalog.is_custom(&CurrencyCode::usd()));
    assert!(!CurrencyCatalog::empty().is_custom(&tether().code));
    assert_eq!(catalog.active(), vec![&tether()]);
}

#[test]
fn itsDigitsSymbolAndNameAreTheOwners() {
    let catalog = catalog();
    assert_eq!(catalog.fraction_digits(&tether().code), 4);
    assert_eq!(catalog.fraction_digits(&points().code), 0);
    assert_eq!(catalog.fraction_digits(&CurrencyCode::usd()), 2);
    assert_eq!(catalog.symbol(&tether().code).as_deref(), Some("₮"));
    assert_eq!(catalog.symbol(&points().code), None);
    assert_eq!(catalog.symbol(&CurrencyCode::usd()), None);
    assert_eq!(catalog.name(&tether().code, "en").as_deref(), Some("Tether"));
    assert_eq!(catalog.name(&points().code, "ru").as_deref(), Some("баллы"));
    assert_eq!(catalog.name(&CurrencyCode::eur(), "ru"), None);
}

#[test]
fn aSymbolLeadsBackToItsCurrencyWhileItIsNotArchived() {
    let catalog = catalog();
    assert_eq!(catalog.code_for_symbol("₮"), Some(tether().code));
    assert_eq!(catalog.code_for_symbol(" ₮ "), Some(tether().code));
    assert_eq!(catalog.code_for_symbol("$"), None);
    let archived = CurrencyCatalog::new(vec![custom("BTX", "Bit", Some("Ƀ"), 2, true, 0)]);
    assert_eq!(archived.code_for_symbol("Ƀ"), None);
}

#[test]
fn choicesAreTheEnabledOnesThenTheActiveCustomOnesWithNoLimit() {
    let mut enabled = CurrencyCode::default_enabled();
    enabled.extend(["GBP", "CHF", "JPY", "INR", "PLN"].map(CurrencyCode::new));
    assert_eq!(enabled.len(), 15);
    let mut expected = enabled.clone();
    expected.push(tether().code);
    assert_eq!(catalog().choices(&enabled), expected);
    assert_eq!(catalog().choices(&[tether().code, CurrencyCode::rub()]), vec![tether().code, CurrencyCode::rub()]);
}

#[test]
fn aCodeMustBeThreeCapitalLettersThatAreNoISOCode() {
    assert_eq!(CurrencyCatalog::refusal_for_code("UST", &[]), None);
    assert_eq!(CurrencyCatalog::refusal_for_code("BTC", &[]), None);
    for bad in ["usd", "USDT", "U1T", "ÄBC"] {
        assert_eq!(CurrencyCatalog::refusal_for_code(bad, &[]), Some(Refusal::NotThreeCapitalLetters), "{bad}");
    }
    for iso in ["USD", "XAU", "RUB"] {
        assert_eq!(CurrencyCatalog::refusal_for_code(iso, &[]), Some(Refusal::IsoCode), "{iso}");
    }
    assert_eq!(CurrencyCatalog::refusal_for_code("UST", &[tether()]), Some(Refusal::AlreadyThere));
}

#[test]
fn theWholeCurrencyIsCheckedAndAnEditIsNoClashWithItself() {
    assert_eq!(CurrencyCatalog::refusal(&tether(), &[tether(), points()]), None);
    let nameless = CustomCurrency { name: "  ".into(), ..tether() };
    assert_eq!(CurrencyCatalog::refusal(&nameless, &[]), Some(Refusal::EmptyName));
    let too_precise = CustomCurrency { fraction_digits: 8, ..tether() };
    assert_eq!(CurrencyCatalog::refusal(&too_precise, &[]), Some(Refusal::FractionDigits));
}

#[test]
fn aSymbolOfTheBanksCurrenciesIsRefused() {
    let code = tether().code;
    for sign in ["$", "€", "₽", "£", "¥", "₸", "руб.", "usd", "EUR"] {
        assert_eq!(
            CurrencyCatalog::symbol_refusal(Some(sign), &code, &[]),
            Some(Refusal::SymbolOfBankCurrency),
            "{sign}"
        );
    }
    assert_eq!(CurrencyCatalog::symbol_refusal(Some("₮"), &code, &[]), None);
    assert_eq!(CurrencyCatalog::symbol_refusal(None, &code, &[]), None);
    assert_eq!(CurrencyCatalog::symbol_refusal(Some("  "), &code, &[]), None);
    assert_eq!(CurrencyCatalog::symbol_refusal(Some("b1"), &code, &[]), Some(Refusal::SymbolNotASign));
    assert_eq!(CurrencyCatalog::symbol_refusal(Some("a b"), &code, &[]), Some(Refusal::SymbolNotASign));
    let dollarish = CustomCurrency { symbol: Some("$".into()), ..tether() };
    assert_eq!(CurrencyCatalog::refusal(&dollarish, &[]), Some(Refusal::SymbolOfBankCurrency));
}

#[test]
fn aSymbolAnotherCustomCurrencyGoesByIsTaken() {
    let bitcoin = custom("BTC", "Bitcoin", Some("₮"), 2, false, 0);
    assert_eq!(CurrencyCatalog::refusal(&bitcoin, &[tether()]), Some(Refusal::SymbolTaken));
    let by_code = custom("BTC", "Bitcoin", Some("ust"), 2, false, 0);
    assert_eq!(CurrencyCatalog::refusal(&by_code, &[tether()]), Some(Refusal::SymbolTaken));
}

#[test]
fn theISOListHoldsEveryCurrencyTheBankPublishesAndTheDefaults() {
    let published = [
        "AUD", "AZN", "DZD", "GBP", "AMD", "BHD", "BYN", "BGN", "BOB", "BRL", "HUF", "VND", "HKD", "GEL", "DKK", "AED",
        "USD", "EUR", "EGP", "INR", "IDR", "IRR", "KZT", "CAD", "QAR", "KGS", "CNY", "CUP", "MDL", "MNT", "NGN", "NZD",
        "NOK", "OMR", "PLN", "SAR", "RON", "XDR", "SGD", "TJS", "THB", "BDT", "TRY", "TMT", "UZS", "UAH", "CZK", "SEK",
        "CHF", "ETB", "RSD", "ZAR", "KRW", "JPY", "MMK",
    ];
    let defaults: Vec<String> = CurrencyCode::default_enabled().into_iter().map(|c| c.code).collect();
    for code in published.iter().map(|c| c.to_string()).chain(defaults) {
        assert!(IsoCurrencies::contains(&CurrencyCode::new(&code)), "{code}");
    }
    assert!(IsoCurrencies::codes().iter().all(|c| c.chars().count() == 3 && *c == c.to_uppercase()));
    assert!(!IsoCurrencies::contains(&CurrencyCode::new("BTC")));
}
