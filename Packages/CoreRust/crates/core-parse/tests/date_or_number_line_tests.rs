//! A day or a number in the entry line.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::model::{DateProblem, ParsedRole};

struct Reading {
    line: &'static str,
    amount: Option<&'static str>,
    date: Option<&'static str>,
    note: &'static str,
    expression: Option<&'static str>,
}

fn r(line: &'static str, amount: Option<&'static str>) -> Reading {
    Reading { line, amount, date: None, note: "кофе", expression: None }
}

impl Reading {
    fn date(mut self, value: &'static str) -> Self {
        self.date = Some(value);
        self
    }
    fn note(mut self, value: &'static str) -> Self {
        self.note = value;
        self
    }
    fn expression(mut self, value: &'static str) -> Self {
        self.expression = Some(value);
        self
    }
    fn check(&self, with_expression: bool, with_problem: bool) {
        let result = parse(self.line);
        let line = self.line;
        assert_eq!(result.amount, self.amount.map(dec), "{line}");
        assert_eq!(result.date.map(|d| d.iso()).as_deref(), self.date, "{line}");
        assert_eq!(result.note, self.note, "{line}");
        if with_expression {
            assert_eq!(result.amount_expression.as_deref(), self.expression, "{line}");
        }
        if with_problem {
            assert_eq!(result.date_problem, None, "{line}");
        }
    }
}

#[test]
fn howAWordThatLooksLikeADayIsRead() {
    for reading in [
        r("кофе 1.09 250", Some("250")).date("2026-09-01"),
        r("кофе 250 12.09", Some("250")).date("2026-09-12"),
        r("кофе 5.05 300", Some("300")).date("2026-05-05"),
        r("кофе 28.02 250", Some("250")).date("2026-02-28"),
        r("10.10 2500", Some("2500")).date("2025-10-10").note(""),
        r("кофе 29.02 250", Some("250")),
        r("кофе 31.09 250", Some("250")),
        r("кофе 30.02 250", Some("250")),
        r("кофе 31.04 250", Some("250")),
        r("кофе 12.13 250", Some("12.13")).note("кофе 250"),
        r("кофе 12,09 250", Some("12.09")).note("кофе 250"),
        r("кофе 12.9 250", Some("12.9")).note("кофе 250"),
        r("кофе 12.09", Some("12.09")),
        r("кофе 10.10", Some("10.1")),
        r("кофе 12/09 250", Some("0.0013")).expression("12/09 250"),
        r("кофе 250/2 100", Some("0.119")).expression("250/2 100"),
        r("кофе 05 300", Some("5300")),
    ] {
        reading.check(true, false);
    }
}

#[test]
fn previewsOfDayShapedNumbers() {
    assert_eq!(parse("кофе 12,09 250").amount_to_preview().as_deref(), Some("12,09"));
    assert_eq!(parse("кофе 12/09 250").amount_to_preview().as_deref(), Some("12/09 250"));
    assert_eq!(parse("кофе 05 300").amount_to_preview().as_deref(), Some("05 300"));
    assert_eq!(parse("кофе 12.09").amount_to_preview(), None);
    assert_eq!(parse("кофе 12.13 250").amount_to_preview(), None);
}

#[test]
fn impossibleDaysAreRefusedWithTheReason() {
    let no_such = |written: &str| DateProblem::NoSuchDate { written: written.into() };
    let not_in_year = DateProblem::NotInYear { day: 29, month: 2, year: 2026 };
    for (line, problem, amount) in [
        ("кофе 31.09 250", no_such("31.09"), Some("250")),
        ("кофе 30.02 250", no_such("30.02"), Some("250")),
        ("кофе 31.04 250", no_such("31.04"), Some("250")),
        ("кофе 31.06 250", no_such("31.06"), Some("250")),
        ("кофе 250 31.11", no_such("31.11"), Some("250")),
        ("кофе 31.09.2026 250", no_such("31.09.2026"), Some("250")),
        ("кофе 2026-04-31 250", no_such("2026-04-31"), Some("250")),
        ("кофе 29.02 250", not_in_year.clone(), Some("250")),
        ("кофе 29.02.2026 250", not_in_year.clone(), Some("250")),
        ("кофе 2026-02-29 250", not_in_year.clone(), Some("250")),
        ("кофе 31.09.2026", no_such("31.09.2026"), None),
    ] {
        let result = parse(line);
        assert_eq!(result.date_problem, Some(problem), "{line}");
        assert_eq!(result.date, None, "{line}");
        assert_eq!(result.amount, amount.map(dec), "{line}");
        assert_eq!(result.note, "кофе", "{line}");
        assert!(!result.is_saveable(), "{line}");
        assert!(result.tokens.iter().any(|t| t.role == ParsedRole::Date), "{line}");
    }
}

#[test]
fn aCountBesideADayShapedNumberLeavesItTheAmount() {
    for reading in [
        r("круассаны 2 шт 3.10", Some("3.1")).note("круассаны 2 шт"),
        r("пиво 3 бутылки 5.10 EUR", Some("5.1")).note("пиво 3 бутылки"),
        r("подарок к 8 марта 12.03", Some("12.03")).note("подарок к 8 марта"),
        r("кофе 3 шт 250 12.09", Some("250")).date("2026-09-12").note("кофе 3 шт"),
        r("кофе 12.09 3 шт 250", Some("250")).date("2026-09-12").note("кофе 3 шт"),
    ] {
        reading.check(false, false);
    }
}

#[test]
fn numbersThatAreNoDayStayNumbers() {
    for line in ["кофе 12.13 250", "кофе 1.50 250", "кофе 0.09 250", "кофе 12,09 250", "кофе 31.09"]
    {
        let result = parse(line);
        assert_eq!(result.date_problem, None, "{line}");
        assert!(result.is_saveable(), "{line}");
    }
}

#[test]
fn aYearFarFromTodayMakesNoDate() {
    for reading in [
        r("ужин 2500-10-5", Some("2485")).note("ужин").expression("2500-10-5"),
        r("ужин 9999-12-31", Some("9956")).note("ужин").expression("9999-12-31"),
        r("кофе 250 2099-01-01", Some("250")).note("кофе 2099-01-01"),
        r("кофе 250 12.09.2500", Some("250")).note("кофе 12.09.2500"),
        r("кофе 250 12.09.2047", Some("250")).note("кофе 12.09.2047"),
        r("кофе 250 1946-12-31", Some("250")).note("кофе 1946-12-31"),
        r("кофе 250 31.09.2500", Some("250")).note("кофе 31.09.2500"),
        r("кофе 250 12.09.2046", Some("250")).date("2046-09-12"),
        r("кофе 250 1947-01-01", Some("250")).date("1947-01-01"),
        r("кофе 250 2026-10-05", Some("250")).date("2026-10-05"),
    ] {
        reading.check(true, true);
    }
}
