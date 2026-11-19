//! Port of CoreAccountingTests/Rules/RuleEngineTests.swift: rules, their conditions, order and
//! conflicts.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::rule_book::*;
use core_accounting::bulk_edit_rule::BulkSkipReason;
use core_accounting::category_tree::CategoryTree;
use core_accounting::rules::rule_engine::{
    RuleEngine, RuleOrder, RuleVerdict, RuledValue, ShadowedAction, Suggestion, SuggestionPriority, SuggestionSource,
};
use core_accounting::rules::rule_subject::RuleSubject;
use core_kit::model::{
    ForWhom, Quality, Rule, RuleAction, RuleCondition, RuleField, TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, Instant, Uuid};

fn verdict(book: &RuleBook, entry: &TransactionEntry, rules: &[Rule]) -> RuleVerdict {
    RuleEngine::evaluate(&book.subject(entry), rules, Some(&book.tree()), None, false)
}

fn matches(rule: &Rule, subject: &RuleSubject) -> bool {
    RuleEngine::matches(rule, subject, None)
}

fn holds(condition: &RuleCondition, subject: &RuleSubject) -> bool {
    RuleEngine::holds(condition, subject, None)
}

// MARK: conditions

#[test]
fn textFindsThePlaceByNameAliasAndDescription() {
    let book = RuleBook::new();
    let rule = book.rule(vec![text("пятёрки")], vec![set_category(book.groceries.id)]);
    let by_name = book.expense(Spec { place: Some(&book.five_shop), ..Default::default() });
    assert!(!matches(&rule, &book.subject(&by_name)));
    let ok = book.rule(vec![text("ПЯТЕРОЧ")], vec![set_category(book.groceries.id)]);
    assert!(matches(&ok, &book.subject(&by_name)), "ё = е, case does not count");
    let by_alias = book.rule(vec![text("pyaterochka")], vec![set_category(book.groceries.id)]);
    assert!(matches(&by_alias, &book.subject(&by_name)));
    let by_note = book.expense(Spec { note: Some("молоко и хлеб"), ..Default::default() });
    let note_rule = book.rule(vec![text(" хлеб ")], vec![add_tag(Uuid::new_v4())]);
    assert!(matches(&note_rule, &book.subject(&by_note)));
}

#[test]
fn anEmptyTextNeverMatches() {
    let book = RuleBook::new();
    let rule = book.rule(vec![text("  ")], vec![add_tag(Uuid::new_v4())]);
    let entry = book.expense(Spec { note: Some("что угодно"), ..Default::default() });
    assert!(!matches(&rule, &book.subject(&entry)));
}

#[test]
fn amountIsStrictlyAboveOrBelowInRubles() {
    let book = RuleBook::new();
    let above_rule = book.rule(vec![above(1_000)], vec![add_tag(Uuid::new_v4())]);
    let below_rule = book.rule(vec![below(1_000)], vec![add_tag(Uuid::new_v4())]);
    let exact = book.subject(&book.expense(Spec { rub: 1_000, ..Default::default() }));
    assert!(!matches(&above_rule, &exact));
    assert!(!matches(&below_rule, &exact));
    assert!(matches(&above_rule, &book.subject(&book.expense(Spec { rub: 1_001, ..Default::default() }))));
    assert!(matches(&below_rule, &book.subject(&book.expense(Spec { rub: 999, ..Default::default() }))));
}

#[test]
fn accountCardKindAndCategoryConditions() {
    let book = RuleBook::new();
    let entry = book.expense(Spec { category: Some(&book.coffee), ..Default::default() });
    let mut subject = book.subject(&entry);
    let card = Uuid::new_v4();
    subject.card_id = Some(card);
    assert!(holds(&RuleCondition::Account { id: book.account }, &subject));
    assert!(!holds(&RuleCondition::Account { id: book.other_account }, &subject));
    assert!(holds(&RuleCondition::Card { id: card }, &subject));
    assert!(!holds(&RuleCondition::Card { id: Uuid::new_v4() }, &subject));
    assert!(holds(&kind(TransactionKind::Expense), &subject));
    assert!(!holds(&kind(TransactionKind::Income), &subject));
    assert!(holds(&in_category(book.coffee.id), &subject));
    assert!(holds(&in_category(book.cafe.id), &subject), "a category holds its subcategories");
    assert!(!holds(&in_category(book.groceries.id), &subject));
}

