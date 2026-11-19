//! График валюты.
#![allow(non_snake_case)]

mod common;

use std::cell::RefCell;
use std::collections::BTreeSet;

use common::*;
use core_kit::{CalendarContext, CurrencyCode, DateOnly, Decimal};
use core_rates::*;

fn today() -> DateOnly {
    day(2026, 10, 7)
}

#[test]
fn theDaysOfEachPeriod() {
    let week = CurrencyChart::days(CurrencyChartPeriod::Week, today(), &CalendarContext::utc());
    assert!(week.len() == 7 && week.last() == Some(&today()) && week.first() == Some(&day(2026, 10, 1)));
    assert_eq!(CurrencyChart::days(CurrencyChartPeriod::Month, today(), &CalendarContext::utc()).len(), 11);
    let year = CurrencyChart::days(CurrencyChartPeriod::Year, today(), &CalendarContext::utc());
    assert!(year.len() == 13 && year[0] < day(2025, 10, 20));
}

#[test]
fn theRateOfAPair() {
    let usd = CurrencyPair::new(CurrencyCode::usd(), CurrencyCode::rub());
    assert_eq!(CurrencyChart::rate_e4(&usd, Some(dec("92.5")), None), Some(925_000));
    let usd_eur = CurrencyPair::new(CurrencyCode::usd(), CurrencyCode::eur());
    assert_eq!(CurrencyChart::rate_e4(&usd_eur, Some(Decimal::from(90)), Some(Decimal::from(100))), Some(9_000));
    assert_eq!(CurrencyChart::rate_e4(&usd_eur, Some(Decimal::from(90)), None), None);
}

#[test]
fn theChangeOverThePeriod() {
    let points =
        [CurrencyChartPoint { day: today(), rate_e4: 900_000 }, CurrencyChartPoint { day: today(), rate_e4: 945_000 }];
    assert_eq!(CurrencyChart::summary(&points), Some((945_000, 45_000, 500)));
    assert_eq!(CurrencyChart::summary(&points[..1]), None);
}

#[test]
fn thePairsOffered() {
    let pairs = CurrencyChart::pairs(&[CurrencyCode::rub(), CurrencyCode::usd(), code("KZT")], &CurrencyCode::rub());
    assert_eq!(pairs.iter().map(ToString::to_string).collect::<Vec<_>>(), vec!["USD/RUB", "EUR/RUB", "KZT/RUB"]);
}

#[test]
fn theChoiceIsKept() {
    let encoded =
        CurrencyChart::encode(&CurrencyPair::new(CurrencyCode::eur(), CurrencyCode::rub()), CurrencyChartPeriod::Year);
    let (pair, period) = CurrencyChart::decode(Some(&encoded));
    assert!(pair.to_string() == "EUR/RUB" && period == CurrencyChartPeriod::Year);
    assert_eq!(CurrencyChart::decode(None).0.to_string(), "USD/RUB");
    assert_eq!(CurrencyChart::decode(Some("junk")).1, CurrencyChartPeriod::Month);
}

#[test]
fn thePairsOfAnotherDefaultCurrency() {
    let pairs = CurrencyChart::pairs(&[CurrencyCode::eur(), code("KZT"), CurrencyCode::eur()], &CurrencyCode::eur());
    assert_eq!(
        pairs.iter().map(ToString::to_string).collect::<Vec<_>>(),
        vec!["USD/RUB", "EUR/RUB", "KZT/EUR", "KZT/RUB"]
    );
    assert!(pairs.iter().all(|p| p.base != p.quote));
}

#[test]
fn thePointsOfThePeriod() {
    let days = CurrencyChart::days(CurrencyChartPeriod::Week, today(), &CalendarContext::utc());
    let asked = RefCell::new(BTreeSet::new());
    let usd_rub = CurrencyChart::points(
        &CurrencyPair::new(CurrencyCode::usd(), CurrencyCode::rub()),
        &days,
        |currency, d| {
            asked.borrow_mut().insert(currency.clone());
            if d == days[2] { None } else { Some(Decimal::from(90 + d.day)) }
        },
        || false,
    )
    .unwrap();
    assert_eq!(usd_rub.len(), days.len() - 1);
    assert_eq!(
        usd_rub.iter().map(|p| p.day).collect::<Vec<_>>(),
        days.iter().copied().filter(|d| *d != days[2]).collect::<Vec<_>>()
    );
    assert_eq!(usd_rub.last(), Some(&CurrencyChartPoint { day: today(), rate_e4: 970_000 }));
    assert_eq!(*asked.borrow(), BTreeSet::from([CurrencyCode::usd()]));
    let usd_eur = CurrencyChart::points(
        &CurrencyPair::new(CurrencyCode::usd(), CurrencyCode::eur()),
        &[today()],
        |currency, _| Some(Decimal::from(if *currency == CurrencyCode::usd() { 90 } else { 100 })),
        || false,
    );
    assert_eq!(usd_eur, Some(vec![CurrencyChartPoint { day: today(), rate_e4: 9_000 }]));
    // Called off on the way: nothing is returned.
    assert_eq!(
        CurrencyChart::points(
            &CurrencyPair::new(CurrencyCode::usd(), CurrencyCode::rub()),
            &days,
            |_, _| None,
            || true
        ),
        None
    );
}

#[test]
fn aStoredChoiceOfAPairOfOneCurrencyFallsBack() {
    assert_eq!(CurrencyPair::from_text("USD/USD"), None);
    assert_eq!(CurrencyChart::decode(Some("USD/USD|week")).0.to_string(), "USD/RUB");
    assert_eq!(CurrencyChart::decode(Some("kzt/rub|week")).0.to_string(), "KZT/RUB");
    assert_eq!(CurrencyChart::decode(Some("kzt/rub|week")).1, CurrencyChartPeriod::Week);
}
