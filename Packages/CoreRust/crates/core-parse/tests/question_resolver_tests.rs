//! Вопросы: что значит слово.
#![allow(non_snake_case)]

use std::sync::LazyLock;

use core_kit::Uuid;
use core_kit::model::CategoryKind;
use core_parse::questions::{
    ParsedQuestion, QuestionCatalog, QuestionIntent, QuestionMeasure, QuestionName, QuestionResolver, QuestionSubject,
    QuestionTerm, QuestionTermHint, ResolvedTerm,
};

struct Ids {
    food: Uuid,
    groceries: Uuid,
    transport: Uuid,
    taxi: Uuid,
    cafe: Uuid,
    coffee: Uuid,
    coffee_and_tea: Uuid,
    coffee_shop: Uuid,
    salary: Uuid,
    gifts_out: Uuid,
    gifts_in: Uuid,
    five_shop: Uuid,
    starbucks: Uuid,
    masha: Uuid,
    sber: Uuid,
}

static IDS: LazyLock<Ids> = LazyLock::new(|| Ids {
    food: Uuid::new_v4(),
    groceries: Uuid::new_v4(),
    transport: Uuid::new_v4(),
    taxi: Uuid::new_v4(),
    cafe: Uuid::new_v4(),
    coffee: Uuid::new_v4(),
    coffee_and_tea: Uuid::new_v4(),
    coffee_shop: Uuid::new_v4(),
    salary: Uuid::new_v4(),
    gifts_out: Uuid::new_v4(),
    gifts_in: Uuid::new_v4(),
    five_shop: Uuid::new_v4(),
    starbucks: Uuid::new_v4(),
    masha: Uuid::new_v4(),
    sber: Uuid::new_v4(),
});

fn category(id: Uuid, name: &str, parent_id: Option<Uuid>, kind: CategoryKind) -> QuestionName {
    QuestionName { parent_id, kind: Some(kind), ..QuestionName::new(id, name) }
}

fn catalog() -> QuestionCatalog {
    let ids = &*IDS;
    use CategoryKind::{Expense, Income};
    QuestionCatalog {
        categories: vec![
            category(ids.food, "Еда", None, Expense),
            category(ids.groceries, "Продукты", Some(ids.food), Expense),
            category(ids.transport, "Транспорт", None, Expense),
            category(ids.taxi, "Такси", Some(ids.transport), Expense),
            category(ids.cafe, "Кафе", None, Expense),
            category(ids.coffee, "Кофе", None, Expense),
            category(ids.coffee_and_tea, "Кофе и чай", None, Expense),
            category(ids.coffee_shop, "Кофейня", None, Expense),
            category(ids.salary, "Зарплата", None, Income),
            category(ids.gifts_out, "Подарки", None, Expense),
            category(ids.gifts_in, "Подарки", None, Income),
        ],
        places: vec![QuestionName::new(ids.five_shop, "Пятёрочка"), QuestionName::new(ids.starbucks, "Starbucks")],
        people: vec![QuestionName::new(ids.masha, "Маша")],
        payment_methods: vec![QuestionName::new(ids.sber, "Сбер")],
        ..QuestionCatalog::default()
    }
}

fn resolve_with(
    text: &str,
    hint: QuestionTermHint,
    measure: QuestionMeasure,
    catalog: &QuestionCatalog,
) -> ResolvedTerm {
    QuestionResolver::resolve_term(&QuestionTerm::new(text, hint), measure, catalog)
}

fn resolve(text: &str) -> ResolvedTerm {
    resolve_with(text, QuestionTermHint::About, QuestionMeasure::Spending, &catalog())
}

fn top(id: Uuid, name: &str) -> QuestionSubject {
    QuestionSubject::Category { id, name: name.into() }
}

fn text(written: &str) -> QuestionSubject {
    QuestionSubject::Text(written.into())
}

#[test]
fn aSubcategoryKnowsItsParent() {
    let term = resolve("такси");
    assert_eq!(
        term.chosen,
        QuestionSubject::Subcategory { id: IDS.taxi, name: "Такси".into(), parent_id: IDS.transport }
    );
    assert_eq!(term.alternatives.last(), Some(&text("такси")));
}

#[test]
fn aTopCategory() {
    assert_eq!(resolve("кафе").chosen, top(IDS.cafe, "Кафе"));
}

#[test]
fn caseDoesNotMatter() {
    let place = resolve_with("пятерочке", QuestionTermHint::At, QuestionMeasure::Spending, &catalog());
    assert_eq!(place.chosen, QuestionSubject::Place { id: IDS.five_shop, name: "Пятёрочка".into() });
    assert_eq!(
        resolve("продуктах").chosen,
        QuestionSubject::Subcategory { id: IDS.groceries, name: "Продукты".into(), parent_id: IDS.food }
    );
    assert_eq!(resolve("еде").chosen, top(IDS.food, "Еда"));
}

