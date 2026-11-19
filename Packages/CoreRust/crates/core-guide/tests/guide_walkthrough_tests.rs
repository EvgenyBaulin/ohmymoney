//! Port of CoreGuideTests/GuideWalkthroughTests.swift.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_guide::*;

fn hint(target: &str, click: bool) -> GuideHint {
    let mut hint = GuideHint::new(target, GuideText::new("т", "t"));
    hint.advances_on_click = click;
    hint
}

#[test]
fn theStepsGoInOrderAndEndAfterTheLast() {
    let mut walk =
        GuideWalkthrough::new(WalkthroughSource::WhereToClick, vec![hint("a", true), hint("b", true), hint("c", true)])
            .unwrap();
    assert_eq!(walk.current().target, "a");
    assert_eq!(walk.position(), (1, 3));
    assert_eq!(walk.next(), WalkthroughMove::Moved);
    assert_eq!(walk.current().target, "b");
    assert_eq!(walk.next(), WalkthroughMove::Moved);
    assert!(walk.is_last());
    assert_eq!(walk.position(), (3, 3));
    assert_eq!(walk.next(), WalkthroughMove::Finished);
    assert_eq!(walk.current().target, "c", "the last step stays where it was");
}

#[test]
fn aClickOnThePlaceMovesOnAndAClickElsewhereDoesNot() {
    let mut walk =
        GuideWalkthrough::new(WalkthroughSource::WhereToClick, vec![hint("a", true), hint("b", true)]).unwrap();
    assert_eq!(walk.clicked("b"), WalkthroughMove::Ignored);
    assert_eq!(walk.index(), 0);
    assert_eq!(walk.clicked("a"), WalkthroughMove::Moved);
    assert_eq!(walk.clicked("b"), WalkthroughMove::Finished);
}

#[test]
fn aTypedStepDoesNotMoveOnByAClick() {
    let mut walk =
        GuideWalkthrough::new(WalkthroughSource::WhereToClick, vec![hint("line", false), hint("b", true)]).unwrap();
    assert_eq!(walk.clicked("line"), WalkthroughMove::Ignored);
    assert_eq!(walk.next(), WalkthroughMove::Moved, "«Далее» still moves on");
}

#[test]
fn noStepsNoWalk() {
    assert_eq!(GuideWalkthrough::new(WalkthroughSource::WhereToClick, vec![]), None);
}

/// Every task of the tutorial, whoever's it is, becomes a walk of its own steps; each step has a
/// place, words in both languages and a why.
#[test]
fn everyTaskOfTheTutorialIsAWalk() {
    for task in &GuideCatalog::tutorial().tasks {
        let walk = GuideWalkthrough::of_task(task).unwrap_or_else(|| panic!("{}", task.id));
        assert_eq!(walk.source, WalkthroughSource::Task(task.id.clone()));
        assert_eq!(walk.steps, task.hints);
        for step in &walk.steps {
            assert!(!step.target.is_empty(), "{}", task.id);
            assert!(step.text.is_complete(), "{}", task.id);
            assert_eq!(step.why.as_ref().map(GuideText::is_complete), Some(true), "{} has no why", task.id);
        }
    }
}

/// A task typed into the line ends on the line, and its last step waits for the typing.
#[test]
fn theTasksTypedIntoTheLineWaitForTheTyping() {
    for task in &GuideCatalog::tutorial().tasks {
        if task.hints.last().map(|h| h.target.as_str()) == Some(guide_targets::ENTRY_LINE) {
            assert_eq!(task.hints.last().map(|h| h.advances_on_click), Some(false), "{}", task.id);
        }
    }
}

/// A walk that opens a section first: the sidebar item moves on by a click, as the owner opens
/// it.
#[test]
fn openingASectionMovesOnByTheClick() {
    for task in GuideCatalog::tutorial().tasks.iter().filter(|t| t.hints.len() > 1) {
        let first = &task.hints[0];
        if first.target.starts_with("sidebar.") {
            assert!(first.advances_on_click, "{}", task.id);
        }
    }
}

