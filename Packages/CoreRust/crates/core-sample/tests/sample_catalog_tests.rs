//! Port of CoreSampleTests/SampleCatalogTests.swift: starter categories — system roles, default
//! qualities, one tree in both languages — and their starter marks.
#![allow(non_snake_case)]

use std::collections::{BTreeSet, HashMap};

use core_kit::Uuid;
use core_kit::kit::starter_language::StarterLanguage;
use core_kit::model::{Category, CategoryIcon, CategoryKind, CategoryTone, Quality, SystemRole};
use core_sample::{Lifestyle, SampleCatalog, StarterSets};

fn new_id() -> Uuid {
    Uuid::new_v4()
}

fn catalog(language: &str) -> Vec<Category> {
    SampleCatalog::make_categories(language, &SampleCatalog::category_seeds(), &mut new_id)
}

fn starter_tree(language: &str) -> Vec<Category> {
    SampleCatalog::make_categories(language, &StarterSets::starter_seeds(), &mut new_id)
}

#[test]
fn systemRolesArePresentForBothKinds() {
    let categories = catalog("en");
    let roles: BTreeSet<SystemRole> = categories.iter().filter_map(|c| c.system_role).collect();
    assert_eq!(
        roles,
        BTreeSet::from([SystemRole::Goals, SystemRole::Loans, SystemRole::Unknown, SystemRole::Surcharges])
    );
    let has =
        |role: SystemRole, kind: CategoryKind| categories.iter().any(|c| c.system_role == Some(role) && c.kind == kind);
    assert!(has(SystemRole::Goals, CategoryKind::Expense));
    assert!(has(SystemRole::Loans, CategoryKind::Expense));
    assert!(has(SystemRole::Unknown, CategoryKind::Expense));
    assert!(has(SystemRole::Unknown, CategoryKind::Income));
    assert!(has(SystemRole::Surcharges, CategoryKind::Income));
}

#[test]
fn defaultQualitiesOfTheStarterCategories() {
    let categories = catalog("en");
    let quality = |english: &str| {
        categories.iter().find(|c| c.kind == CategoryKind::Expense && c.name == english).and_then(|c| c.quality)
    };
    // good — Goals (locked), Education, Health.
    assert_eq!(quality("Goals"), Some(Quality::Good));
    assert_eq!(quality("Education"), Some(Quality::Good));
    assert_eq!(quality("Health"), Some(Quality::Good));
    // bad — Car → Fines, Other → Fees.
    assert_eq!(quality("Fines"), Some(Quality::Bad));
    assert_eq!(quality("Fees"), Some(Quality::Bad));
    // Everything else on a top-level expense category defaults to neutral.
    assert_eq!(quality("Groceries"), Some(Quality::Neutral));
    assert_eq!(quality("Car"), Some(Quality::Neutral));
    assert_eq!(quality("Loans"), Some(Quality::Neutral));
    assert_eq!(quality("Unknown"), Some(Quality::Neutral));
    // Income never carries a quality.
    for category in categories.iter().filter(|c| c.kind == CategoryKind::Income) {
        assert!(category.quality.is_none());
    }
}

#[test]
fn subcategoriesHaveAParentAndInheritQualityWhenNotOverridden() {
    let categories = catalog("en");
    let by_id: HashMap<Uuid, &Category> = categories.iter().map(|c| (c.id, c)).collect();
    for seed in SampleCatalog::category_seeds().iter().filter(|s| s.parent_english.is_some()) {
        let category = categories
            .iter()
            .find(|c| c.kind == seed.kind && c.name == seed.english)
            .unwrap_or_else(|| panic!("missing generated category for seed {}", seed.english));
        let parent = category.parent_id.unwrap_or_else(|| panic!("{} has no parentId", seed.english));
        assert!(by_id.contains_key(&parent));
        assert_eq!(category.quality, seed.quality, "{}", seed.english);
    }
}

