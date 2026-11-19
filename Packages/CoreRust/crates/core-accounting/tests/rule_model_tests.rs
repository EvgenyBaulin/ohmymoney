//! Port of CoreAccountingTests/Rules/RuleModelTests.swift: the stored form of a rule and its
//! validation, and the references to records that are gone.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::rule_book::*;
use core_accounting::category_tree::CategoryTree;
use core_accounting::rules::rule_references::{RuleReferenceKind, rule_is_personal};
use core_accounting::rules::rule_validator::{RuleDeadReference, RuleLiveReferences, RuleProblem, RuleValidator};
use core_kit::model::{ForWhom, Quality, Rule, RuleAction, RuleCondition, RuleField, RuleOrigin, TransactionKind};
use core_kit::{AmountE4, Uuid};

fn problems(book: &RuleBook, rule: &Rule, tags: Option<&HashSet<Uuid>>) -> Vec<RuleProblem> {
    RuleValidator::problems(rule, &book.tree(), tags)
}

fn tag() -> Vec<RuleAction> {
    vec![add_tag(Uuid::new_v4())]
}

#[test]
fn everyConditionAndActionSurvivesTheStoredForm() {
    let id = Uuid::new_v4();
    let conditions = vec![
        text("Яндекс Go"),
        RuleCondition::Place { id },
        above(1_000),
        RuleCondition::AmountBelow { amount_e4: AmountE4::new(12_345) },
        RuleCondition::Account { id },
        RuleCondition::Card { id },
        kind(TransactionKind::Refund),
        in_category(id),
        RuleCondition::Weekdays { weekdays: vec![6, 7] },
        RuleCondition::TimeBetween { from_minute: 1_320, to_minute: 360 },
    ];
    let actions = vec![
        set_category(id),
        RuleAction::SetQuality { quality: Quality::Good },
        RuleAction::SetForWhom { for_whom: ForWhom::Partner },
        RuleAction::SetForPerson { id },
        RuleAction::SetPlace { id },
        add_tag(id),
    ];
    let rule = Rule { name: "всё".into(), position: 3, conditions, actions, ..Default::default() };
    let data = serde_json::to_vec(&rule).unwrap();
    assert_eq!(serde_json::from_slice::<Rule>(&data).unwrap(), rule);
}

