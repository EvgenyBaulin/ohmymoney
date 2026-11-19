//! The shared vectors of CoreParse (`Fixtures/vectors/CoreParse/*.json`, written by the Swift
//! core): the entry line on every language with an empty vocabulary, a fixed today and UTC, and
//! the question-term resolver with its synthetic catalogue — byte for byte.
#![allow(non_snake_case)]

#[path = "../../../shared-tests/vectors.rs"]
mod vectors;

use core_kit::Uuid;
use core_kit::kit::decimal_math;
use core_kit::model::CategoryKind;
use core_kit::model::{AmountProblem, DateProblem, ParserVocabulary};
use core_kit::{CalendarContext, DateOnly};
use core_parse::InputLineParser;
use core_parse::questions::{
    QuestionCatalog, QuestionMeasure, QuestionName, QuestionResolver, QuestionSubject, QuestionTerm,
};
use serde_json::{Value, json};

fn text<'a>(input: &'a Value, key: &str) -> Result<&'a str, String> {
    input[key].as_str().ok_or_else(|| format!("input has no text «{key}»"))
}

fn nullable(value: Option<String>) -> Value {
    value.map(Value::String).unwrap_or(Value::Null)
}

fn input_lines(input: &Value) -> Result<Value, String> {
    let language = text(input, "language")?;
    let line = text(input, "text")?;
    let today = DateOnly::from_iso(text(input, "today")?).ok_or("no today")?;
    if text(input, "timeZone")? != "UTC" || input["vocabulary"] != json!({}) {
        return Err("only UTC and an empty vocabulary are read".into());
    }
    let parser = InputLineParser::new(
        ParserVocabulary::empty(),
        CalendarContext::utc(),
        core_kit::kit::currency_catalog::CurrencyCatalog::empty(),
        language,
    );
    let parsed = parser.parse(line, today, None);
    let amount_problem = parsed.amount_problem.map(|p| match p {
        AmountProblem::DivisionByZero => "divisionByZero",
        AmountProblem::TooLarge => "tooLarge",
        AmountProblem::Negative => "negative",
        AmountProblem::Malformed => "malformed",
    });
    let date_problem = match &parsed.date_problem {
        Some(DateProblem::NoSuchDate { written }) => json!({ "kind": "noSuchDate", "written": written }),
        Some(DateProblem::NotInYear { day, month, year }) => {
            json!({ "kind": "notInYear", "day": day, "month": month, "year": year })
        }
        None => Value::Null,
    };
    Ok(json!({
        "amount": nullable(parsed.amount.map(decimal_math::plain_description)),
        "amountCanonicalText": nullable(parsed.amount_canonical_text.clone()),
        "amountExpression": nullable(parsed.amount_expression.clone()),
        "amountProblem": nullable(amount_problem.map(String::from)),
        "currency": nullable(parsed.currency.as_ref().map(|c| c.code.clone())),
        "date": nullable(parsed.date.map(|d| d.iso())),
        "dateProblem": date_problem,
        "kind": parsed.kind.raw_value(),
        "note": parsed.note,
        "tokens": parsed.tokens.iter().map(|t| json!({ "role": t.role.raw_value(), "text": t.text })).collect::<Vec<_>>(),
    }))
}

fn categories(input: &Value) -> Result<Value, String> {
    let written = text(input, "text")?;
    if text(input, "measure")? != "spending" {
        return Err("only spending is read".into());
    }
    let mut catalog = QuestionCatalog::default();
    for category in input["categories"].as_array().ok_or("no categories")? {
        let id = Uuid::parse(text(category, "id")?).ok_or("no id")?;
        let kind = CategoryKind::from_raw_value(text(category, "kind")?).ok_or("no kind")?;
        catalog.categories.push(QuestionName { kind: Some(kind), ..QuestionName::new(id, text(category, "name")?) });
    }
    let resolved = QuestionResolver::resolve_term(&QuestionTerm::about(written), QuestionMeasure::Spending, &catalog);
    Ok(match resolved.chosen {
        QuestionSubject::Category { id, name } => json!({ "id": id.uuid_string(), "kind": "category", "name": name }),
        _ => json!({ "kind": "unresolved" }),
    })
}

const HANDLERS: &[(&str, vectors::Handler)] = &[("categories", categories), ("input-lines", input_lines)];

#[test]
fn coreParseVectorsComeOutTheSame() {
    let folder = vectors::folder(env!("CARGO_MANIFEST_DIR"), "CoreParse");
    match vectors::check_folder(folder, HANDLERS) {
        Ok(checked) => println!("CoreParse vectors: {checked} topics, byte for byte"),
        Err(problem) => panic!("vectors:\n{problem}"),
    }
}

#[test]
fn theWriterIsTheOneOfTheSwiftSide() {
    let mut out = String::new();
    vectors::apple_pretty(&json!({ "b": [1, "a/b", "é\u{00A0}\n\"\u{1}"], "a": {}, "c": [] }), 0, &mut out);
    assert_eq!(
        out,
        "{\n  \"a\" : {\n\n  },\n  \"b\" : [\n    1,\n    \"a/b\",\n    \"é\u{00A0}\\n\\\"\\u0001\"\n  ],\n  \"c\" : [\n\n  ]\n}"
    );
    assert_eq!(vectors::difference(b"ab", b"ab"), None);
}
