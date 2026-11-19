//! The Bank of Russia XML is read without an XML library.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::model::RateSource;
use core_kit::{AmountE4, CoreError};
use core_rates::*;

fn parse_text(text: &str) -> Result<core_kit::model::RateSnapshot, CoreError> {
    CBRDocumentParser::parse_text(text, RateSource::Cbr)
}

#[test]
fn readsTheWindows1251Fixture() {
    let text = CBRDocumentParser::decode(&cbr_wednesday());
    assert!(text.contains("Австралийский доллар"));
    assert!(text.contains("Японских иен"));
    assert!(!text.contains('\u{FFFD}'));
}

#[test]
fn parsesDateSourceAndEveryCurrency() {
    let snapshot = CBRDocumentParser::parse(&cbr_wednesday(), RateSource::Cbr).unwrap();
    assert_eq!(snapshot.date, day(2026, 9, 16));
    assert_eq!(snapshot.source, RateSource::Cbr);
    assert_eq!(snapshot.rates.len(), 11);
    assert_eq!(snapshot.rates[&code("USD")].rub_per_unit, dec("83.1250"));
    assert_eq!(snapshot.rates[&code("EUR")].nominal, 1);
}

#[test]
fn decimalCommaBecomesADecimalValue() {
    let snapshot = CBRDocumentParser::parse(&cbr_wednesday(), RateSource::Cbr).unwrap();
    let aud = &snapshot.rates[&code("AUD")];
    assert_eq!(aud.rub_per_unit, dec("59.9930"));
    assert_eq!(aud.per_unit(), dec("59.993"));
}

#[test]
fn nominalIsKeptAsWritten() {
    let snapshot = CBRDocumentParser::parse(&cbr_wednesday(), RateSource::Cbr).unwrap();
    for (currency, nominal) in [("AMD", 100), ("KZT", 100), ("JPY", 100), ("TRY", 10), ("THB", 10), ("CNY", 1)] {
        assert_eq!(snapshot.rates[&code(currency)].nominal, nominal, "{currency}");
    }
}

#[test]
fn nominalOfHundredConvertsToRubles() {
    let snapshot = CBRDocumentParser::parse(&cbr_wednesday(), RateSource::Cbr).unwrap();
    let amd = &snapshot.rates[&code("AMD")];
    assert_eq!(amd.rub_per_unit, dec("21.4900"));
    assert_eq!(amd.per_unit(), dec("0.2149"));
    assert_eq!(amd.to_rubles(AmountE4::whole(100)).unwrap(), AmountE4::new(214_900));
    assert_eq!(amd.to_rubles(AmountE4::whole(1)).unwrap(), AmountE4::new(2_149));
    let jpy = &snapshot.rates[&code("JPY")];
    assert_eq!(jpy.to_rubles(AmountE4::whole(1_000)).unwrap(), AmountE4::new(5_623_400));
}

#[test]
fn nominalOfTenConvertsToRubles() {
    let snapshot = CBRDocumentParser::parse(&cbr_wednesday(), RateSource::Cbr).unwrap();
    let thb = &snapshot.rates[&code("THB")];
    assert_eq!(thb.per_unit(), dec("2.6115"));
    assert_eq!(thb.to_rubles(AmountE4::whole(10)).unwrap(), AmountE4::new(261_150));
}

#[test]
fn lineBreaksAndStrayWhitespaceDoNotMatter() {
    let compact = "<?xml version=\"1.0\" encoding=\"windows-1251\"?><ValCurs Date=\"16.09.2026\" name=\"Foreign Currency Market\"><Valute ID=\"R01235\"><NumCode>840</NumCode><CharCode>USD</CharCode><Nominal>1</Nominal><Name>Dollar</Name><Value>83,1250</Value><VunitRate>83,125</VunitRate></Valute></ValCurs>";
    let spaced = r#"<?xml version="1.0" encoding="windows-1251"?>
<ValCurs    Date = "16.09.2026"
            name='Foreign Currency Market'  >
  <Valute   ID="R01235" >
    <NumCode> 840 </NumCode>
    <CharCode>  USD  </CharCode>
    <Nominal>
      1
    </Nominal>
    <Name>Dollar</Name>
    <Value>  83,1250  </Value>
    <VunitRate>83,125</VunitRate>
  </Valute>
</ValCurs>"#;
    let first = parse_text(compact).unwrap();
    let second = parse_text(spaced).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.rates[&code("USD")].rub_per_unit, dec("83.125"));
}

