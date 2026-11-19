//! Port of CoreAccountingTests/QualityResolverTests.swift: how a part is rated good, neutral or
//! bad.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::quality_resolver::{ManualQualityHistory, QualityDefaults, QualityError, QualityResolver};
use core_kit::Uuid;
use core_kit::model::{Quality, QualitySource, TransactionPart};

fn history(pairs: &[(&str, Quality)]) -> ManualQualityHistory {
    let pairs: Vec<(String, Quality)> = pairs.iter().map(|(d, q)| (d.to_string(), *q)).collect();
    ManualQualityHistory::new(&pairs)
}

fn rated(number: u64, category: Uuid, quality: Quality, source: QualitySource) -> TransactionPart {
    part_with(
        id(number),
        money(100),
        PartSpec {
            category: Some(category),
            quality: Some(quality),
            quality_source: Some(source),
            ..Default::default()
        },
    )
}

fn coffee(number: u64, on: &'static str, quality: Quality, category: Uuid) -> core_kit::model::TransactionEntry {
    entry_with(
        id(number),
        EntrySpec { on, note: Some("coffee".into()), ..Default::default() },
        vec![part_with(
            id(number * 10 + 1),
            money(300),
            PartSpec {
                category: Some(category),
                quality: Some(quality),
                quality_source: Some(QualitySource::Manual),
                ..Default::default()
            },
        )],
    )
}

#[test]
fn ruleOneAGoalContributionIsAlwaysGood() {
    let c = StartingCategories::new();
    let decision = QualityResolver::resolve(
        Some(id(70)),
        Some(c.groceries),
        Some("monthly transfer"),
        &c.tree,
        &history(&[("monthly transfer", Quality::Bad)]),
    );
    assert_eq!(decision.quality, Quality::Good);
    assert_eq!(decision.source, QualitySource::System);
    assert!(decision.is_locked);
}

#[test]
fn theGoalsCategoryItselfIsEnoughToLockTheRating() {
    let c = StartingCategories::new();
    let decision = QualityResolver::resolve(None, Some(c.goals_trip), None, &c.tree, &ManualQualityHistory::default());
    assert_eq!(decision.quality, Quality::Good);
    assert_eq!(decision.source, QualitySource::System);
    assert!(!QualityResolver::can_rate_by_hand(None, Some(c.goals_trip), &c.tree));
}

#[test]
fn aGoalContributionCannotBeMarkedOtherwise() {
    let c = StartingCategories::new();
    assert_eq!(
        QualityResolver::rate_by_hand(Quality::Bad, Some(id(70)), Some(c.goals_trip), &c.tree).unwrap_err(),
        QualityError::GoalContributionIsAlwaysGood
    );
    assert_eq!(
        QualityResolver::rate_by_hand(Quality::Neutral, None, Some(c.goals), &c.tree).unwrap_err(),
        QualityError::GoalContributionIsAlwaysGood
    );
}

#[test]
fn ruleTwoMyOwnRatingOfTheSameDescriptionWins() {
    let c = StartingCategories::new();
    let decision = QualityResolver::resolve(
        None,
        Some(c.groceries),
        Some("energy drink"),
        &c.tree,
        &history(&[("energy drink", Quality::Bad)]),
    );
    assert_eq!(decision.quality, Quality::Bad);
    assert_eq!(decision.source, QualitySource::History);
    assert!(!decision.is_locked);
    let by_hand = QualityResolver::rate_by_hand(Quality::Bad, None, Some(c.groceries), &c.tree).unwrap();
    assert_eq!(by_hand.source, QualitySource::Manual);
}

#[test]
fn ruleThreeTheCategoryDecidesWhenNothingElseDoes() {
    let c = StartingCategories::new();
    let decision = QualityResolver::resolve(None, Some(c.education), None, &c.tree, &ManualQualityHistory::default());
    assert_eq!(decision.quality, Quality::Good);
    assert_eq!(decision.source, QualitySource::Category);
}

#[test]
fn aSubcategoryWithoutAQualityFollowsItsParent() {
    let c = StartingCategories::new();
    let none = ManualQualityHistory::default();
    let pharmacy = QualityResolver::resolve(None, Some(c.pharmacy), None, &c.tree, &none);
    assert_eq!(pharmacy.quality, Quality::Good);
    assert_eq!(pharmacy.source, QualitySource::Category);
    let fuel = QualityResolver::resolve(None, Some(c.fuel), None, &c.tree, &none);
    assert_eq!(fuel.quality, Quality::Neutral);
}