/// «Показать, куда нажимать»: the line, its fields, the sections of the sidebar in its order
/// (⌘1 … ⌘9), «Сверка» (a menu item, ⌥⌘R) and the settings, each with keys.
#[test]
fn whereToClickNamesEveryPlace() {
    let walk = GuideWalkthrough::where_to_click().unwrap();
    use guide_targets::*;
    assert_eq!(
        walk.steps.iter().map(|s| s.target.as_str()).collect::<Vec<_>>(),
        [
            ENTRY_LINE,
            ENTRY_DETAILS,
            SIDEBAR_OVERVIEW,
            SIDEBAR_OPERATIONS,
            SIDEBAR_PLANNING,
            SIDEBAR_CALENDAR,
            SIDEBAR_CAPITAL,
            SIDEBAR_DEBTS,
            SIDEBAR_PURCHASES,
            SIDEBAR_ANALYTICS,
            SIDEBAR_REPORTS,
            TOOLBAR_RECONCILE,
            TOOLBAR_SETTINGS,
        ]
    );
    assert_eq!(
        walk.steps.iter().map(|s| s.keys.as_deref()).collect::<Vec<_>>(),
        ["⌘N", "Tab", "⌘1", "⌘2", "⌘3", "⌘4", "⌘5", "⌘6", "⌘7", "⌘8", "⌘9", "⌥⌘R", "⌘,"].map(Some)
    );
    for step in &walk.steps {
        assert!(step.text.is_complete() && step.why.as_ref().is_some_and(GuideText::is_complete), "{}", step.target);
    }
    assert_eq!(walk.steps.first().map(|s| s.text.russian.as_str()), Some("Запись операции"));
}

/// A card that speaks of a place shows it: one step, the card's own words.
#[test]
fn aCardWithAPlaceIsAWalkOfOneStep() {
    let cards: Vec<GuideCard> = GuideCatalog::scenarios().into_iter().flat_map(|s| s.cards).collect();
    assert!(cards.iter().filter(|c| c.target.is_some()).any(|c| c.id == "first.line"));
    for card in &cards {
        let walk = GuideWalkthrough::of_card(card);
        if let Some(target) = &card.target {
            let walk = walk.unwrap();
            assert_eq!(walk.steps.len(), 1);
            assert_eq!(&walk.current().target, target);
            assert_eq!(walk.current().text, card.title);
            assert_eq!(walk.current().why.as_ref(), Some(&card.body));
            assert_eq!(walk.source, WalkthroughSource::Card(card.id.clone()));
        } else {
            assert!(walk.is_none());
        }
    }
}

/// The places the steps name are the ones the app marks; the ones outside the content are named
/// as such.
#[test]
fn everyStepNamesAKnownPlace() {
    use guide_targets::*;
    let mut known: BTreeSet<&str> = BTreeSet::from([
        ENTRY_LINE,
        ENTRY_DETAILS,
        ENTRY_FOR_WHOM,
        ENTRY_QUICK,
        SIDEBAR_OVERVIEW,
        SIDEBAR_PLANNING,
        SIDEBAR_DEBTS,
        SIDEBAR_OPERATIONS,
        SIDEBAR_CALENDAR,
        SIDEBAR_CAPITAL,
        SIDEBAR_PURCHASES,
        SIDEBAR_ANALYTICS,
        SIDEBAR_REPORTS,
        OPERATIONS_SEARCH,
        OPERATIONS_LIST,
        PLANNING_ADD_PAYMENT,
        PLANNING_ADD_GOAL,
        PLANNING_FREE_TO_SPEND,
        DEBTS_ADD,
    ]);
    known.extend(OUTSIDE_THE_CONTENT);
    let mut steps: Vec<GuideHint> = GuideCatalog::tutorial().tasks.iter().flat_map(|t| t.hints.clone()).collect();
    steps.extend(GuideCatalog::where_to_click().iter().cloned());
    for card in GuideCatalog::scenarios().into_iter().flat_map(|s| s.cards) {
        if let Some(target) = &card.target {
            steps.push(GuideHint::new(target, card.title.clone()));
        }
    }
    for step in steps {
        assert!(known.contains(step.target.as_str()), "{}", step.target);
    }
}
