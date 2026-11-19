//! Rates from the bank keep the rule of rates: a lone comma or point is the decimal separator,
//! whatever digits stand around it.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::kit::decimal_math;
use core_kit::kit::number_text::NumberText;
use core_kit::kit::typed_number::TypedNumber;
use core_kit::model::RateSource;
use core_kit::{AmountE4, CurrencyCode, Decimal};
use core_rates::*;

fn document(valutes: &[(&str, &str, &str, Option<&str>)]) -> String {
    let mut text = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ValCurs Date=\"26.09.2026\">".to_string();
    for (code, nominal, value, unit) in valutes {
        text += &format!("<Valute><CharCode>{code}</CharCode><Nominal>{nominal}</Nominal><Value>{value}</Value>");
        if let Some(unit) = unit {
            text += &format!("<VunitRate>{unit}</VunitRate>");
        }
        text += "</Valute>";
    }
    text + "</ValCurs>"
}

fn mirror_text(valutes: &[(&str, i64, &str)]) -> String {
    let entries: Vec<String> = valutes
        .iter()
        .map(|(code, nominal, value)| {
            format!("\"{code}\":{{\"CharCode\":\"{code}\",\"Nominal\":{nominal},\"Value\":{value}}}")
        })
        .collect();
    format!("{{\"Date\":\"2026-09-26T11:30:00+03:00\",\"Valute\":{{{}}}}}", entries.join(","))
}

#[test]
fn aValueIsReadByTheRuleOfRates() {
    for (written, expected) in [
        ("83,125", "83.125"),
        ("83,1250", "83.125"),
        ("1,500", "1.5"),
        ("12,345", "12.345"),
        ("100,200", "100.2"),
        ("0,5000", "0.5"),
        ("1234,5678", "1234.5678"),
        ("1 234,5678", "1234.5678"),
        ("83.125", "83.125"),
        ("1.500", "1.5"),
        ("1,234.5", "1234.5"),
        ("1.234,5", "1234.5"),
    ] {
        let snapshot =
            CBRDocumentParser::parse_text(&document(&[("USD", "1", written, None)]), RateSource::Cbr).unwrap();
        assert_eq!(snapshot.rates[&CurrencyCode::usd()].rub_per_unit, dec(expected), "{written}");
        if written == "1,500" {
            assert_eq!(TypedNumber::parse(written), Some(Decimal::from(1_500)));
        }
    }
}

#[test]
fn anUnreadableValueLeavesTheCurrencyOut() {
    for written in ["1,2.3", "1 5", "83,125,5", "abc", "", "1e3", "\u{2212}83,5", "83,5\u{00B2}"] {
        let reading = CBRDocumentParser::read_text(
            &document(&[("USD", "1", written, None), ("EUR", "1", "97,8020", None)]),
            RateSource::Cbr,
        )
        .unwrap();
        assert!(!reading.snapshot.rates.contains_key(&CurrencyCode::usd()), "{written}");
        assert_eq!(reading.rejected, vec![CurrencyCode::usd()], "{written}");
        assert_eq!(reading.snapshot.rates[&CurrencyCode::eur()].rub_per_unit, dec("97.802"));
    }
}

#[test]
fn randomQuotesAreKeptExactly() {
    let mut state: u64 = 26_092_026;
    let mut next = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    };
    for _ in 0..2_000 {
        let quoted = 1 + next() % 99_999_999;
        let nominal = [1i64, 10, 100, 1_000, 10_000][(next() % 5) as usize];
        let whole = quoted / 10_000;
        let fraction = (quoted % 10_000).to_string();
        let value = format!("{whole},{}{fraction}", "0".repeat(4 - fraction.len()));
        let exact = Decimal::new(quoted as i64, 4);
        let per_unit = exact / Decimal::from(nominal);
        let unit_text = NumberText::plain(decimal_math::round(per_unit, 6)).replace('.', ",");
        let nominal_text = nominal.to_string();
        let snapshot = CBRDocumentParser::parse_text(
            &document(&[("KZT", &nominal_text, &value, Some(&unit_text))]),
            RateSource::Cbr,
        )
        .unwrap();
        let rate = snapshot.rates.get(&code("KZT")).unwrap_or_else(|| panic!("«{value}» per {nominal}"));
        assert_eq!(rate.rub_per_unit, exact, "«{value}»");
        assert_eq!(rate.nominal, nominal);
        assert_eq!(rate.per_unit(), per_unit, "«{value}» per {nominal}");
        assert_eq!(snapshot.date, day(2026, 9, 26));
        let json = mirror_text(&[("KZT", nominal, &NumberText::plain(exact))]);
        let mirrored = CBRMirrorParser::parse_text(&json, RateSource::CbrMirror).unwrap().rates[&code("KZT")].clone();
        assert_eq!(mirrored.rub_per_unit, exact, "{exact}");
        assert_eq!(mirrored.nominal, nominal);
    }
}

#[test]
fn theMirrorsNumbersAreExactDecimals() {
    let snapshot = CBRMirrorParser::parse_text(
        &mirror_text(&[("USD", 1, "83.125"), ("EUR", 1, "1.500"), ("AMD", 100, "21.63"), ("JPY", 100, "5.6234E1")]),
        RateSource::CbrMirror,
    )
    .unwrap();
    assert_eq!(snapshot.rates[&CurrencyCode::usd()].rub_per_unit, dec("83.125"));
    assert_eq!(snapshot.rates[&CurrencyCode::eur()].rub_per_unit, dec("1.5"));
    assert_eq!(snapshot.rates[&code("AMD")].per_unit(), dec("0.2163"));
    assert_eq!(snapshot.rates[&code("JPY")].per_unit(), dec("0.56234"));
    let amd = &snapshot.rates[&code("AMD")];
    assert_eq!(amd.to_rubles(AmountE4::whole(1_000)).unwrap(), AmountE4::new(2_163_000));
    assert_eq!(amd.to_rubles(AmountE4::new(1)).unwrap(), AmountE4::ZERO);
    assert_eq!(amd.to_rubles(AmountE4::new(3)).unwrap(), AmountE4::new(1));
    assert_eq!(amd.to_rubles(AmountE4::new(-3)).unwrap(), AmountE4::new(-1));
}

#[test]
fn aContradictingUnitRateLeavesTheCurrencyOut() {
    let agreeing =
        CBRDocumentParser::read_text(&document(&[("AMD", "100", "21,4900", Some("0,2149"))]), RateSource::Cbr).unwrap();
    assert!(agreeing.rejected.is_empty());
    assert_eq!(agreeing.snapshot.rates[&code("AMD")].per_unit(), dec("0.2149"));
    let rounding =
        CBRDocumentParser::read_text(&document(&[("AMD", "100", "21,4950", Some("0,2149"))]), RateSource::Cbr).unwrap();
    assert!(rounding.rejected.is_empty());
    let contradicting = CBRDocumentParser::read_text(
        &document(&[("AMD", "100", "21,4900", Some("21,49")), ("USD", "1", "83,1250", Some("83,125"))]),
        RateSource::Cbr,
    )
    .unwrap();
    assert_eq!(contradicting.rejected, vec![code("AMD")]);
    assert!(contradicting.snapshot.rates.contains_key(&CurrencyCode::usd()));
}
