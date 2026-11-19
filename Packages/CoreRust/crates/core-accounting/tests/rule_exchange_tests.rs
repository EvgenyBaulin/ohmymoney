//! Port of CoreAccountingTests/Rules/RuleExchangeTests.swift: the exchange file of the rules.
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeMap, HashSet};

use common::rule_book::*;
use core_accounting::category_tree::CategoryTree;
use core_accounting::rules::rule_exchange::{
    ExchangeDirectory, NamedRecord, RejectedReason, RejectedRule, RuleBundle, RuleBundleFileError, RuleExchange,
};
use core_accounting::rules::rule_references::RuleReferenceKind;
use core_accounting::rules::rule_validator::RuleValidator;
use core_kit::model::{Category, CategoryKind, Rule, RuleAction, RuleCondition, RuleOrigin, Tag, TransactionKind};
use core_kit::{AmountE4, Instant, Uuid};

fn now() -> Instant {
    Instant::from_seconds(1_770_000_000)
}

fn sender(book: &RuleBook) -> ExchangeDirectory {
    ExchangeDirectory {
        categories: vec![book.groceries.clone(), book.cafe.clone(), book.coffee.clone(), book.salary.clone()],
        places: vec![book.five_shop.clone(), book.taxi.clone()],
        tags: vec![Tag { name: "работа".into(), ..Default::default() }],
        accounts: vec![NamedRecord { id: book.account, name: "Т-Банк Black".into() }],
        cards: vec![],
        people: vec![NamedRecord { id: Uuid::new_v4(), name: "Наталья Б".into() }],
    }
}

fn sender_rules(book: &RuleBook, sender: &ExchangeDirectory) -> Vec<Rule> {
    let work = sender.tags[0].id;
    vec![
        book.rule_at(vec![text("пятёрочка")], vec![set_category(book.groceries.id)], 0, "Пятёрочка", true),
        book.rule_at(vec![text("кофейня")], vec![set_category(book.coffee.id), add_tag(work)], 1, "Кофе", true),
        book.rule_at(
            vec![RuleCondition::Account { id: book.account }, above(5_000)],
            vec![add_tag(work)],
            2,
            "Мой счёт",
            true,
        ),
    ]
}

fn bundle(book: &RuleBook, selecting: Option<&[&str]>) -> RuleBundle {
    let sender = sender(book);
    let rules: Vec<Rule> = sender_rules(book, &sender)
        .into_iter()
        .filter(|r| selecting.is_none_or(|names| names.contains(&r.name.as_str())))
        .collect();
    RuleExchange::export(&rules, &[], &sender, "набор", BTreeMap::new())
}

fn preview(
    bundle: &RuleBundle,
    receiver: &ExchangeDirectory,
    existing: &[Rule],
) -> core_accounting::rules::rule_exchange::RuleImportPreview {
    RuleExchange::preview(bundle, receiver, existing, now(), &mut Uuid::new_v4)
}

#[test]
fn personalRulesStartUnticked() {
    let book = RuleBook::new();
    let candidates = RuleExchange::candidates(&sender_rules(&book, &sender(&book)));
    assert_eq!(candidates.iter().map(|c| c.selected_by_default()).collect::<Vec<_>>(), vec![true, true, false]);
    let with_person =
        book.rule(vec![kind(TransactionKind::Expense)], vec![RuleAction::SetForPerson { id: Uuid::new_v4() }]);
    assert!(RuleExchange::candidates(&[with_person])[0].is_personal);
}

