//! A reconciliation's breakdown is one JSON text.
#![allow(non_snake_case)]

use core_csv::reconciliation_breakdown::{amounts, json};
use core_kit::kit::decimal_math;
use core_kit::model::ReconciliationAmount;
use core_kit::{AmountE4, CurrencyCode};

#[test]
fn noBreakdownIsNoText() {
    assert_eq!(json(&[]), None);
    assert!(amounts(None).is_empty());
    assert!(amounts(Some("")).is_empty());
}

/// Keys sorted, amounts in stored units, the rate a string with a dot: one breakdown, one text,
/// whatever the machine's language.
#[test]
fn theTextIsFixed() {
    let lines = [ReconciliationAmount {
        currency: CurrencyCode::new("thb"),
        amount_e4: AmountE4::new(12_345),
        rub_per_unit: decimal_math::foundation_decimal("2.456789"),
        rub_e4: AmountE4::new(3_033),
    }];
    assert_eq!(
        json(&lines).as_deref(),
        Some(r#"[{"amount_e4":12345,"currency":"THB","rub_e4":3033,"rub_per_unit":"2.456789"}]"#)
    );
}

#[test]
fn aTextThatIsNotABreakdownReadsAsNone() {
    assert!(amounts(Some("not json")).is_empty());
    assert!(amounts(Some(r#"{"currency":"USD"}"#)).is_empty());
    assert!(amounts(Some(r#"[{"currency":"USD"}]"#)).is_empty());
}

/// A line written without the rate — by hand, or by another implementation that leaves `null`
/// out — reads as rubles-style: no rate.
#[test]
fn aMissingRateReadsAsNoRate() {
    assert_eq!(
        amounts(Some(r#"[{"amount_e4":10000,"currency":"RUB","rub_e4":10000}]"#)),
        vec![ReconciliationAmount {
            currency: CurrencyCode::new("RUB"),
            amount_e4: AmountE4::new(10_000),
            rub_per_unit: None,
            rub_e4: AmountE4::new(10_000),
        }]
    );
}

#[test]
fn largeAmountsAndLongRatesSurviveExactly() {
    let lines = vec![ReconciliationAmount {
        currency: CurrencyCode::new("EUR"),
        amount_e4: AmountE4::new(9_007_199_254_740_993),
        rub_per_unit: decimal_math::foundation_decimal("93.123456789012345678"),
        rub_e4: AmountE4::new(-9_007_199_254_740_993),
    }];
    let text = json(&lines);
    assert!(text.as_deref().unwrap().contains("9007199254740993"));
    assert_eq!(amounts(text.as_deref()), lines);
}
