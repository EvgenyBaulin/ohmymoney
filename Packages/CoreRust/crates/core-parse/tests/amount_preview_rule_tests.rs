//! What a typed amount comes to, shown before Enter.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::AmountE4;
use core_kit::kit::number_text::NumberText;
use core_kit::model::{AmountProblem, ParsedInput, ParsedRole, ParsedToken};
use core_parse::ExpressionEvaluator;

fn line(written: &str) -> ParsedInput {
    ParsedInput {
        amount: Some(ExpressionEvaluator::evaluate(written).expect("an amount")),
        amount_expression: ExpressionEvaluator::is_formula(written).then(|| written.to_string()),
        amount_canonical_text: ExpressionEvaluator::canonical(written),
        tokens: vec![
            ParsedToken { role: ParsedRole::Note, text: "кофе".into() },
            ParsedToken { role: ParsedRole::Amount, text: written.into() },
        ],
        ..ParsedInput::default()
    }
}

const PREVIEWS: &[(&str, Option<&str>)] = &[
    ("250", None),
    ("1,500", None),
    ("1,234.50", None),
    ("0.5", None),
    ("12.09", None),
    ("2k", None),
    ("4,625", None),
    ("+500", None),
    ("0.500", None),
    ("0.500k", None),
    ("1.50k", None),
    ("1,500.500k", None),
    ("1500k", None),
    ("1,500k", Some("1,500k")),
    ("12,345\u{043A}", Some("12,345\u{043A}")),
    ("1500.500", Some("1500.500")),
    ("1500", Some("1500")),
    ("1500,5", Some("1500,5")),
    ("2,5k", Some("2,5k")),
    ("1 250", Some("1 250")),
    ("0,500", Some("0,500")),
    ("1.234,56", Some("1.234,56")),
    ("007", Some("007")),
    ("+50000", Some("+50000")),
    ("01.500", Some("01.500")),
    ("1500.500k", Some("1500.500k")),
    ("1.500", Some("1.500")),
    ("15.000", Some("15.000")),
    ("4.625", Some("4.625")),
    ("1.500k", Some("1.500k")),
    ("15.000\u{043A}", Some("15.000\u{043A}")),
    ("4.625\u{043A}", Some("4.625\u{043A}")),
    ("+1.500\u{043A}", Some("+1.500\u{043A}")),
    ("999.999K", Some("999.999K")),
    ("1.500\u{041A}", Some("1.500\u{041A}")),
    ("100+50", Some("100+50")),
    ("1,500+2.50", Some("1,500+2.50")),
    ("(1000+600)/2", Some("(1000+600)/2")),
];

#[test]
fn previewRule() {
    for (written, preview) in PREVIEWS {
        assert_eq!(line(written).amount_to_preview().as_deref(), *preview, "«{written}»");
    }
}

#[test]
fn previewRuleOnWholeLines() {
    for (written, preview) in PREVIEWS {
        let result = parse(&format!("обед {written}"));
        assert!(result.amount.is_some(), "«{written}»");
        assert_eq!(result.amount_to_preview().as_deref(), *preview, "«{written}»");
    }
}

#[test]
fn aPointOfThousandsWithAKIsShown() {
    for (line, amount) in
        [("обед 1.500к", "1500"), ("обед 15.000k", "15000"), ("обед 4.625к", "4625"), ("+1.500к зарплата", "1500")]
    {
        let result = parse(line);
        assert_eq!(result.amount, Some(dec(amount)), "«{line}»");
        assert!(result.amount_to_preview().is_some(), "«{line}»");
    }
}

#[test]
fn anAmountTheAppWroteNeedsNoPreview() {
    let mut state: u64 = 4_625;
    let mut shown = 0;
    for index in 0..10_000 {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let mut raw = 1.max(((state >> 1) as i64) % AmountE4::INPUT_LIMIT.raw);
        if index % 4 == 0 {
            raw = raw % 10_000_000 / 10 * 10;
        }
        raw = raw.max(1);
        let written = NumberText::amount_with(AmountE4::new(raw), true, "-", NumberText::style());
        let may_group_thousands = raw % 10 == 0 && (raw / 10) % 10 != 0 && (1..=999).contains(&(raw / 10_000));
        assert_eq!(line(&written).amount_to_preview().is_some(), may_group_thousands, "«{written}»");
        if index % 10 == 0 {
            let parsed = parse(&format!("кофе {written}"));
            assert_eq!(parsed.amount, Some(AmountE4::new(raw).decimal()), "«{written}»");
            assert_eq!(parsed.amount_to_preview().is_some(), may_group_thousands, "«{written}» in a line");
        }
        if may_group_thousands {
            shown += 1;
        }
    }
    assert!(shown > 100);
}

#[test]
fn noAmountNoPreview() {
    let empty = ParsedInput {
        amount_canonical_text: None,
        amount_problem: Some(AmountProblem::Malformed),
        tokens: vec![ParsedToken { role: ParsedRole::Note, text: "1,2.3".into() }],
        ..ParsedInput::default()
    };
    assert_eq!(empty.amount_to_preview(), None);
    assert!(!empty.is_saveable());
}