#[test]
fn theFileRoundTripsAndKeepsOtherSectionsWhole() {
    let book = RuleBook::new();
    let mut file = bundle(&book, None);
    file.sections.insert(RuleBundle::CASHBACK_SECTION.to_string(), r#"{"x":1}"#.to_string());
    let again = RuleBundle::decoded(&file.encoded().unwrap()).unwrap();
    assert_eq!(again, file);
    assert_eq!(file.encoded(), file.encoded(), "the same file twice, byte for byte");
}

#[test]
fn theFileCarriesNamesNotTheSendersRecords() {
    let book = RuleBook::new();
    let text = String::from_utf8(bundle(&book, Some(&["Пятёрочка"])).encoded().unwrap()).unwrap();
    assert!(text.contains("Продукты"));
    assert!(!text.contains("Т-Банк"), "an account of a rule that was not chosen");
    assert!(!text.contains("Наталья"));
}

#[test]
fn intoAnEmptyDatabaseEverythingIsAdded() {
    let book = RuleBook::new();
    let result = preview(&bundle(&book, Some(&["Пятёрочка", "Кофе"])), &ExchangeDirectory::default(), &[]);
    assert_eq!(
        result.categories_to_add.iter().map(|c| c.name.as_str()).collect::<HashSet<_>>(),
        HashSet::from(["Продукты", "Кафе", "Кофе"])
    );
    let coffee = result.categories_to_add.iter().find(|c| c.name == "Кофе");
    let cafe = result.categories_to_add.iter().find(|c| c.name == "Кафе");
    assert_eq!(coffee.and_then(|c| c.parent_id), cafe.map(|c| c.id));
    assert_eq!(result.tags_to_add.iter().map(|t| t.name.clone()).collect::<Vec<_>>(), vec!["работа".to_string()]);
    assert_eq!(result.rules_to_add.len(), 2);
    assert_eq!(result.rules_to_add.iter().map(|r| r.origin).collect::<Vec<_>>(), vec![RuleOrigin::Exchange; 2]);
    assert_eq!(result.rules_to_add.iter().map(|r| r.position).collect::<Vec<_>>(), vec![0, 1]);
    assert!(result.rules_rejected.is_empty());
    // The rules point at the receiver's new records.
    let tree = CategoryTree::new(&result.categories_to_add);
    assert!(result.rules_to_add.iter().all(|r| RuleValidator::problems(r, &tree, None).is_empty()));
}

#[test]
fn yourCategoryWithTheSameNameIsKeptAndUsed() {
    let book = RuleBook::new();
    let mine = Category { kind: CategoryKind::Expense, name: "продукты".into(), sort: 4, ..Default::default() };
    let receiver = ExchangeDirectory { categories: vec![mine.clone()], ..Default::default() };
    let result = preview(&bundle(&book, Some(&["Пятёрочка"])), &receiver, &[]);
    assert!(result.categories_to_add.is_empty(), "nothing renamed, nothing duplicated");
    assert_eq!(result.categories_matched, vec!["Продукты".to_string()]);
    assert_eq!(result.rules_to_add[0].actions, vec![set_category(mine.id)]);
}

#[test]
fn aSubcategoryUnderYourCategoryIsAddedThereAndAMatchingOneIsUsed() {
    let book = RuleBook::new();
    let cafe = Category { kind: CategoryKind::Expense, name: "Кафе".into(), ..Default::default() };
    let receiver = ExchangeDirectory { categories: vec![cafe.clone()], ..Default::default() };
    let file = bundle(&book, Some(&["Кофе"]));
    let result = preview(&file, &receiver, &[]);
    assert_eq!(result.categories_to_add.iter().map(|c| c.name.clone()).collect::<Vec<_>>(), vec!["Кофе".to_string()]);
    assert_eq!(result.categories_to_add[0].parent_id, Some(cafe.id));
    let mine_too =
        Category {
            parent_id: Some(cafe.id), kind: CategoryKind::Expense, name: "кофе".into(), ..Default::default()
        };
    let both = ExchangeDirectory { categories: vec![cafe, mine_too.clone()], ..Default::default() };
    let second = preview(&file, &both, &[]);
    assert!(second.categories_to_add.is_empty());
    assert!(second.rules_to_add[0].actions.contains(&set_category(mine_too.id)));
}

#[test]
fn openingTheSameFileAgainAddsNothing() {
    let book = RuleBook::new();
    let file = bundle(&book, Some(&["Пятёрочка", "Кофе"]));
    let first = preview(&file, &ExchangeDirectory::default(), &[]);
    let receiver = ExchangeDirectory {
        categories: first.categories_to_add.clone(),
        tags: first.tags_to_add.clone(),
        ..Default::default()
    };
    let second = preview(&file, &receiver, &first.rules_to_add);
    assert!(second.is_empty());
    assert!(second.categories_to_add.is_empty() && second.tags_to_add.is_empty());
    assert_eq!(second.rules_already_there, vec!["Пятёрочка".to_string(), "Кофе".to_string()]);
}

#[test]
fn aRuleThatNeedsAnAccountYouDoNotHaveIsLeftOutWithTheName() {
    let book = RuleBook::new();
    let result = preview(&bundle(&book, None), &ExchangeDirectory::default(), &[]);
    assert_eq!(result.rules_to_add.len(), 2);
    assert_eq!(
        result.rules_rejected,
        vec![RejectedRule {
            name: "Мой счёт".into(),
            reason: RejectedReason::Missing { kind: RuleReferenceKind::Account, name: "Т-Банк Black".into() }
        }]
    );
    let has_it = ExchangeDirectory {
        accounts: vec![NamedRecord { id: Uuid::new_v4(), name: "т-банк black".into() }],
        ..Default::default()
    };
    assert!(preview(&bundle(&book, None), &has_it, &[]).rules_rejected.is_empty());
}

#[test]
fn newRulesGoAfterYours() {
    let book = RuleBook::new();
    let mine = book.rule_at(vec![kind(TransactionKind::Income)], vec![add_tag(Uuid::new_v4())], 7, "", true);
    let result = preview(&bundle(&book, Some(&["Пятёрочка"])), &ExchangeDirectory::default(), &[mine]);
    assert_eq!(result.rules_to_add.iter().map(|r| r.position).collect::<Vec<_>>(), vec![8]);
}

#[test]
fn aFileOfANewerFormatOrNoFormatIsRefused() {
    let book = RuleBook::new();
    let mut newer = bundle(&book, None);
    newer.format_version = RuleBundle::CURRENT_FORMAT_VERSION + 1;
    assert_eq!(RuleBundle::decoded(&newer.encoded().unwrap()), Err(RuleBundleFileError::NewerFormat(2)));
    assert_eq!(RuleBundle::decoded(b"{}"), Err(RuleBundleFileError::NotABundle));
    assert_eq!(RuleBundle::decoded(&vec![0u8; RuleBundle::MAX_BYTES + 1]), Err(RuleBundleFileError::TooLarge));
}

#[test]
fn importingNeverRemovesAnything() {
    // The preview has no field for removals: this pins the shape.
    let book = RuleBook::new();
    let sender = sender(&book);
    let existing = sender_rules(&book, &sender);
    let result = preview(&bundle(&book, None), &sender, &existing);
    assert!(result.categories_to_add.is_empty() && result.tags_to_add.is_empty());
    assert!(result.rules_to_add.is_empty());
    assert_eq!(result.rules_already_there.len(), 3);
    let _ = AmountE4::ZERO;
}
