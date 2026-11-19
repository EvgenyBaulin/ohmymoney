//! Port of CoreSampleTests/StarterAppearanceSuggestionsTests.swift: starter marks for existing
//! categories.
#![allow(non_snake_case)]

use core_kit::Uuid;
use core_kit::model::{Category, CategoryAppearance, CategoryKind, CategoryTranslation, Quality};
use core_sample::{Lifestyle, StarterAppearance, StarterSets};

fn category(kind: CategoryKind, name: &str) -> Category {
    Category { kind, name: name.into(), ..Default::default() }
}

fn appearance(icon: Option<&str>, color: Option<&str>) -> CategoryAppearance {
    CategoryAppearance { icon: icon.map(Into::into), color: color.map(Into::into) }
}

#[test]
fn bothNamesMatchWithoutCaseAndOnlyTheAppearanceChanges() {
    let named = Category {
        sort: 7,
        quality: Some(Quality::Good),
        essential: Some(true),
        ..category(CategoryKind::Expense, "пРоДуКтЫ")
    };
    let translated = Category {
        translation: Some(CategoryTranslation { english: "hOmE".into(), source: "My home".into() }),
        ..category(CategoryKind::Expense, "My home")
    };
    let result = StarterAppearance::suggestions(&[named.clone(), translated.clone()]);
    let mut expected = named.clone();
    expected.set_appearance(appearance(Some("cart"), Some("tone1")));
    assert_eq!(result.first(), Some(&expected));
    assert_eq!(result.last().and_then(|c| c.icon.as_deref()), Some("house"));
    assert_eq!(result.last().and_then(|c| c.translation.clone()), translated.translation);
    assert!(StarterAppearance::suggestions(&result).is_empty());
}

#[test]
fn ownMarksChildrenUnknownNamesAndWrongKindsAreLeftAlone() {
    let mut own = category(CategoryKind::Expense, "Home");
    own.set_appearance(appearance(Some("star"), None));
    let mut future = category(CategoryKind::Expense, "Home");
    future.set_appearance(appearance(Some("future.symbol"), Some("tone2")));
    let child = Category { parent_id: Some(Uuid::new_v4()), ..category(CategoryKind::Expense, "Home") };
    let unknown = category(CategoryKind::Expense, "My own category");
    let wrong_kind = category(CategoryKind::Income, "Groceries");
    let stale = Category {
        translation: Some(CategoryTranslation { english: "Home".into(), source: "Old name".into() }),
        ..category(CategoryKind::Expense, "Renamed")
    };
    assert!(StarterAppearance::suggestions(&[own, future, child, unknown, wrong_kind, stale]).is_empty());
}

#[test]
fn everyTopLevelSeedIncludingLifestyleSetsUsesTheStarterTable() {
    let mut seeds = StarterSets::starter_seeds();
    for lifestyle in Lifestyle::ALL {
        seeds.extend(StarterSets::categories(*lifestyle));
    }
    for seed in seeds.iter().filter(|s| s.parent_english.is_none()) {
        for name in [seed.english.to_uppercase(), seed.russian.to_uppercase()] {
            let bare = category(seed.kind, &name);
            assert_eq!(
                StarterAppearance::suggestions(&[bare]).first().map(|c| c.appearance()),
                Some(seed.appearance()),
                "{name}"
            );
        }
    }
}

#[test]
fn aColourWithoutAnIconAndAnArchivedRootCanReceiveAStarterMark() {
    let mut bare = Category { archived: true, ..category(CategoryKind::Expense, "Home") };
    bare.set_appearance(appearance(None, Some("tone3")));
    assert_eq!(
        StarterAppearance::suggestions(&[bare]).first().map(|c| c.appearance()),
        Some(appearance(Some("house"), Some("tone5")))
    );
}