#[test]
fn weekdayAndTimeAreReadInTheZoneTheOperationWasRecordedIn() {
    let book = RuleBook::new();
    // Thursday 11:53 UTC.
    let mut entry = book.expense(Spec { hour_shift: 3, ..Default::default() });
    let thursday = RuleCondition::Weekdays { weekdays: vec![4] };
    assert!(holds(&thursday, &book.subject(&entry)));
    assert!(!holds(&RuleCondition::Weekdays { weekdays: vec![1, 2] }, &book.subject(&entry)));
    // 11:53 UTC is already Friday 01:53 in Kiritimati (UTC+14).
    entry.transaction.time_zone_id = Some("Pacific/Kiritimati".to_string());
    assert!(holds(&RuleCondition::Weekdays { weekdays: vec![5] }, &book.subject(&entry)));
    assert!(!holds(&thursday, &book.subject(&entry)));
}

#[test]
fn timeWindowWrapsOverMidnight() {
    let at = |hour: i64, minute: i64| RuleSubject {
        minute_of_day: Some(hour * 60 + minute),
        ..RuleSubject::new(TransactionKind::Expense)
    };
    let day = RuleCondition::TimeBetween { from_minute: 9 * 60, to_minute: 18 * 60 };
    assert!(holds(&day, &at(9, 0)));
    assert!(!holds(&day, &at(18, 0)), "the end is excluded");
    let night = RuleCondition::TimeBetween { from_minute: 22 * 60, to_minute: 6 * 60 };
    assert!(holds(&night, &at(23, 30)));
    assert!(holds(&night, &at(5, 59)));
    assert!(!holds(&night, &at(12, 0)));
}

/// «Еда вчера» is saved at noon of that day: nobody named the time, so a rule about the hour
/// has nothing to read — it must not fire (or fail) on the hour of the writing.
#[test]
fn anOperationWithoutANamedTimeIsNoMatchForARuleAboutTheHour() {
    let book = RuleBook::new();
    let mut entry = book.expense(Spec { hour_shift: 3, ..Default::default() });
    let late = RuleCondition::TimeBetween { from_minute: 23 * 60, to_minute: 24 * 60 - 1 };
    let midday = RuleCondition::TimeBetween { from_minute: 11 * 60, to_minute: 13 * 60 };
    assert!(holds(&midday, &book.subject(&entry)), "11:53 is a real time");
    // Noon sharp, the moment an entry without a time gets.
    entry.transaction.occurred_at = Instant::from_seconds(1_760_011_200);
    assert_eq!(book.subject(&entry).minute_of_day, None);
    assert!(!holds(&midday, &book.subject(&entry)));
    assert!(!holds(&late, &book.subject(&entry)));
    // The weekday is still known.
    assert!(book.subject(&entry).weekday.is_some());
    // A time named to the minute at 12:00 plus a few seconds is a real time.
    entry.transaction.occurred_at = Instant::from_seconds(1_760_011_230);
    assert_eq!(book.subject(&entry).minute_of_day, Some(12 * 60));
}

#[test]
fn allConditionsMustHold() {
    let book = RuleBook::new();
    let rule = book.rule(vec![text("яндекс"), above(1_000)], vec![add_tag(Uuid::new_v4())]);
    let on = |rub: i64, place| book.subject(&book.expense(Spec { rub, place: Some(place), ..Default::default() }));
    assert!(matches(&rule, &on(1_500, &book.taxi)));
    assert!(!matches(&rule, &on(500, &book.taxi)));
    assert!(!matches(&rule, &on(1_500, &book.five_shop)));
}

#[test]
fn disabledAndEmptyRulesDoNothing() {
    let book = RuleBook::new();
    let entry = book.expense(Spec { place: Some(&book.five_shop), ..Default::default() });
    let action = vec![set_category(book.groceries.id)];
    let disabled = book.rule_at(vec![text("пятер")], action.clone(), 0, "", false);
    assert!(verdict(&book, &entry, &[disabled]).is_empty());
    assert!(verdict(&book, &entry, &[book.rule(vec![], action)]).is_empty(), "no conditions would match all");
    assert!(verdict(&book, &entry, &[book.rule(vec![text("пятер")], vec![])]).is_empty());
}

// MARK: order and conflicts