#[test]
fn topLevelCategoriesHaveNoParent() {
    let categories = catalog("en");
    for seed in SampleCatalog::category_seeds().iter().filter(|s| s.parent_english.is_none()) {
        let category = categories.iter().find(|c| c.kind == seed.kind && c.name == seed.english);
        assert_eq!(category.map(|c| c.parent_id), Some(None));
    }
}

#[test]
fn sortIsZeroBasedAndConsecutivePerParent() {
    let categories = catalog("en");
    // Top-level categories of both kinds share no parent, so group by kind too.
    let mut grouped: HashMap<(CategoryKind, Option<Uuid>), Vec<i64>> = HashMap::new();
    for category in &categories {
        grouped.entry((category.kind, category.parent_id)).or_default().push(category.sort);
    }
    for sorts in grouped.values_mut() {
        sorts.sort();
        assert_eq!(*sorts, (0..sorts.len() as i64).collect::<Vec<_>>());
    }
}

#[test]
fn englishAndRussianTreesShareTheSameStructure() {
    let english = catalog("en");
    let russian = catalog("ru");
    assert_eq!(english.len(), russian.len());
    for (en, ru) in english.iter().zip(russian.iter()) {
        assert_eq!(en.kind, ru.kind);
        assert_eq!(en.sort, ru.sort);
        assert_eq!(en.system_role, ru.system_role);
        assert_eq!(en.quality, ru.quality);
        assert_eq!(en.parent_id.is_none(), ru.parent_id.is_none());
        assert_ne!(en.name, ru.name);
    }
}

#[test]
fn idGeneratorIsUsedForEveryCategory() {
    let mut calls = 0;
    let categories = SampleCatalog::make_categories("en", &SampleCatalog::category_seeds(), &mut || {
        calls += 1;
        Uuid::new_v4()
    });
    assert_eq!(calls, categories.len());
    assert_eq!(calls, SampleCatalog::category_seeds().len());
}

// The starter marks of the categories.

#[test]
fn everyTopLevelStarterCategoryHasAKnownSymbolAndTone() {
    let tree = starter_tree("en");
    let roots: Vec<_> = tree.iter().filter(|c| c.parent_id.is_none()).collect();
    assert!(!roots.is_empty());
    for root in roots {
        assert!(CategoryIcon::known(root.icon.as_deref()).is_some(), "{}", root.name);
        assert!(CategoryTone::from_key(root.color.as_deref()).is_some(), "{}", root.name);
    }
}

#[test]
fn subcategoriesLeaveTheirMarkEmptyToFollowTheirParent() {
    for category in starter_tree("en").iter().filter(|c| c.parent_id.is_some()) {
        assert!(category.appearance().is_empty(), "{}", category.name);
    }
}

#[test]
fn theMarksDoNotDependOnTheLanguage() {
    let marks = |language: &str| -> Vec<String> {
        starter_tree(language)
            .iter()
            .map(|c| format!("{}/{}", c.icon.as_deref().unwrap_or("-"), c.color.as_deref().unwrap_or("-")))
            .collect()
    };
    for language in StarterLanguage::ALL {
        assert_eq!(marks(language.raw_value()), marks("en"), "{}", language.raw_value());
    }
}

#[test]
fn aStarterSetAddsItsTopLevelCategoriesWithTheirMark() {
    let kids = StarterSets::categories(Lifestyle::Kids);
    assert!(kids.iter().find(|s| s.english == "Kids").and_then(|s| s.appearance().icon).is_some());
    assert_eq!(kids.iter().find(|s| s.english == "Toys").map(|s| s.appearance().is_empty()), Some(true));
}

#[test]
fn theSystemCategoriesKeepTheirRolesAndGetAMark() {
    let tree = starter_tree("en");
    let roots: Vec<_> = tree.iter().filter(|c| c.system_role.is_some() && c.parent_id.is_none()).collect();
    assert!(roots.len() >= 4);
    assert!(roots.iter().all(|c| !c.appearance().is_empty()));
}
