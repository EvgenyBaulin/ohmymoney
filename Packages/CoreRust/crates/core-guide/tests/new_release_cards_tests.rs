//! Port of CoreGuideTests/NewReleaseCardsTests.swift.
#![allow(non_snake_case)]

use std::collections::HashMap;

use core_guide::*;

#[test]
fn everyVersionOfTheReleaseHasCards() {
    for (scenario, minor) in
        [(GuideCatalog::whats_new_29(), 9), (GuideCatalog::whats_new_211(), 11), (GuideCatalog::whats_new_213(), 13)]
    {
        assert_eq!(scenario.kind, GuideScenarioKind::WhatsNew(GuideVersion::new(2, minor)));
        assert!(!scenario.cards.is_empty());
        assert!(GuideCatalog::whats_new().iter().any(|s| s.id() == scenario.id()));
        for card in &scenario.cards {
            assert!(card.title.is_complete() && card.body.is_complete(), "{}", card.id);
            assert!(!card.symbol.is_empty(), "{}", card.id);
        }
    }
}

#[test]
fn theNewNavigationHasACard() {
    assert!(GuideCatalog::whats_new_213().cards.iter().any(|c| c.id == "new213.navigation"));
}

#[test]
fn ownerUpdatingFrom27SeesEachVersionOnce() {
    let progress =
        GuideProgress { first_launch_shown: true, whats_new_seen: Some("2.8.0".into()), ..Default::default() };
    let due: Vec<String> =
        progress.whats_new_due("2.13.1", GuideCatalog::whats_new()).iter().map(GuideScenario::id).collect();
    assert_eq!(due, ["whatsNew.2.9", "whatsNew.2.11", "whatsNew.2.13"]);
}

#[test]
fn theWalkReachesTheLastThreeSectionsWithTheirKeys() {
    let steps = GuideWalkthrough::where_to_click().unwrap().steps;
    let keys: HashMap<&str, Option<&str>> = steps.iter().map(|s| (s.target.as_str(), s.keys.as_deref())).collect();
    assert_eq!(keys[guide_targets::SIDEBAR_PURCHASES], Some("⌘7"));
    assert_eq!(keys[guide_targets::SIDEBAR_ANALYTICS], Some("⌘8"));
    assert_eq!(keys[guide_targets::SIDEBAR_REPORTS], Some("⌘9"));
}
