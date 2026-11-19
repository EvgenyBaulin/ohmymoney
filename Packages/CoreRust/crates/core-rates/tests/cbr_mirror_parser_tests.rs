//! The fallback JSON mirror is read without binary floating point.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::model::RateSource;
use core_kit::{AmountE4, Decimal};
use core_rates::*;

fn parse(text: &str) -> Result<core_kit::model::RateSnapshot, core_kit::CoreError> {
    CBRMirrorParser::parse_text(text, RateSource::CbrMirror)
}

#[test]
fn parsesDateSourceAndCurrencies() {
    let snapshot = CBRMirrorParser::parse(&mirror(), RateSource::CbrMirror).unwrap();
    assert_eq!(snapshot.date, day(2026, 9, 18));
    assert_eq!(snapshot.source, RateSource::CbrMirror);
    assert_eq!(snapshot.rates.len(), 9);
    assert_eq!(snapshot.rates[&code("USD")].source, RateSource::CbrMirror);
}

#[test]
fn valuesKeepEveryPublishedDigit() {
    let snapshot = CBRMirrorParser::parse(&mirror(), RateSource::CbrMirror).unwrap();
    assert_eq!(snapshot.rates[&code("USD")].rub_per_unit, dec("83.56"));
    assert_eq!(snapshot.rates[&code("EUR")].rub_per_unit, dec("97.802"));
    assert_eq!(snapshot.rates[&code("AUD")].rub_per_unit, dec("60.112"));
}

#[test]
fn nominalIsCarriedOver() {
    let snapshot = CBRMirrorParser::parse(&mirror(), RateSource::CbrMirror).unwrap();
    let amd = &snapshot.rates[&code("AMD")];
    assert_eq!(amd.nominal, 100);
    assert_eq!(amd.per_unit(), dec("0.2163"));
    assert_eq!(amd.to_rubles(AmountE4::whole(100)).unwrap(), AmountE4::new(216_300));
    assert_eq!(snapshot.rates[&code("TRY")].nominal, 10);
    assert_eq!(snapshot.rates[&code("CNY")].nominal, 1);
}

#[test]
fn longNumbersSurviveWithoutRounding() {
    let text = "{\"Date\":\"2026-09-18T11:30:00+03:00\",\"Valute\":{\"XXX\":{\"CharCode\":\"XXX\",\n\"Nominal\":1,\"Value\":123456789.123456789}}}";
    let rate = parse(text).unwrap().rates[&code("XXX")].clone();
    assert_eq!(rate.rub_per_unit, dec("123456789.123456789"));
    assert_eq!(core_kit::kit::decimal_math::plain_description(rate.rub_per_unit), "123456789.123456789");
}

#[test]
fn aNominalThatIsNotAWholeNumberFails() {
    for nominal in [
        "\"Nominal\":100.0,",
        "\"Nominal\":\" 100 \",",
        "\"Nominal\":\"\",",
        "\"Nominal\":null,",
        "\"Nominal\":1e2,",
        "",
    ] {
        let text = format!(
            "{{\"Date\":\"2026-09-18T11:30:00+03:00\",\"Valute\":{{\"JPY\":{{{nominal}\"CharCode\":\"JPY\",\"Value\":56.2349}}}}}}"
        );
        assert!(parse(&text).is_err(), "{nominal}");
    }
}

#[test]
fn aQuotedNominalIsRead() {
    let text = "{\"Date\":\"2026-09-18T11:30:00+03:00\",\"Valute\":{\"JPY\":{\"Nominal\":\"100\",\"CharCode\":\"JPY\",\"Value\":56.2349}}}";
    assert_eq!(parse(text).unwrap().rates[&code("JPY")].nominal, 100);
}

#[test]
fn rawNumbersAreKeptAsWrittenText() {
    let document = RawJSON::parse_text("{\"a\":0.1,\"b\":1e3,\"c\":-7,\"d\":\"0.3\"}").unwrap();
    let members = document.object_value().unwrap();
    assert_eq!(members["a"], RawJSON::Number("0.1".into()));
    assert_eq!(members["b"], RawJSON::Number("1e3".into()));
    assert_eq!(members["c"], RawJSON::Number("-7".into()));
    assert_eq!(members["a"].decimal_value(), Some(dec("0.1")));
    assert_eq!(members["b"].decimal_value(), Some(Decimal::from(1000)));
    assert_eq!(members["d"].decimal_value(), Some(dec("0.3")));
}

#[test]
fn escapedStringsAreDecoded() {
    let document = RawJSON::parse_text("{\"a\":\"\\u0420\\u0443\\u0431\\u043B\\u044C\"}").unwrap();
    assert_eq!(document.object_value().unwrap()["a"].string_value(), Some("Рубль"));
}

#[test]
fn timestampsAreReadInTheMoscowZone() {
    assert_eq!(CBRMirrorParser::moscow_day("2026-09-18T11:30:00+03:00").unwrap(), day(2026, 9, 18));
    assert_eq!(CBRMirrorParser::moscow_day("2026-09-18T23:30:00Z").unwrap(), day(2026, 9, 19));
    assert_eq!(CBRMirrorParser::moscow_day("2026-09-18T11:30:00").unwrap(), day(2026, 9, 18));
    assert_eq!(CBRMirrorParser::moscow_day("2026-09-18T00:30:00+0500").unwrap(), day(2026, 9, 17));
}

#[test]
fn brokenDocumentsRaiseErrors() {
    assert!(CBRMirrorParser::parse(&[], RateSource::CbrMirror).is_err());
    assert!(parse("{\"Date\":").is_err());
    assert!(parse("[1,2,3]").is_err());
    assert!(parse("{\"Valute\":{}}").is_err());
    assert!(parse("{\"Date\":\"2026-13-40T11:30:00+03:00\",\"Valute\":{}}").is_err());
    assert!(
        parse("{\"Date\":\"2026-09-18T11:30:00+03:00\",\"Valute\":{\"USD\":{\"Nominal\":0,\"CharCode\":\"USD\",\"Value\":83.56}}}")
            .is_err()
    );
}

#[test]
fn deeplyNestedDocumentsAreRefusedNotOverflowed() {
    for opening in ["[", "{\"a\":"] {
        let hostile = opening.repeat(200_000);
        assert!(RawJSON::parse_text(&hostile).is_err());
        assert!(parse(&hostile).is_err());
    }
    let deep = "[".repeat(RawJSON::MAX_DEPTH + 1) + &"]".repeat(RawJSON::MAX_DEPTH + 1);
    assert!(RawJSON::parse_text(&deep).is_err());
    let allowed = "[".repeat(RawJSON::MAX_DEPTH) + &"]".repeat(RawJSON::MAX_DEPTH);
    assert!(RawJSON::parse_text(&allowed).is_ok());
}

#[test]
fn trailingContentIsRejected() {
    assert!(RawJSON::parse_text("{\"a\":1} tail").is_err());
}