#[test]
fn theStoredKeysAreFixed() {
    let rule = Rule {
        conditions: vec![above(1), kind(TransactionKind::Income)],
        actions: vec![RuleAction::SetQuality { quality: Quality::Bad }, add_tag(Uuid::new_v4())],
        ..Default::default()
    };
    // A `Value` keeps its keys sorted, as `.sortedKeys` does.
    let json = serde_json::to_value(&rule).unwrap().to_string();
    assert!(json.contains(r#"{"amountE4":10000,"type":"amountAbove"}"#), "{json}");
    assert!(json.contains(r#"{"kind":"income","type":"kind"}"#), "{json}");
    assert!(json.contains(r#"{"quality":"bad","type":"setQuality"}"#), "{json}");
    assert!(json.contains(r#""origin":"manual""#), "{json}");
    assert_eq!(rule.origin, RuleOrigin::Manual);
}

#[test]
fn anUnknownTypeIsRefusedNotGuessed() {
    let json = r#"{"type":"phaseOfTheMoon"}"#;
    assert!(serde_json::from_str::<RuleCondition>(json).is_err());
    assert!(serde_json::from_str::<RuleAction>(json).is_err());
}

#[test]
fn personalMeansAnAccountACardOrAPerson() {
    let book = RuleBook::new();
    assert!(rule_is_personal(&book.rule(vec![RuleCondition::Account { id: Uuid::new_v4() }], tag())));
    assert!(rule_is_personal(&book.rule(vec![RuleCondition::Card { id: Uuid::new_v4() }], tag())));
    assert!(rule_is_personal(
        &book.rule(vec![kind(TransactionKind::Expense)], vec![RuleAction::SetForPerson { id: Uuid::new_v4() }])
    ));
    assert!(!rule_is_personal(&book.rule(vec![text("x")], vec![set_category(book.cafe.id), add_tag(Uuid::new_v4())])));
}

// MARK: validator

#[test]
fn aGoodRuleHasNoProblems() {
    let book = RuleBook::new();
    assert!(problems(&book, &book.rule(vec![text("кофе")], vec![set_category(book.coffee.id)]), None).is_empty());
}

#[test]
fn aRuleNeedsConditionsAndActions() {
    let book = RuleBook::new();
    assert_eq!(problems(&book, &book.rule(vec![], tag()), None), vec![RuleProblem::NoConditions]);
    assert_eq!(
        problems(&book, &book.rule(vec![kind(TransactionKind::Expense)], vec![]), None),
        vec![RuleProblem::NoActions]
    );
}

#[test]
fn badConditionValues() {
    let book = RuleBook::new();
    let check = |condition: RuleCondition, expected: RuleProblem| {
        assert_eq!(problems(&book, &book.rule(vec![condition], tag()), None), vec![expected]);
    };
    check(text(" "), RuleProblem::EmptyText);
    check(RuleCondition::AmountAbove { amount_e4: AmountE4::whole(-1) }, RuleProblem::NegativeAmount);
    check(RuleCondition::Weekdays { weekdays: vec![] }, RuleProblem::BadWeekdays);
    check(RuleCondition::Weekdays { weekdays: vec![8] }, RuleProblem::BadWeekdays);
    check(RuleCondition::TimeBetween { from_minute: 60, to_minute: 60 }, RuleProblem::BadTime);
    check(RuleCondition::TimeBetween { from_minute: 0, to_minute: 1_440 }, RuleProblem::BadTime);
}

#[test]
fn categoriesMustExistBeLiveAndBeOrdinary() {
    let book = RuleBook::new();
    let ghost = Uuid::new_v4();
    assert_eq!(
        problems(&book, &book.rule(vec![kind(TransactionKind::Expense)], vec![set_category(ghost)]), None),
        vec![RuleProblem::UnknownCategory(ghost)]
    );
    assert_eq!(
        problems(&book, &book.rule(vec![kind(TransactionKind::Expense)], vec![set_category(book.goals.id)]), None),
        vec![RuleProblem::SystemCategory(book.goals.id)]
    );
    let mut retired = book.cafe.clone();
    retired.archived = true;
    let tree = CategoryTree::new(&[retired, book.coffee.clone()]);
    assert_eq!(
        RuleValidator::problems(
            &book.rule(vec![kind(TransactionKind::Expense)], vec![set_category(book.coffee.id)]),
            &tree,
            None
        ),
        vec![RuleProblem::RetiredCategory(book.coffee.id)],
        "a subcategory of an archived category"
    );
}

#[test]
fn conditionsThatContradictEachOtherCanNeverFire() {
    let book = RuleBook::new();
    let cafe = book.coffee.id;
    let amount = |raw: i64| AmountE4::new(raw);
    // More than 1 000 and less than 500: no sum fits.
    let rule = book.rule(
        vec![
            RuleCondition::AmountAbove { amount_e4: amount(10_000_000) },
            RuleCondition::AmountBelow { amount_e4: amount(5_000_000) },
        ],
        vec![set_category(cafe)],
    );
    assert_eq!(problems(&book, &rule, None), vec![RuleProblem::ContradictoryAmounts]);
    // The same figure on both sides leaves nothing too: «never equal» on each.
    let rule = book.rule(
        vec![
            RuleCondition::AmountAbove { amount_e4: amount(5_000_000) },
            RuleCondition::AmountBelow { amount_e4: amount(5_000_000) },
        ],
        vec![set_category(cafe)],
    );
    assert_eq!(problems(&book, &rule, None), vec![RuleProblem::ContradictoryAmounts]);
    // A window is fine.
    let rule = book.rule(
        vec![
            RuleCondition::AmountAbove { amount_e4: amount(5_000_000) },
            RuleCondition::AmountBelow { amount_e4: amount(10_000_000) },
        ],
        vec![set_category(cafe)],
    );
    assert!(problems(&book, &rule, None).is_empty());
    // An operation is one kind.
    let rule = book.rule(vec![kind(TransactionKind::Income), kind(TransactionKind::Expense)], vec![set_category(cafe)]);
    assert!(problems(&book, &rule, None).contains(&RuleProblem::ContradictoryKinds));
    let rule =
        book.rule(vec![kind(TransactionKind::Expense), kind(TransactionKind::Expense)], vec![set_category(cafe)]);
    assert!(problems(&book, &rule, None).is_empty());
}

#[test]
fn kindsOfCategoriesMustAgree() {
    let book = RuleBook::new();
    let mixed = book.rule(vec![in_category(book.cafe.id)], vec![set_category(book.salary.id)]);
    assert_eq!(problems(&book, &mixed, None), vec![RuleProblem::MixedCategoryKinds]);
    let never = book.rule(vec![kind(TransactionKind::Income)], vec![set_category(book.cafe.id)]);
    assert_eq!(problems(&book, &never, None), vec![RuleProblem::CategoryNeverFits]);
}

#[test]
fn twoActionsOnOneFieldAreFlaggedButTagsMayRepeat() {
    let book = RuleBook::new();
    let two = book
        .rule(vec![kind(TransactionKind::Expense)], vec![set_category(book.cafe.id), set_category(book.groceries.id)]);
    assert_eq!(problems(&book, &two, None), vec![RuleProblem::TwoActionsOnOneField(RuleField::Category)]);
    let whom = book.rule(
        vec![kind(TransactionKind::Expense)],
        vec![RuleAction::SetForWhom { for_whom: ForWhom::Family }, RuleAction::SetForPerson { id: Uuid::new_v4() }],
    );
    assert_eq!(problems(&book, &whom, None), vec![RuleProblem::TwoActionsOnOneField(RuleField::ForWhom)]);
    let tags = book.rule(vec![kind(TransactionKind::Expense)], vec![add_tag(Uuid::new_v4()), add_tag(Uuid::new_v4())]);
    assert!(problems(&book, &tags, None).is_empty());
}

#[test]
fn anUnknownTagIsFlaggedWhenTheLiveOnesAreKnown() {
    let book = RuleBook::new();
    let tag = Uuid::new_v4();
    let rule = book.rule(vec![kind(TransactionKind::Expense)], vec![add_tag(tag)]);
    assert_eq!(problems(&book, &rule, Some(&HashSet::new())), vec![RuleProblem::UnknownTag(tag)]);
    assert!(problems(&book, &rule, Some(&HashSet::from([tag]))).is_empty());
    assert!(problems(&book, &rule, None).is_empty());
}

// MARK: references to records that are gone

#[test]
fn aRuleNamingADeletedOrArchivedRecordWillNotFire() {
    let place = Uuid::new_v4();
    let account = Uuid::new_v4();
    let card = Uuid::new_v4();
    let person = Uuid::new_v4();
    let rule = Rule {
        conditions: vec![
            RuleCondition::Place { id: place },
            RuleCondition::Account { id: account },
            RuleCondition::Card { id: card },
            text("x"),
        ],
        actions: vec![
            RuleAction::SetForPerson { id: person },
            RuleAction::SetPlace { id: place },
            RuleAction::SetQuality { quality: Quality::Good },
        ],
        ..Default::default()
    };
    let live = RuleLiveReferences { accounts: HashSet::from([account]), ..Default::default() };
    let dead = RuleValidator::dead_references(&rule, &live);
    assert_eq!(
        dead,
        vec![
            RuleDeadReference { kind: RuleReferenceKind::Place, id: place },
            RuleDeadReference { kind: RuleReferenceKind::Card, id: card },
            RuleDeadReference { kind: RuleReferenceKind::Person, id: person },
        ]
    );
}

#[test]
fn aRuleOfLiveRecordsOrOfCategoriesAndTagsOnlyIsFine() {
    let place = Uuid::new_v4();
    let rule = Rule {
        conditions: vec![RuleCondition::Place { id: place }, in_category(Uuid::new_v4())],
        actions: vec![add_tag(Uuid::new_v4())],
        ..Default::default()
    };
    let live = RuleLiveReferences { places: HashSet::from([place]), ..Default::default() };
    assert!(RuleValidator::dead_references(&rule, &live).is_empty());
}