#[test]
fn tagsAddUpAndTheFirstRuleSetsASingleValueField() {
    let book = RuleBook::new();
    let big = Uuid::new_v4();
    let shop = Uuid::new_v4();
    let rules = vec![
        book.rule_at(vec![text("пятер")], vec![set_category(book.groceries.id), add_tag(shop)], 0, "", true),
        book.rule_at(vec![above(5_000)], vec![add_tag(big), set_category(book.transport.id)], 1, "", true),
    ];
    let entry = book.expense(Spec { rub: 6_000, place: Some(&book.five_shop), ..Default::default() });
    let result = verdict(&book, &entry, &rules);
    assert_eq!(result.category.as_ref().map(|c| c.value), Some(book.groceries.id));
    assert_eq!(result.category.as_ref().map(|c| c.rule_id), Some(rules[0].id));
    assert_eq!(result.tags.iter().map(|t| t.value).collect::<Vec<_>>(), vec![shop, big]);
    assert_eq!(
        result.shadowed,
        vec![ShadowedAction { rule_id: rules[1].id, field: RuleField::Category, won_by: rules[0].id }]
    );
    assert_eq!(result.matched_rule_ids, rules.iter().map(|r| r.id).collect::<Vec<_>>());
}

#[test]
fn theOrderOfTheListNotTheOrderInTheArrayDecides() {
    let book = RuleBook::new();
    let first = book.rule_at(vec![kind(TransactionKind::Expense)], vec![set_category(book.cafe.id)], 0, "", true);
    let second = book.rule_at(vec![kind(TransactionKind::Expense)], vec![set_category(book.transport.id)], 1, "", true);
    let entry = book.plain();
    let winner = |rules: &[Rule]| verdict(&book, &entry, rules).category.map(|c| c.value);
    assert_eq!(winner(&[second.clone(), first.clone()]), Some(book.cafe.id));
    assert_eq!(winner(&[first, second]), Some(book.cafe.id));
}

#[test]
fn ruleOrderTiesAreSettledByAgeThenId() {
    let book = RuleBook::new();
    let mut older = book.rule_at(vec![kind(TransactionKind::Expense)], vec![add_tag(Uuid::new_v4())], 3, "", true);
    let mut newer = older.clone();
    newer.id = Uuid::new_v4();
    older.created_at = Instant::from_seconds(1);
    newer.created_at = Instant::from_seconds(2);
    let sorted = RuleOrder::sorted(&[newer.clone(), older.clone()]);
    assert_eq!(sorted.iter().map(|r| r.id).collect::<Vec<_>>(), vec![older.id, newer.id]);
}

#[test]
fn aCategoryThatCannotBeChosenIsDroppedAndTheNextRuleMayWin() {
    let book = RuleBook::new();
    let mut retired = book.cafe.clone();
    retired.archived = true;
    let tree = CategoryTree::new(&[retired.clone(), book.groceries.clone(), book.salary.clone(), book.goals.clone()]);
    let rules = vec![
        book.rule_at(vec![kind(TransactionKind::Expense)], vec![set_category(retired.id)], 0, "", true),
        book.rule_at(vec![kind(TransactionKind::Expense)], vec![set_category(book.groceries.id)], 1, "", true),
    ];
    let result = RuleEngine::evaluate(&book.subject(&book.plain()), &rules, Some(&tree), None, false);
    assert_eq!(result.category.map(|c| c.value), Some(book.groceries.id));
    assert_eq!(result.ignored.iter().map(|i| i.reason).collect::<Vec<_>>(), vec![BulkSkipReason::RetiredCategory]);
}

#[test]
fn anIncomeCategoryIsNotSetOnAnExpenseAndASystemOneNever() {
    let book = RuleBook::new();
    let rules = vec![
        book.rule_at(vec![kind(TransactionKind::Expense)], vec![set_category(book.salary.id)], 0, "", true),
        book.rule_at(vec![kind(TransactionKind::Expense)], vec![set_category(book.goals.id)], 1, "", true),
    ];
    let result = verdict(&book, &book.plain(), &rules);
    assert!(result.category.is_none());
    assert_eq!(
        result.ignored.iter().map(|i| i.reason).collect::<Vec<_>>(),
        vec![BulkSkipReason::OtherKind, BulkSkipReason::SystemCategory]
    );
}

#[test]
fn incomeTakesNeitherQualityNorWhomNorPlace() {
    let book = RuleBook::new();
    let income = book.expense(Spec { kind: TransactionKind::Income, ..Default::default() });
    let rule = book.rule(
        vec![kind(TransactionKind::Income)],
        vec![
            RuleAction::SetQuality { quality: Quality::Bad },
            RuleAction::SetForWhom { for_whom: ForWhom::Family },
            RuleAction::SetPlace { id: book.taxi.id },
            add_tag(Uuid::new_v4()),
        ],
    );
    let result = verdict(&book, &income, &[rule]);
    assert!(result.quality.is_none() && result.for_whom.is_none() && result.place.is_none());
    assert_eq!(result.tags.len(), 1);
    assert_eq!(
        result.ignored.iter().map(|i| i.reason).collect::<HashSet<_>>(),
        HashSet::from([BulkSkipReason::NoQuality, BulkSkipReason::FieldNotForKind, BulkSkipReason::IncomeHasNoPlace])
    );
}