#[test]
fn theSourceCanBeOverridden() {
    let snapshot = CBRDocumentParser::parse(&cbr_wednesday(), RateSource::Imported).unwrap();
    assert_eq!(snapshot.source, RateSource::Imported);
    assert_eq!(snapshot.rates[&code("USD")].source, RateSource::Imported);
}

#[test]
fn aUTF8DocumentIsAlsoAccepted() {
    let text = r#"<?xml version="1.0" encoding="utf-8"?>
<ValCurs Date="16.09.2026" name="Foreign Currency Market">
  <Valute ID="R01060"><NumCode>051</NumCode><CharCode>AMD</CharCode>
  <Nominal>100</Nominal><Name>Армянских драмов</Name>
  <Value>21,4900</Value><VunitRate>0,21490</VunitRate></Valute>
</ValCurs>"#;
    assert_eq!(CBRDocumentParser::parse(text.as_bytes(), RateSource::Cbr).unwrap().rates[&code("AMD")].nominal, 100);
}

#[test]
fn aUnitRateInScientificNotationIsAccepted() {
    let text = r#"<?xml version="1.0" encoding="utf-8"?>
<ValCurs Date="31.10.2026" name="Foreign Currency Market">
  <Valute ID="R01300"><NumCode>364</NumCode><CharCode>IRR</CharCode>
  <Nominal>1000000</Nominal><Name>Иранских риалов</Name>
  <Value>43,3215</Value><VunitRate>4,33215E-05</VunitRate></Valute>
</ValCurs>"#;
    let reading = CBRDocumentParser::read(text.as_bytes(), RateSource::Cbr).unwrap();
    assert!(reading.rejected.is_empty());
    assert_eq!(reading.snapshot.rates[&code("IRR")].nominal, 1_000_000);
}

#[test]
fn aWrongUnitRateInScientificNotationIsRefused() {
    let text = r#"<?xml version="1.0" encoding="utf-8"?>
<ValCurs Date="31.10.2026" name="Foreign Currency Market">
  <Valute ID="R01300"><CharCode>IRR</CharCode><Nominal>1000000</Nominal>
  <Value>43,3215</Value><VunitRate>4,33215E-04</VunitRate></Valute>
  <Valute ID="R01235"><CharCode>USD</CharCode><Nominal>1</Nominal>
  <Value>80,5573</Value><VunitRate>80,5573</VunitRate></Valute>
</ValCurs>"#;
    let reading = CBRDocumentParser::read(text.as_bytes(), RateSource::Cbr).unwrap();
    assert_eq!(reading.rejected, vec![code("IRR")]);
}

#[test]
fn commentsAndEntitiesAreUnderstood() {
    let text = r#"<?xml version="1.0" encoding="utf-8"?>
<!-- published by the bank -->
<ValCurs Date="16.09.2026" name="Foreign &amp; Domestic">
  <Valute ID="R01235"><CharCode>USD</CharCode><Nominal>1</Nominal>
  <Name>Dollar &#8212; USA</Name><Value>83,1250</Value></Valute>
</ValCurs>"#;
    assert_eq!(
        CBRDocumentParser::parse(text.as_bytes(), RateSource::Cbr).unwrap().rates[&code("USD")].rub_per_unit,
        dec("83.125")
    );
}

#[test]
fn emptyInputFails() {
    assert!(CBRDocumentParser::parse(&[], RateSource::Cbr).is_err());
}

#[test]
fn truncatedDocumentFails() {
    assert!(CBRDocumentParser::parse(&cbr_wednesday()[..300], RateSource::Cbr).is_err());
}

#[test]
fn unterminatedTagFails() {
    assert!(parse_text("<?xml version=\"1.0\"?><ValCurs Date=\"16.09.2026\"><Valute ID=\"R0").is_err());
}

