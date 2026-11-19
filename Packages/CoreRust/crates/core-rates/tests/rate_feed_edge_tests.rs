//! Rate documents that are not quite right.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::model::{Rate, RateSource};
use core_kit::{CurrencyCode, Decimal};
use core_rates::*;

fn usd() -> CurrencyCode {
    code("USD")
}

#[test]
fn aCurrencyMissingFromTheDocumentKeepsItsOldRateAndStaysWanted() {
    let text = r#"<?xml version="1.0" encoding="utf-8"?>
<ValCurs Date="18.09.2026" name="Foreign Currency Market">
  <Valute ID="R01239"><CharCode>EUR</CharCode><Nominal>1</Nominal>
  <Value>97,8020</Value></Valute>
</ValCurs>"#;
    let (wednesday, friday) = (day(2026, 9, 16), day(2026, 9, 18));
    let table = RateTable::default()
        .merging(&CBRDocumentParser::parse(&cbr_wednesday(), RateSource::Cbr).unwrap())
        .merging(&CBRDocumentParser::parse(text.as_bytes(), RateSource::Cbr).unwrap());
    assert_eq!(table.rate(&code("EUR"), friday).map(|r| r.date), Some(friday));
    assert_eq!(table.rate(&usd(), friday).map(|r| r.date), Some(wednesday));
    assert!(table.needs_fetch(&usd(), friday));
    assert_eq!(table.resolve(&usd(), friday).map(|r| r.is_provisional), Some(true));
}

#[test]
fn aRateOfZeroOrLessIsRefused() {
    for value in ["0,0000", "-83,5600"] {
        let text = format!(
            "<ValCurs Date=\"18.09.2026\"><Valute><CharCode>USD</CharCode><Nominal>1</Nominal>\n<Value>{value}</Value></Valute></ValCurs>"
        );
        assert!(CBRDocumentParser::parse_text(&text, RateSource::Cbr).is_err(), "{value}");
    }
}

#[test]
fn theMirrorRefusesARateOfZeroOrLessToo() {
    for value in ["0", "-83.56"] {
        let text = format!(
            "{{\"Date\":\"2026-09-18T11:30:00+03:00\",\"Valute\":{{\"USD\":{{\"CharCode\":\"USD\",\"Nominal\":1,\"Value\":{value}}}}}}}"
        );
        assert!(CBRMirrorParser::parse_text(&text, RateSource::CbrMirror).is_err(), "{value}");
    }
}

#[test]
fn windows1251BytesWithoutADeclarationAreStillRead() {
    let text = "<ValCurs Date=\"18.09.2026\" name=\"Foreign Currency Market\">\n<Valute ID=\"R01235\"><CharCode>USD</CharCode><Nominal>1</Nominal>\n<Name>Доллар США</Name><Value>83,5600</Value></Valute></ValCurs>";
    let data = CP1251::encode(text).expect("the fixture must fit in the code page");
    assert!(std::str::from_utf8(&data).is_err(), "the bytes must not pass as UTF-8");
    let snapshot = CBRDocumentParser::parse(&data, RateSource::Cbr).unwrap();
    assert_eq!(snapshot.date, day(2026, 9, 18));
    assert_eq!(snapshot.rates[&usd()].rub_per_unit, dec("83.56"));
}

#[test]
fn aByteOrderMarkBeforeUTF8IsSkipped() {
    let text = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ValCurs Date=\"18.09.2026\"><Valute><CharCode>USD</CharCode><Nominal>1</Nominal>\n<Value>83,5600</Value></Valute></ValCurs>";
    let mut data = vec![0xEF, 0xBB, 0xBF];
    data.extend_from_slice(text.as_bytes());
    assert_eq!(CBRDocumentParser::parse(&data, RateSource::Cbr).unwrap().rates[&usd()].nominal, 1);
}

#[test]
fn loadingTheCacheRowByRowKeepsTheSamePrecedence() {
    let friday = day(2026, 9, 18);
    let make = |value: i64, source: RateSource| Rate {
        date: friday,
        currency: usd(),
        rub_per_unit: Decimal::from(value),
        nominal: 1,
        source,
        fetched_at: None,
    };
    let (manual, fetched, mirrored) =
        (make(90, RateSource::Manual), make(84, RateSource::Cbr), make(85, RateSource::CbrMirror));
    let table = RateTable::default();
    assert_eq!(table.merging_rates(&[manual.clone(), fetched.clone()]).rate(&usd(), friday), Some(manual.clone()));
    assert_eq!(table.merging_rates(&[fetched.clone(), manual.clone()]).rate(&usd(), friday), Some(manual));
    assert_eq!(table.merging_rates(&[fetched.clone(), mirrored.clone()]).rate(&usd(), friday), Some(fetched.clone()));
    assert_eq!(table.merging_rates(&[mirrored, fetched.clone()]).rate(&usd(), friday), Some(fetched));
}

#[test]
fn aDocumentDayIsReadInMoscowWhateverTheMachineThinks() {
    assert_eq!(CBRDocumentParser::document_day("01.01.2026").unwrap(), day(2026, 1, 1));
    assert_eq!(CBRMirrorParser::moscow_day("2026-01-01T00:30:00+03:00").unwrap(), day(2026, 1, 1));
    assert_eq!(CBRMirrorParser::moscow_day("2025-12-31T22:30:00Z").unwrap(), day(2026, 1, 1));
}