// MARK: parts

#[test]
fn aRuleWithACategoryConditionReachesOnlyThosePartsOfASplit() {
    let book = RuleBook::new();
    let tag = Uuid::new_v4();
    let rule = book.rule(vec![in_category(book.cafe.id)], vec![add_tag(tag)]);
    let entry = book.split("ужин", (&book.cafe, 700), (&book.groceries, 300), None);
    let subject = book.subject(&entry);
    let tree = book.tree();
    let whole = RuleEngine::evaluate(&subject, std::slice::from_ref(&rule), Some(&tree), None, false);
    assert_eq!(whole.matched_rule_ids, vec![rule.id], "the operation matches through one part");
    let cafe_part =
        RuleEngine::evaluate(&subject, std::slice::from_ref(&rule), Some(&tree), Some(&subject.parts[0]), false);
    let grocery_part = RuleEngine::evaluate(&subject, &[rule], Some(&tree), Some(&subject.parts[1]), false);
    assert_eq!(cafe_part.tags.iter().map(|t| t.value).collect::<Vec<_>>(), vec![tag]);
    assert!(grocery_part.is_empty());
}

#[test]
fn theLineBeforeEnterIsJudgedLikeAStoredOperation() {
    let book = RuleBook::new();
    let rule = book.rule(vec![text("пятёрочка"), above(100)], vec![set_category(book.groceries.id)]);
    let line = RuleSubject {
        amount_rub_e4: Some(AmountE4::whole(1_200)),
        ..RuleSubject::new(TransactionKind::Expense).with_texts(&["Пятёрочка".to_string()])
    };
    let tree = book.tree();
    let hint = RuleEngine::evaluate(&line, std::slice::from_ref(&rule), Some(&tree), None, false);
    assert_eq!(hint.category, Some(RuledValue { value: book.groceries.id, rule_id: rule.id }));
    let stored_entry = book.expense(Spec { rub: 1_200, place: Some(&book.five_shop), ..Default::default() });
    let stored = RuleEngine::evaluate(&book.subject(&stored_entry), &[rule], Some(&tree), None, false);
    assert_eq!(stored.category, hint.category);
}

// MARK: who wins

#[test]
fn ownerBeatsRuleBeatsHistoryBeatsModel() {
    let s = |source: SuggestionSource| Suggestion { value: format!("{source:?}"), source, rule_id: None };
    let pick = |list: &[Suggestion<String>]| SuggestionPriority::pick(list).map(|p| p.source);
    use SuggestionSource::*;
    assert_eq!(pick(&[s(Model), s(History), s(Rule), s(Owner)]), Some(Owner));
    assert_eq!(pick(&[s(Model), s(Rule), s(History)]), Some(Rule));
    assert_eq!(pick(&[s(Model), s(History)]), Some(History));
    assert_eq!(pick(&[s(Model)]), Some(Model));
    assert_eq!(pick(&[]), None);
}

#[test]
fn orderingHelpersKeepTheListDense() {
    let book = RuleBook::new();
    let a = book.rule_at(vec![kind(TransactionKind::Expense)], vec![add_tag(Uuid::new_v4())], 5, "", true);
    let b = book.rule_at(vec![kind(TransactionKind::Expense)], vec![add_tag(Uuid::new_v4())], 9, "", true);
    let c = book.rule_at(vec![kind(TransactionKind::Expense)], vec![add_tag(Uuid::new_v4())], 9, "", true);
    let moved = RuleOrder::moved(c.id, 0, &[a.clone(), b.clone(), c.clone()]);
    assert_eq!(moved.iter().map(|r| r.position).collect::<Vec<_>>(), vec![0, 1, 2]);
    assert_eq!(moved.first().map(|r| r.id), Some(c.id));
    assert_eq!(
        RuleOrder::renumbered(&[a.clone(), b.clone()]).iter().map(|r| r.position).collect::<Vec<_>>(),
        vec![0, 1]
    );
    assert_eq!(RuleOrder::moved(a.id, 99, &[a.clone(), b]).last().map(|r| r.id), Some(a.id));
}