#[test]
fn mismatchedClosingTagFails() {
    let text = "<ValCurs Date=\"16.09.2026\"><Valute><CharCode>USD</Nominal><Value>83,1</Value>\n</Valute></ValCurs>";
    assert!(parse_text(text).is_err());
}

#[test]
fn aDifferentRootFails() {
    assert!(parse_text("<html><body>503 Service Unavailable</body></html>").is_err());
}

#[test]
fn missingDateAttributeFails() {
    assert_eq!(parse_text("<ValCurs name=\"Foreign Currency Market\"></ValCurs>"), Err(CoreError::InvalidDate));
}

#[test]
fn impossibleOrMisshapenDatesFail() {
    for written in ["31.02.2026", "2026-09-16", "16/09/2026", "1.9.2026"] {
        assert_eq!(CBRDocumentParser::document_day(written), Err(CoreError::InvalidDate), "{written}");
    }
    assert_eq!(CBRDocumentParser::document_day(" 16.09.2026 "), Ok(day(2026, 9, 16)));
}

#[test]
fn aValueThatIsNotANumberFails() {
    let text = "<ValCurs Date=\"16.09.2026\"><Valute><CharCode>USD</CharCode><Nominal>1</Nominal>\n<Value>n/a</Value></Valute></ValCurs>";
    assert!(parse_text(text).is_err());
}

#[test]
fn aNominalOfZeroFails() {
    let text = "<ValCurs Date=\"16.09.2026\"><Valute><CharCode>USD</CharCode><Nominal>0</Nominal>\n<Value>83,1250</Value></Valute></ValCurs>";
    assert!(parse_text(text).is_err());
}

#[test]
fn aNominalThatIsNotAWholeNumberFails() {
    for nominal in [
        "<Nominal>100.0</Nominal>",
        "<Nominal>1 00</Nominal>",
        "<Nominal></Nominal>",
        "<Nominal/>",
        "<Nominal>сто</Nominal>",
        "",
    ] {
        let text = format!(
            "<ValCurs Date=\"16.09.2026\"><Valute><CharCode>JPY</CharCode>{nominal}\n<Value>56,2349</Value></Valute></ValCurs>"
        );
        assert!(parse_text(&text).is_err(), "{nominal}");
    }
}

#[test]
fn aUnitRateThatContradictsTheValueFails() {
    let text = "<ValCurs Date=\"16.09.2026\"><Valute><CharCode>AMD</CharCode><Nominal>100</Nominal>\n<Value>21,4900</Value><VunitRate>2,14900</VunitRate></Valute></ValCurs>";
    assert!(parse_text(text).is_err());
}

#[test]
fn oneBrokenCurrencyIsLeftOutAndTheRestOfTheDayIsRead() {
    let text = r#"<ValCurs Date="16.09.2026">
<Valute><CharCode>USD</CharCode><Nominal>1</Nominal><Value>83,1250</Value>
<VunitRate>83,125</VunitRate></Valute>
<Valute><CharCode>JPY</CharCode><Nominal>100</Nominal><Value>56,2349</Value>
<VunitRate>56,2349</VunitRate></Valute>
<Valute><CharCode>AMD</CharCode><Nominal>1.0</Nominal><Value>21,4900</Value></Valute>
<Valute><CharCode>EUR</CharCode><Nominal>1</Nominal><Value>n/a</Value></Valute>
</ValCurs>"#;
    let snapshot = parse_text(text).unwrap();
    assert_eq!(snapshot.rates.keys().map(|c| c.code.as_str()).collect::<Vec<_>>(), vec!["USD"]);
    let reading = CBRDocumentParser::read_text(text, RateSource::Cbr).unwrap();
    assert_eq!(reading.snapshot, snapshot);
    assert_eq!(reading.rejected.iter().map(|c| c.code.as_str()).collect::<Vec<_>>(), vec!["JPY", "AMD", "EUR"]);
}

#[test]
fn aUnitRateRoundedByTheFeedIsAccepted() {
    let text = "<ValCurs Date=\"16.09.2026\"><Valute><CharCode>JPY</CharCode><Nominal>100</Nominal>\n<Value>56,2349</Value><VunitRate>0,5623</VunitRate></Valute></ValCurs>";
    assert_eq!(parse_text(text).unwrap().rates[&code("JPY")].nominal, 100);
}