#[test]
fn aSubcategoryKeepsItsOwnQuality() {
    let c = StartingCategories::new();
    let none = ManualQualityHistory::default();
    assert_eq!(QualityResolver::resolve(None, Some(c.fines), None, &c.tree, &none).quality, Quality::Bad);
    assert_eq!(QualityResolver::resolve(None, Some(c.fees), None, &c.tree, &none).quality, Quality::Bad);
}

#[test]
fn everythingUnknownIsNeutral() {
    let c = StartingCategories::new();
    let decision = QualityResolver::resolve(None, Some(id(999)), None, &c.tree, &ManualQualityHistory::default());
    assert_eq!(decision.quality, Quality::Neutral);
    assert_eq!(decision.source, QualitySource::Category);
}

#[test]
fn theRulesAreTriedInOrder() {
    let c = StartingCategories::new();
    let h = history(&[("pharmacy run", Quality::Bad)]);
    // Rule 2 beats rule 3: the history overrides the good quality of Health.
    let overridden = QualityResolver::resolve(None, Some(c.pharmacy), Some("pharmacy run"), &c.tree, &h);
    assert_eq!(overridden.quality, Quality::Bad);
    assert_eq!(overridden.source, QualitySource::History);
    // Rule 1 beats rule 2: the goal overrides the history.
    let goal = QualityResolver::resolve(Some(id(70)), Some(c.pharmacy), Some("pharmacy run"), &c.tree, &h);
    assert_eq!(goal.source, QualitySource::System);
    // Nothing to override: rule 3.
    let plain = QualityResolver::resolve(None, Some(c.pharmacy), Some("something else"), &c.tree, &h);
    assert_eq!(plain.source, QualitySource::Category);
    assert_eq!(plain.quality, Quality::Good);
}

#[test]
fn descriptionsAreComparedLoosely() {
    let h = history(&[("  Taxi   Home  ", Quality::Bad)]);
    assert_eq!(h.quality(Some("taxi home")), Some(Quality::Bad));
    assert_eq!(h.quality(Some("TAXI\tHOME")), Some(Quality::Bad));
    assert_eq!(h.quality(Some("taxi")), None);
    assert_eq!(h.quality(None), None);
    assert_eq!(ManualQualityHistory::normalized(Some("   ")), None);
}

#[test]
fn theHistoryKeepsMyNewestRating() {
    let c = StartingCategories::new();
    let older = coffee(1, "2026-01-05", Quality::Bad, c.groceries);
    let newer = coffee(2, "2026-02-05", Quality::Neutral, c.groceries);
    let from_category = entry_with(
        id(3),
        EntrySpec { on: "2026-03-05", note: Some("coffee".into()), ..Default::default() },
        vec![rated(31, c.groceries, Quality::Good, QualitySource::Category)],
    );
    let h = ManualQualityHistory::from_entries(&[newer, older, from_category]);
    assert_eq!(h.quality(Some("coffee")), Some(Quality::Neutral));
}

/// «моя последняя оценка» — та, что поставлена последней, а не та, что стоит у операции с самой
/// поздней датой. Операция, записанная сегодня задним числом, несёт самую свежую оценку.
#[test]
fn theLatestRatingIsTheOneMadeLastNotTheOneDatedLast() {
    let c = StartingCategories::new();
    let mut backdated = coffee(1, "2026-02-01", Quality::Bad, c.groceries);
    backdated.transaction.updated_at = moment("2026-03-10");
    let dated = coffee(2, "2026-03-05", Quality::Good, c.groceries);
    assert_eq!(
        ManualQualityHistory::from_entries(&[dated.clone(), backdated.clone()]).quality(Some("coffee")),
        Some(Quality::Bad)
    );
    assert_eq!(ManualQualityHistory::from_entries(&[backdated, dated]).quality(Some("coffee")), Some(Quality::Bad));
}

#[test]
fn theHistoryIsTheSameWhateverOrderTheOperationsArriveIn() {
    // Two ratings of the same description on the same day: imports give a whole batch the same
    // timestamps, and the answer must not depend on the order the rows came in.
    let c = StartingCategories::new();
    let first = coffee(1, "2026-02-05", Quality::Bad, c.groceries);
    let second = coffee(2, "2026-02-05", Quality::Good, c.groceries);
    let forwards = ManualQualityHistory::from_entries(&[first.clone(), second.clone()]);
    let backwards = ManualQualityHistory::from_entries(&[second, first]);
    assert_eq!(forwards.quality(Some("coffee")), backwards.quality(Some("coffee")));
}