#[test]
fn aWholeNameBeatsAPartOfALongerOne() {
    assert_eq!(resolve("кофе").chosen, top(IDS.coffee, "Кофе"));
    assert_eq!(resolve("кофе чай").chosen, top(IDS.coffee_and_tea, "Кофе и чай"));
    let without = QuestionCatalog {
        categories: vec![QuestionName::new(IDS.coffee_and_tea, "Кофе и чай")],
        ..Default::default()
    };
    assert_eq!(
        resolve_with("кофе", QuestionTermHint::About, QuestionMeasure::Spending, &without).chosen,
        top(IDS.coffee_and_tea, "Кофе и чай")
    );
}

#[test]
fn aWordIsNotItsRelative() {
    let only = QuestionCatalog {
        categories: vec![QuestionName::new(IDS.coffee_shop, "Кофейня")],
        ..Default::default()
    };
    assert_eq!(resolve_with("кофе", QuestionTermHint::About, QuestionMeasure::Spending, &only).chosen, text("кофе"));
}

#[test]
fn anUnknownWordIsText() {
    let term = resolve("самокат");
    assert_eq!(term.chosen, text("самокат"));
    assert!(term.alternatives.is_empty());
}

#[test]
fn forWhomIsAPerson() {
    let catalog = catalog();
    assert_eq!(
        resolve_with("маши", QuestionTermHint::ForWhom, QuestionMeasure::Spending, &catalog).chosen,
        QuestionSubject::Person { id: IDS.masha, name: "Маша".into() }
    );
    assert_eq!(
        resolve_with("кафе", QuestionTermHint::ForWhom, QuestionMeasure::Spending, &catalog).chosen,
        text("кафе")
    );
}

#[test]
fn atPrefersPlaces() {
    let both = QuestionCatalog {
        categories: vec![category(IDS.cafe, "Старбакс", None, CategoryKind::Expense)],
        places: vec![QuestionName::new(IDS.starbucks, "Старбакс")],
        ..Default::default()
    };
    assert_eq!(
        resolve_with("старбакс", QuestionTermHint::At, QuestionMeasure::Spending, &both).chosen,
        QuestionSubject::Place { id: IDS.starbucks, name: "Старбакс".into() }
    );
    assert_eq!(
        resolve_with("старбакс", QuestionTermHint::About, QuestionMeasure::Spending, &both).chosen,
        top(IDS.cafe, "Старбакс")
    );
    assert_eq!(
        resolve_with("сбер", QuestionTermHint::At, QuestionMeasure::Spending, &catalog()).chosen,
        QuestionSubject::PaymentMethod { id: IDS.sber, name: "Сбер".into() }
    );
}

#[test]
fn theMeasurePicksTheKindOfCategory() {
    let catalog = catalog();
    assert_eq!(
        resolve_with("подарки", QuestionTermHint::About, QuestionMeasure::Income, &catalog).chosen,
        top(IDS.gifts_in, "Подарки")
    );
    assert_eq!(
        resolve_with("подарки", QuestionTermHint::About, QuestionMeasure::Spending, &catalog).chosen,
        top(IDS.gifts_out, "Подарки")
    );
}

#[test]
fn theChoiceDoesNotDependOnTheOrder() {
    let twin = category(Uuid::new_v4(), "Подарки", None, CategoryKind::Expense);
    let mut forward = catalog();
    forward.categories.push(twin);
    let mut backward = forward.clone();
    backward.categories.reverse();
    assert_eq!(
        resolve_with("подарки", QuestionTermHint::About, QuestionMeasure::Spending, &forward).chosen,
        resolve_with("подарки", QuestionTermHint::About, QuestionMeasure::Spending, &backward).chosen
    );
}

#[test]
fn correctingSwapsTheReading() {
    let parsed = ParsedQuestion {
        terms: vec![QuestionTerm::about("такси")],
        ..ParsedQuestion::new(QuestionIntent::HowMuch)
    };
    let question = QuestionResolver::resolve(&parsed, &catalog());
    let was = question.terms[0].chosen.clone();
    let fixed = question.choosing(&text("такси"), 0);
    assert_eq!(fixed.terms[0].chosen, text("такси"));
    assert!(fixed.terms[0].alternatives.contains(&was));
    assert!(!fixed.terms[0].alternatives.contains(&text("такси")));
    assert_eq!(question.choosing(&text("x"), 5), question);
}

#[test]
fn emptyPhrases() {
    assert_eq!(resolve("").chosen, text(""));
    assert_eq!(resolve("   ").chosen, text("   "));
}

#[test]
fn wordMatching() {
    assert!(QuestionResolver::words_match("аптеку", "аптека"));
    assert!(QuestionResolver::words_match("еде", "еда"));
    assert!(QuestionResolver::words_match("такси", "такси"));
    assert!(!QuestionResolver::words_match("кот", "кос"));
    assert!(!QuestionResolver::words_match("кофе", "кофейня"));
    assert!(!QuestionResolver::words_match("дом", "домашний"));
    assert!(!QuestionResolver::words_match("кафе", "кино"));
}
