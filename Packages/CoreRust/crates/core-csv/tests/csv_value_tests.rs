//! `CSVValue` formats amounts, dates and booleans as plain CSV text.
#![allow(non_snake_case)]

use core_csv::csv_value;
use core_kit::kit::decimal_math;
use core_kit::{AmountE4, DateOnly, Instant, MonthKey, Uuid};

#[test]
fn zeroAmountHasNoSign() {
    assert_eq!(csv_value::amount(AmountE4::ZERO), "0");
}

#[test]
fn negativeAmountKeepsItsSign() {
    assert_eq!(csv_value::amount(AmountE4::new(-12_345_678)), "-1234.5678");
}

#[test]
fn fourFractionDigitsRoundTripExactly() {
    let amount = AmountE4::from_decimal(decimal_math::foundation_decimal("1234.5678").unwrap()).unwrap();
    assert_eq!(csv_value::amount(amount), "1234.5678");
}

#[test]
fn veryLargeAmountsRenderWithoutAnExponent() {
    let text = csv_value::amount(AmountE4::new(i64::MAX));
    assert!(!text.contains('e') && !text.contains('E'));
    assert_eq!(text, "922337203685477.5807");
}

#[test]
fn wholeAmountsHaveNoFractionInTheText() {
    assert_eq!(csv_value::amount(AmountE4::whole(250)), "250");
}

#[test]
fn nilAmountIsAnEmptyField() {
    assert_eq!(csv_value::amount_opt(None), "");
}

#[test]
fn decimalRatesRenderPlainly() {
    assert_eq!(csv_value::decimal(decimal_math::foundation_decimal("92.3456").unwrap()), "92.3456");
}

#[test]
fn calendarDayIsPlainISO() {
    assert_eq!(csv_value::day(DateOnly::new(2026, 9, 17)), "2026-09-17");
}

#[test]
fn calendarMonthIsPlainISO() {
    assert_eq!(csv_value::month(MonthKey::new(2026, 9)), "2026-09");
}

#[test]
fn instantIsISOWithUTCAndSecondsPrecision() {
    // 2026-09-17 14:03:00 UTC.
    assert_eq!(csv_value::instant(Instant::from_seconds(1_789_653_780)), "2026-09-17T14:03:00Z");
}

#[test]
fn instantIsAlwaysRenderedInUTCRegardlessOfTheLocalTimeZone() {
    // Noon Moscow time (UTC+3) is 09:00 UTC.
    let noon_moscow = core_kit::CalendarContext::moscow().moment(DateOnly::new(2026, 9, 17), 12, 0);
    assert_eq!(csv_value::instant(noon_moscow), "2026-09-17T09:00:00Z");
}

/// What `instant` writes is read back to the very second; nothing else is.
#[test]
fn anInstantReadsBackWhatWasWritten() {
    let instant = Instant::from_seconds(1_789_680_600);
    assert_eq!(csv_value::read_instant(&csv_value::instant(instant)), Some(instant));
    assert_eq!(csv_value::read_instant("2026-09-17T21:30:00Z"), Some(instant));
    for text in ["", "2026-09-17", "2026-09-17T21:30:00", "2026-13-17T21:30:00Z", "x026-09-17T21:30:00Z"] {
        assert_eq!(csv_value::read_instant(text), None, "{text}");
    }
}

#[test]
fn booleansAreWordsNotDigits() {
    assert_eq!(csv_value::bool(true), "true");
    assert_eq!(csv_value::bool(false), "false");
}

#[test]
fn absentValuesAreEmptyStringsNotNull() {
    assert_eq!(csv_value::day_opt(None), "");
    assert_eq!(csv_value::text(None), "");
    assert_eq!(csv_value::uuid(None::<Uuid>), "");
    assert_eq!(csv_value::int(None), "");
    assert_eq!(csv_value::EMPTY, "");
}

#[test]
fn joiningAliasesUsesNewlinesLikeTheSchema() {
    assert_eq!(csv_value::joining(&["a".into(), "b".into()]), "a\nb");
    assert_eq!(csv_value::joining(&[]), "");
}

/// Amounts and rates stay exact decimals, never floating point, all the way to the CSV text.
#[test]
fn fractionalAmountsStayExactDecimalText() {
    let amount = AmountE4::from_decimal(decimal_math::foundation_decimal("0.1").unwrap()).unwrap();
    assert_eq!(csv_value::amount(amount), "0.1");
}
