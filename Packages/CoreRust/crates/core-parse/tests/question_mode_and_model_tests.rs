//! Вопросы: режим строки, запасной ответ, модель.
#![allow(non_snake_case)]

use std::collections::HashSet;
use std::sync::LazyLock;

use core_kit::kit::name_key::NameKey;
use core_kit::kit::relative_period::RelativePeriod;
use core_kit::kit::{character, text};
use core_kit::model::CategoryKind;
use core_kit::{DateOnly, MonthKey, Uuid};
use core_parse::questions::*;

fn today() -> DateOnly {
    DateOnly::new(2026, 10, 22)
}

struct Ids {
    taxi: Uuid,
    transport: Uuid,
    five_shop: Uuid,
}

static IDS: LazyLock<Ids> =
    LazyLock::new(|| Ids { taxi: Uuid::new_v4(), transport: Uuid::new_v4(), five_shop: Uuid::new_v4() });

fn category(id: Uuid, name: &str, parent_id: Option<Uuid>, kind: CategoryKind) -> QuestionName {
    QuestionName { parent_id, kind: Some(kind), ..QuestionName::new(id, name) }
}

/// The catalog of the resolver tests, with the ids these tests look at.
fn catalog() -> QuestionCatalog {
    use CategoryKind::{Expense, Income};
    let food = Uuid::new_v4();
    QuestionCatalog {
        categories: vec![
            category(food, "Еда", None, Expense),
            category(Uuid::new_v4(), "Продукты", Some(food), Expense),
            category(IDS.transport, "Транспорт", None, Expense),
            category(IDS.taxi, "Такси", Some(IDS.transport), Expense),
            category(Uuid::new_v4(), "Кафе", None, Expense),
            category(Uuid::new_v4(), "Кофе", None, Expense),
            category(Uuid::new_v4(), "Кофе и чай", None, Expense),
            category(Uuid::new_v4(), "Кофейня", None, Expense),
            category(Uuid::new_v4(), "Зарплата", None, Income),
            category(Uuid::new_v4(), "Подарки", None, Expense),
            category(Uuid::new_v4(), "Подарки", None, Income),
        ],
        places: vec![QuestionName::new(IDS.five_shop, "Пятёрочка"), QuestionName::new(Uuid::new_v4(), "Starbucks")],
        people: vec![QuestionName::new(Uuid::new_v4(), "Маша")],
        payment_methods: vec![QuestionName::new(Uuid::new_v4(), "Сбер")],
        ..QuestionCatalog::default()
    }
}

fn term(name: &str, kind: &str) -> ModelQueryTerm {
    ModelQueryTerm { name: name.into(), kind: kind.into() }
}

fn validate(output: &ModelQueryOutput) -> Result<ResolvedQuestion, ModelQueryRejection> {
    ModelQueryValidator::validate(output, &catalog(), today())
}

#[test]
fn aQuestionIsNeverRecorded() {
    assert_eq!(QuestionLineGuard::action(EntryLineMode::Question), EntryLineAction::AskQuestion);
    for written in ["сколько кофе 250", "кофе 250", "? кофе 250", "250", "", "+ 5000 зарплата"]
    {
        assert_eq!(QuestionLineGuard::action(EntryLineMode::Question), EntryLineAction::AskQuestion, "«{written}»");
    }
}

#[test]
fn aQuestionLikeLineInTheEntryModeStaysAnEntry() {
    assert_eq!(QuestionLineGuard::action(EntryLineMode::Entry), EntryLineAction::RecordEntry);
    assert!(QuestionLineGuard::offers_question_mode("сколько кофе 250", EntryLineMode::Entry));
    assert!(!QuestionLineGuard::offers_question_mode("кофе 250", EntryLineMode::Entry));
    assert!(!QuestionLineGuard::offers_question_mode("сколько кофе", EntryLineMode::Question));
}

#[test]
fn theModeIsAWord() {
    assert_eq!(serde_json::to_string(&EntryLineMode::Question).unwrap(), "\"question\"");
}

#[test]
fn theLanguageOfAQuestion() {
    assert_eq!(QuestionLanguage::detect("сколько на такси"), QuestionLanguage::Russian);
    assert_eq!(QuestionLanguage::detect("how much on taxi"), QuestionLanguage::English);
    assert_eq!(QuestionLanguage::detect("12345 ???"), QuestionLanguage::Other);
    assert_eq!(QuestionLanguage::detect("how much на такси за месяц"), QuestionLanguage::Russian);
}

