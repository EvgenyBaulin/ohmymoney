//! Port of PlanningSettingsTextTests.swift.
#![allow(non_snake_case)]

use std::collections::{BTreeMap, BTreeSet};

use core_kit::Uuid;
use core_kit::model::{GoalSavingsValuation, PlanningSettings, ReconciliationOrigin};

fn first() -> Uuid {
    Uuid::parse("11111111-2222-3333-4444-555555555555").unwrap()
}

fn second() -> Uuid {
    Uuid::parse("AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE").unwrap()
}

#[test]
fn countAnswersRoundTrip() {
    let answers = BTreeMap::from([(second(), false), (first(), true)]);
    let text = PlanningSettings::count_answers_text(&answers).unwrap();
    assert_eq!(text, "11111111-2222-3333-4444-555555555555 before\nAAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE after");
    assert_eq!(PlanningSettings::count_answers(Some(&text)), answers);
}

#[test]
fn unreadableLinesAreSkipped() {
    let text = format!(
        "not-a-uuid before\n11111111-2222-3333-4444-555555555555 maybe\n{} after\n\n  {}   before  \r\n{}",
        second().uuid_string(),
        first().uuid_string().to_lowercase(),
        first().uuid_string()
    );
    assert_eq!(PlanningSettings::count_answers(Some(&text)), BTreeMap::from([(first(), true), (second(), false)]));
}

#[test]
fn noAnswerIsNoText() {
    assert_eq!(PlanningSettings::count_answers_text(&BTreeMap::new()), None);
    assert_eq!(PlanningSettings::count_answers(None), BTreeMap::new());
    assert_eq!(PlanningSettings::count_answers(Some("")), BTreeMap::new());
}

#[test]
fn theSameAnswersAreAlwaysTheSameText() {
    let many: BTreeMap<Uuid, bool> = (0..40).map(|index| (Uuid::new_v4(), index % 3 == 0)).collect();
    let text = PlanningSettings::count_answers_text(&many);
    let mut shuffled: Vec<(Uuid, bool)> = many.iter().map(|(k, v)| (*k, *v)).collect();
    shuffled.reverse();
    assert_eq!(PlanningSettings::count_answers_text(&shuffled.into_iter().collect()), text);
    assert_eq!(PlanningSettings::count_answers(text.as_deref()), many);
}

#[test]
fn theLimitlessCategoriesAreTheTwoOfTheReconciliation() {
    assert!(PlanningSettings::default().limitless_category_ids().is_empty());
    let expense = Uuid::new_v4();
    let income = Uuid::new_v4();
    let mut settings = PlanningSettings::default();
    settings.reconcile_expense_category_id = Some(expense);
    settings.reconcile_income_category_id = Some(income);
    assert_eq!(settings.limitless_category_ids(), BTreeSet::from([expense, income]));
    let mut only = PlanningSettings::default();
    only.reconcile_expense_category_id = Some(expense);
    assert_eq!(only.limitless_category_ids(), BTreeSet::from([expense]));
}

#[test]
fn theNewSettingsHaveTheirDefaults() {
    let settings = PlanningSettings::default();
    assert_eq!(settings.goal_savings_valuation, GoalSavingsValuation::Today);
    assert!(settings.first_count_kept.is_empty());
    assert!(settings.before_count_answers.is_empty());
    assert_eq!(settings.reconcile_expense_category_id, None);
    assert_eq!(settings.reconcile_income_category_id, None);
    assert_eq!(PlanningSettings::GOAL_SAVINGS_VALUATION_KEY, "planning.goalSavingsValuation");
    assert_eq!(PlanningSettings::FIRST_COUNT_KEPT_KEY, "reconcile.firstCountKept");
    assert_eq!(PlanningSettings::BEFORE_COUNT_ANSWERS_KEY, "reconcile.beforeCountAnswers");
    assert_eq!(GoalSavingsValuation::from_raw_value("deposits"), Some(GoalSavingsValuation::Deposits));
    assert_eq!(
        ReconciliationOrigin::ALL.iter().map(|o| o.raw_value()).collect::<Vec<_>>(),
        ["setup", "account", "merge"]
    );
}
