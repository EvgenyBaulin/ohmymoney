//! CoinGecko prices become rates of the owner's own currencies.
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::*;
use core_kit::model::{CustomCurrency, CustomRateSource, Rate, RateSource};
use core_kit::{Decimal, Instant};
use core_rates::*;

fn today() -> core_kit::DateOnly {
    day(2026, 10, 28)
}

fn now() -> Instant {
    Instant::from_seconds(1_800_000_000)
}

fn coin(currency: &str, id: Option<&str>, source: Option<CustomRateSource>, archived: bool) -> CustomCurrency {
    CustomCurrency {
        code: code(currency),
        name: currency.into(),
        fraction_digits: 4,
        archived,
        rate_source: source,
        coin_id: id.map(String::from),
        ..Default::default()
    }
}

fn network(currency: &str, id: Option<&str>) -> CustomCurrency {
    coin(currency, id, Some(CustomRateSource::Coingecko), false)
}

#[test]
fn theDocumentIsReadExactlyAndOddCoinsAreLeftOut() {
    let prices = CoinGeckoParser::parse(&fixture("coingecko_simple_price.json")).unwrap();
    assert_eq!(prices.get("bitcoin"), Some(&dec("6512345.12")));
    assert_eq!(prices.get("ethereum"), Some(&Decimal::from(310_000)));
    assert_eq!(prices.get("dogecoin"), Some(&dec("0.0123")));
    assert_eq!(prices.get("broken"), None);
    assert_eq!(prices.get("zero"), None);
}

#[test]
fn aDocumentThatIsNotAnObjectFails() {
    assert!(CoinGeckoParser::parse(b"[1,2]").is_err());
    assert!(CoinGeckoParser::parse(b"not json").is_err());
}

#[test]
fn coinIdsAreChecked() {
    assert!(CoinGeckoParser::is_valid_coin_id("bitcoin"));
    assert!(CoinGeckoParser::is_valid_coin_id("usd-coin"));
    assert!(!CoinGeckoParser::is_valid_coin_id(""));
    assert!(!CoinGeckoParser::is_valid_coin_id("Bitcoin"));
    assert!(!CoinGeckoParser::is_valid_coin_id("btc&vs=usd"));
    assert!(!CoinGeckoParser::is_valid_coin_id(&"a".repeat(65)));
}

#[test]
fn onlyLiveNetworkCoinsAreAsked() {
    let currencies = [
        network("BTC", Some("bitcoin")),
        network("WBT", Some("bitcoin")),
        network("ETH", Some("ethereum")),
        coin("OLD", Some("old-coin"), Some(CustomRateSource::Coingecko), true),
        coin("HND", Some("hand"), Some(CustomRateSource::Manual), false),
        network("NIL", None),
        network("BAD", Some("Bad Id")),
    ];
    assert_eq!(CryptoRates::coin_ids(&currencies, true), vec!["bitcoin", "ethereum"]);
    assert!(CryptoRates::coin_ids(&currencies, false).is_empty());
}

#[test]
fn ratesAreStoredAsNetworkOnesAndAHandTypedRateOfTheDayStays() {
    let currencies = [network("BTC", Some("bitcoin")), network("ETH", Some("ethereum"))];
    let prices = BTreeMap::from([
        ("bitcoin".to_string(), Decimal::from(6_500_000)),
        ("ethereum".to_string(), Decimal::from(300_000)),
    ]);
    let all = CryptoRates::rates(&prices, &currencies, today(), &BTreeSet::new(), now());
    assert_eq!(all.iter().map(|r| r.currency.code.as_str()).collect::<Vec<_>>(), vec!["BTC", "ETH"]);
    assert!(all.iter().all(|r| !r.source.is_protected() && r.nominal == 1 && r.date == today()));
    assert!(all.iter().all(|r| r.source == RateSource::Coingecko), "a coin's price has a mark of its own");
    assert_eq!(RateSource::Coingecko.raw_value(), "coingecko");
    let kept = CryptoRates::rates(&prices, &currencies, today(), &BTreeSet::from([code("BTC")]), now());
    assert_eq!(kept.iter().map(|r| r.currency.code.as_str()).collect::<Vec<_>>(), vec!["ETH"]);
}

#[test]
fn aNetworkRateIsReplacedByTheNextOneButNeverAHandTypedOne() {
    let btc = code("BTC");
    let make = |value: i64, source: RateSource| Rate {
        date: today(),
        currency: btc.clone(),
        rub_per_unit: Decimal::from(value),
        source,
        ..Default::default()
    };
    let first = make(6_500_000, CryptoRates::NETWORK_MARK);
    let second = make(6_600_000, CryptoRates::NETWORK_MARK);
    let typed = make(1, RateSource::Manual);
    assert_eq!(
        RateTable::from_rates(&[first.clone(), second.clone()]).rate(&btc, today()).map(|r| r.per_unit()),
        Some(Decimal::from(6_600_000))
    );
    assert_eq!(RateTable::from_rates(&[typed, second]).rate(&btc, today()).map(|r| r.per_unit()), Some(Decimal::ONE));
    let later = day(2026, 11, 5);
    let resolved = RateTable::from_rates(&[first]).resolve(&btc, later).unwrap();
    assert_eq!(resolved.rate.date, today());
    assert!(!resolved.is_provisional);
}

// The source of coin rates defaults to the network.

#[test]
fn missingOrUnknownReadsAsTheDefault() {
    assert_eq!(CryptoRateSetting::source(None), CustomRateSource::Coingecko);
    assert_eq!(CryptoRateSetting::source(Some("bogus")), CustomRateSource::Coingecko);
    assert_eq!(CryptoRateSetting::source(Some("manual")), CustomRateSource::Manual);
    assert_eq!(CryptoRateSetting::source(Some("coingecko")), CustomRateSource::Coingecko);
    assert_eq!(CryptoRateSetting::KEY, "crypto.rateSource");
}