#[test]
fn whenTheModelMayBeAsked() {
    let english = "which month was the most expensive";
    assert!(QuestionModelPolicy::should_ask_model(
        english,
        QuestionFailure::NotUnderstood,
        QuestionModelAvailability::Available
    ));
    assert!(!QuestionModelPolicy::should_ask_model(
        "какой месяц был самым дорогим",
        QuestionFailure::NotUnderstood,
        QuestionModelAvailability::Available
    ));
    for &availability in QuestionModelAvailability::ALL {
        if availability != QuestionModelAvailability::Available {
            assert!(!QuestionModelPolicy::should_ask_model(english, QuestionFailure::NotUnderstood, availability));
        }
    }
    assert!(!QuestionModelPolicy::should_ask_model(
        english,
        QuestionFailure::Empty,
        QuestionModelAvailability::Available
    ));
}

#[test]
fn theFallbackSaysWhatToTry() {
    use QuestionModelAvailability::*;
    let hint = |failure, availability| QuestionFallback::make(failure, availability).hint_key;
    let off = QuestionFallback::make(QuestionFailure::NotUnderstood, NotEnabled);
    assert_eq!(off.message_key, "question.fallback.notUnderstood");
    assert_eq!(off.hint_key.as_deref(), Some("question.hint.enableAppleIntelligence"));
    assert_eq!(off.example_keys.len(), 3);
    assert_eq!(hint(QuestionFailure::NotUnderstood, Available), None);
    assert_eq!(
        hint(QuestionFailure::NotUnderstood, DeviceNotEligible).as_deref(),
        Some("question.hint.deviceNotEligible")
    );
    assert_eq!(hint(QuestionFailure::NotUnderstood, NotReady).as_deref(), Some("question.hint.modelNotReady"));
    assert_eq!(hint(QuestionFailure::NotUnderstood, Unsupported).as_deref(), Some("question.hint.modelUnsupported"));
    assert_eq!(hint(QuestionFailure::Empty, NotEnabled), None);
    assert_eq!(QuestionFallback::make(QuestionFailure::Empty, NotEnabled).message_key, "question.fallback.empty");
}

#[test]
fn theModelSeesNamesOnly() {
    let question = "which category was the most expensive";
    let input = ModelQueryInput::new(question, &catalog(), today());
    assert!(input.categories.contains(&"Такси".to_string()));
    assert!(input.places.contains(&"Пятёрочка".to_string()));
    assert_eq!(input.people, ["Маша"]);
    assert_eq!(input.payment_methods, ["Сбер"]);
    let mut prompt = input.prompt();
    assert!(prompt.contains(question));
    prompt = prompt.replace(question, "").replace(&today().iso(), "");
    assert!(!text::characters(&prompt).iter().any(|c| character::is_number(c)), "в запросе остались цифры");
    assert!(prompt.contains("never compute amounts"));
}

#[test]
fn theNamesAreBounded() {
    let mut many =
        vec![QuestionName::new(Uuid::new_v4(), &"я".repeat(200)), QuestionName::new(Uuid::new_v4(), "Две\nстроки")];
    many.extend((0..400).map(|n| QuestionName::new(Uuid::new_v4(), &format!("Категория {n}"))));
    many.push(QuestionName::new(Uuid::new_v4(), "категория 0"));
    let input = ModelQueryInput::new("q", &QuestionCatalog { categories: many, ..QuestionCatalog::default() }, today());
    assert_eq!(input.categories.len(), ModelQueryInput::NAME_LIMIT);
    assert!(input.categories.iter().all(|c| text::count(c) <= ModelQueryInput::NAME_LENGTH));
    let folded: HashSet<String> = input.categories.iter().map(|c| NameKey::fold(c)).collect();
    assert_eq!(folded.len(), input.categories.len());
    let short = ModelQueryInput::new(
        "q",
        &QuestionCatalog {
            categories: vec![QuestionName::new(Uuid::new_v4(), "Две\nстроки")],
            ..QuestionCatalog::default()
        },
        today(),
    );
    assert_eq!(short.categories, ["Две строки"]);
}

#[test]
fn aGoodReplyBecomesAQuestion() {
    let output = ModelQueryOutput {
        measure: Some("spending".into()),
        terms: Some(vec![term("Такси", "category"), term("Пятёрочка", "place")]),
        period: Some("month:2026-09".into()),
        ..ModelQueryOutput::new("how_much")
    };
    let question = validate(&output).expect("a question");
    assert_eq!(question.intent(), QuestionIntent::HowMuch);
    assert_eq!(question.period(), RelativePeriod::Month(MonthKey::new(2026, 9)));
    assert!(!question.parsed.period_was_defaulted);
    let chosen: Vec<QuestionSubject> = question.terms.iter().map(|t| t.chosen.clone()).collect();
    assert_eq!(
        chosen,
        vec![
            QuestionSubject::Subcategory { id: IDS.taxi, name: "Такси".into(), parent_id: IDS.transport },
            QuestionSubject::Place { id: IDS.five_shop, name: "Пятёрочка".into() },
        ]
    );
}

