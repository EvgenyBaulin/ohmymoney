//! Корпус вопросов: разбор.
#![allow(non_snake_case)]

mod common;

use common::question_corpus::{Expected, corpus};
use core_kit::kit::relative_period::RelativePeriod;
use core_kit::{DateOnly, MonthKey};
use core_parse::questions::{ParsedQuestion, QuestionFailure, QuestionParser, QuestionTerm, ResolvedQuestion};

fn today() -> DateOnly {
    DateOnly::new(2026, 10, 22)
}

fn render(term: &QuestionTerm) -> String {
    format!("{}:{}", term.hint.raw_value().to_lowercase(), term.text)
}

fn parsed(text: &str, today: DateOnly) -> ParsedQuestion {
    QuestionParser::parse(text, today).unwrap_or_else(|failure| panic!("«{text}»: {failure:?}"))
}

#[test]
fn theCorpusIsBigEnough() {
    let all = corpus();
    assert!(all.len() >= 100);
    assert!(all.iter().any(|e| e.text.contains("how")));
    assert!(all.iter().any(|e| e.text.contains("сколько")));
}

#[test]
fn everyPhraseReadsAsExpected() {
    let mut wrong = Vec::new();
    for expected in corpus() {
        match QuestionParser::parse(&expected.text, today()) {
            Err(failure) => wrong.push(format!("«{}» не понят: {failure:?}", expected.text)),
            Ok(parsed) => {
                let got = Expected {
                    text: expected.text.clone(),
                    intent: parsed.intent,
                    terms: parsed.terms.iter().map(render).collect(),
                    period: parsed.period.token(),
                    compare: parsed.compare_period.map(|p| p.token()),
                    defaulted: parsed.period_was_defaulted,
                    measure: parsed.measure,
                };
                let same = got.intent == expected.intent
                    && got.terms == expected.terms
                    && got.period == expected.period
                    && got.compare == expected.compare
                    && got.defaulted == expected.defaulted
                    && got.measure == expected.measure;
                if !same {
                    wrong.push(format!(
                        "«{}»: ждали {:?} {:?} {} {:?} по умолчанию={}, прочли {:?} {:?} {} {:?} по умолчанию={}",
                        expected.text,
                        expected.intent,
                        expected.terms,
                        expected.period,
                        expected.compare,
                        expected.defaulted,
                        got.intent,
                        got.terms,
                        got.period,
                        got.compare,
                        got.defaulted
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn nothingToRead() {
    for text in ["", "   ", "???", "?", "...", "—"] {
        assert_eq!(QuestionParser::parse(text, today()), Err(QuestionFailure::Empty), "«{text}»");
    }
}

#[test]
fn wordsWithoutAnythingToAskAreNotUnderstood() {
    for text in ["в", "и на", "а", "how did", "the"] {
        assert_eq!(QuestionParser::parse(text, today()), Err(QuestionFailure::NotUnderstood), "«{text}»");
    }
}

#[test]
fn caseAndYoDoNotMatter() {
    assert_eq!(
        QuestionParser::parse("сколько в пятерочке", today()),
        QuestionParser::parse("СКОЛЬКО В ПЯТЁРОЧКЕ?", today())
    );
}

#[test]
fn aMonthWithoutAYearIsTheLatestThatBegan() {
    let early = DateOnly::new(2026, 1, 5);
    assert_eq!(parsed("сколько в декабре", early).period, RelativePeriod::Month(MonthKey::new(2025, 12)));
    assert_eq!(parsed("сколько в январе", early).period, RelativePeriod::Month(MonthKey::new(2026, 1)));
    assert_eq!(parsed("сколько в феврале", early).period, RelativePeriod::Month(MonthKey::new(2025, 2)));
}

#[test]
fn aQuestionWithoutAPeriodOffersTheOthers() {
    let question = parsed("сколько на такси", today());
    assert!(question.period_was_defaulted);
    assert_eq!(question.period, RelativePeriod::ThisMonth);
    let resolved = ResolvedQuestion { parsed: question, terms: Vec::new() };
    assert_eq!(
        resolved.period_links(),
        vec![RelativePeriod::LastMonth, RelativePeriod::LastYear, RelativePeriod::LastDays(30)]
    );
    assert!(
        ResolvedQuestion { parsed: parsed("сколько в сентябре", today()), terms: Vec::new() }.period_links().is_empty()
    );
    assert!(resolved.with_period(RelativePeriod::LastMonth).period_links().is_empty());
}

#[test]
fn looksLikeAQuestion() {
    assert!(QuestionParser::looks_like_question("? такси сентябрь"));
    assert!(QuestionParser::looks_like_question("сколько кофе 250"));
    assert!(QuestionParser::looks_like_question("how much on taxi"));
    assert!(!QuestionParser::looks_like_question("кофе 250"));
    assert!(!QuestionParser::looks_like_question(""));
}