#[test]
fn myOwnRatingIsNotOverwrittenWhenAPartIsResolvedAgain() {
    let c = StartingCategories::new();
    let e = entry_with(
        id(1),
        EntrySpec { note: Some("energy drink".into()), ..Default::default() },
        vec![part_with(
            id(11),
            money(300),
            PartSpec {
                category: Some(c.education),
                quality: Some(Quality::Bad),
                quality_source: Some(QualitySource::Manual),
                ..Default::default()
            },
        )],
    );
    let decision =
        QualityResolver::resolve_part(&e.parts[0], &e.transaction, &c.tree, &ManualQualityHistory::default());
    assert_eq!(decision.quality, Quality::Bad);
    assert_eq!(decision.source, QualitySource::Manual);
}

#[test]
fn changingACategoryQualityLeavesMyOwnRatingsAlone() {
    let c = StartingCategories::new();
    let parts = [
        rated(11, c.groceries, Quality::Neutral, QualitySource::Category),
        rated(12, c.groceries, Quality::Good, QualitySource::Manual),
        rated(13, c.groceries, Quality::Bad, QualitySource::History),
        part_with(
            id(14),
            money(100),
            PartSpec {
                category: Some(c.goals_trip),
                goal: Some(id(70)),
                quality: Some(Quality::Good),
                quality_source: Some(QualitySource::System),
                ..Default::default()
            },
        ),
    ];
    let updates = QualityResolver::updates_for_category_quality_change(&parts, c.groceries, Quality::Bad, &c.tree);
    assert_eq!(updates.iter().map(|u| u.part_id).collect::<Vec<_>>(), vec![id(11)]);
    assert_eq!(updates[0].previous, Some(Quality::Neutral));
    assert_eq!(updates[0].quality, Quality::Bad);
    assert_eq!(updates[0].source, QualitySource::Category);
}

#[test]
fn changingAParentTouchesOnlyTheSubcategoriesThatInheritFromIt() {
    let c = StartingCategories::new();
    let parts = [
        rated(11, c.car, Quality::Neutral, QualitySource::Category),
        rated(12, c.fuel, Quality::Neutral, QualitySource::Category),
        rated(13, c.fines, Quality::Bad, QualitySource::Category),
        rated(14, c.groceries, Quality::Neutral, QualitySource::Category),
    ];
    let updates = QualityResolver::updates_for_category_quality_change(&parts, c.car, Quality::Bad, &c.tree);
    let ids: std::collections::HashSet<Uuid> = updates.iter().map(|u| u.part_id).collect();
    assert_eq!(ids, std::collections::HashSet::from([id(11), id(12)]));
}

#[test]
fn partsThatAlreadyCarryTheNewQualityAreNotTouched() {
    let c = StartingCategories::new();
    let parts = [rated(11, c.groceries, Quality::Bad, QualitySource::Category)];
    assert!(
        QualityResolver::updates_for_category_quality_change(&parts, c.groceries, Quality::Bad, &c.tree).is_empty()
    );
}

/// Подкатегория без своей оценки по умолчанию создаётся пустой и наследует оценку родителя:
/// «Аптека» в «Здоровье» — хорошая, а не обычная.
#[test]
fn theStartingCategoriesGetTheirDefaults() {
    assert_eq!(QualityDefaults::quality("Goals", None), Some(Quality::Good));
    assert_eq!(QualityDefaults::quality("Education", None), Some(Quality::Good));
    assert_eq!(QualityDefaults::quality("Health", None), Some(Quality::Good));
    assert_eq!(QualityDefaults::quality("Fines", Some("Car")), Some(Quality::Bad));
    assert_eq!(QualityDefaults::quality("Fees", Some("Other")), Some(Quality::Bad));
    assert_eq!(QualityDefaults::quality("Groceries", None), Some(Quality::Neutral));
    assert_eq!(QualityDefaults::quality("Fuel", Some("Car")), None);
    assert_eq!(QualityDefaults::quality("Fees", Some("Car")), None);
    assert_eq!(QualityDefaults::quality("Pharmacy", Some("Health")), None);
}