#[test]
fn aMadeUpNameIsRejected() {
    for kind in ["category", "place", "person", "event", "payment_method"] {
        let output = ModelQueryOutput {
            terms: Some(vec![term("Несуществующая", kind)]),
            ..ModelQueryOutput::new("how_much")
        };
        assert_eq!(validate(&output), Err(ModelQueryRejection::UnknownName("Несуществующая".into())), "{kind}");
    }
    let close = ModelQueryOutput {
        terms: Some(vec![term("Такси бизнес", "category")]),
        ..ModelQueryOutput::new("how_much")
    };
    assert_eq!(validate(&close), Err(ModelQueryRejection::UnknownName("Такси бизнес".into())));
    let wrong_kind =
        ModelQueryOutput { terms: Some(vec![term("Маша", "category")]), ..ModelQueryOutput::new("how_much") };
    assert_eq!(validate(&wrong_kind), Err(ModelQueryRejection::UnknownName("Маша".into())));
}

#[test]
fn caseAndFreeText() {
    let output = ModelQueryOutput {
        terms: Some(vec![term("ТАКСИ", "category"), term("самокат", "text")]),
        ..ModelQueryOutput::new("how_much")
    };
    let question = validate(&output).expect("a question");
    assert_eq!(question.terms.len(), 2);
    assert_eq!(question.terms[1].chosen, QuestionSubject::Text("самокат".into()));
}

#[test]
fn unknownThingsAreRejected() {
    let bad = [
        ModelQueryOutput::new("delete_everything"),
        ModelQueryOutput::new("unknown"),
        ModelQueryOutput { period: Some("next_century".into()), ..ModelQueryOutput::new("how_much") },
        ModelQueryOutput {
            period: Some("this_year".into()),
            compare_period: Some("someday".into()),
            ..ModelQueryOutput::new("compare")
        },
        ModelQueryOutput { terms: Some(vec![term("Такси", "amount")]), ..ModelQueryOutput::new("how_much") },
    ];
    for output in &bad {
        assert!(validate(output).is_err(), "принят ответ: {output:?}");
    }
}

#[test]
fn compareDefaults() {
    let first =
        validate(&ModelQueryOutput { period: Some("this_year".into()), ..ModelQueryOutput::new("compare") }).unwrap();
    assert_eq!(first.compare_period(), Some(RelativePeriod::Year(2025)));
    let second = validate(&ModelQueryOutput::new("compare")).unwrap();
    assert_eq!(second.period(), RelativePeriod::ThisMonth);
    assert_eq!(second.compare_period(), Some(RelativePeriod::Month(MonthKey::new(2026, 9))));
    assert!(second.parsed.period_was_defaulted);
    let third =
        validate(&ModelQueryOutput { compare_period: Some("last_year".into()), ..ModelQueryOutput::new("compare") })
            .unwrap();
    assert_eq!(third.period(), RelativePeriod::ThisYear);
    assert_eq!(third.compare_period(), Some(RelativePeriod::LastYear));
}

#[test]
fn theReplyIsReadFromAFencedText() {
    let reply = "Sure! Here is the query:\n```json\n{\"intent\": \"what_grew\", \"measure\": \"spending\", \"period\": \"last_month\", \"terms\": []}\n```\nHope this helps.";
    let output = ModelQueryOutput::decode(reply).expect("a reply");
    assert_eq!(output.intent, "what_grew");
    assert_eq!(output.period.as_deref(), Some("last_month"));
    let compare = ModelQueryOutput::decode(r#"{"intent":"compare","period":"this_year","compare_period":"last_year"}"#)
        .expect("a reply");
    assert_eq!(compare.compare_period.as_deref(), Some("last_year"));
    assert_eq!(ModelQueryOutput::decode("no json here"), None);
    assert_eq!(ModelQueryOutput::decode("{broken"), None);
}

#[test]
fn periodTokensRoundTrip() {
    use RelativePeriod::*;
    let periods = [
        Today,
        Yesterday,
        ThisWeek,
        LastWeek,
        ThisMonth,
        LastMonth,
        ThisQuarter,
        LastQuarter,
        ThisYear,
        LastYear,
        LastDays(30),
        LastMonths(12),
        Month(MonthKey::new(2026, 9)),
        Quarter { year: 2026, number: 3 },
        Year(2025),
        Range(DateOnly::new(2026, 9, 1), DateOnly::new(2026, 9, 15)),
    ];
    for period in periods {
        assert_eq!(RelativePeriod::from_token(&period.token()), Some(period), "{}", period.token());
        let data = serde_json::to_string(&period).unwrap();
        assert_eq!(serde_json::from_str::<RelativePeriod>(&data).unwrap(), period);
    }
    for bad in
        ["", "tomorrow", "month:2026-13", "last_days:0", "year:99", "range:2026-09-15..2026-09-01", "quarter:2026-Q5"]
    {
        assert_eq!(RelativePeriod::from_token(bad), None, "{bad}");
    }
}
