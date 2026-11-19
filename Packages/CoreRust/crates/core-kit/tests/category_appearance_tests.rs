//! Port of CategoryAppearanceTests.swift. Synthetic data only.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_kit::model::{Category, CategoryAppearance, CategoryIcon, CategoryKind, CategoryTone};

#[test]
fn theIconListHasNoDuplicatesAndIsNotEmpty() {
    assert!(!CategoryIcon::ALL.is_empty());
    assert_eq!(CategoryIcon::ALL.iter().collect::<BTreeSet<_>>().len(), CategoryIcon::ALL.len());
}

#[test]
fn onlyAListedSymbolIsKnown() {
    assert_eq!(CategoryIcon::known(Some("cart")).as_deref(), Some("cart"));
    assert_eq!(CategoryIcon::known(Some("not.a.symbol")), None);
    assert_eq!(CategoryIcon::known(Some("")), None);
    assert_eq!(CategoryIcon::known(None), None);
}

#[test]
fn aToneIsReadFromItsKeyAndAnUnknownKeyIsNone() {
    for &tone in CategoryTone::ALL {
        assert_eq!(CategoryTone::from_key(Some(tone.key())), Some(tone));
    }
    assert_eq!(CategoryTone::from_key(Some("#FF0000")), None, "a colour value is never a key");
    assert_eq!(CategoryTone::from_key(Some("tone9")), None);
    assert_eq!(CategoryTone::from_key(None), None);
}

#[test]
fn theToneKeysAreTheStoredWords() {
    assert_eq!(
        CategoryTone::ALL.iter().map(|t| t.key()).collect::<Vec<_>>(),
        ["accent", "tone1", "tone2", "tone3", "tone4", "tone5", "neutral"]
    );
    let names: BTreeSet<String> = CategoryTone::ALL.iter().map(|t| t.name_key()).collect();
    assert_eq!(names.len(), CategoryTone::ALL.len());
}

#[test]
fn aCategoryHoldsItsMarkAsTwoOptionalFields() {
    let mut category = Category::new(CategoryKind::Expense, "Еда");
    assert!(category.appearance().is_empty());
    category.set_appearance(CategoryAppearance { icon: Some("cart".into()), color: Some("tone1".into()) });
    assert!(category.icon.as_deref() == Some("cart") && category.color.as_deref() == Some("tone1"));
    let text = serde_json::to_string(&category).unwrap();
    assert_eq!(serde_json::from_str::<Category>(&text).unwrap(), category);
}

#[test]
fn aCategorySavedBeforeTheMarkExistedStillDecodes() {
    let plain = Category::new(CategoryKind::Expense, "Еда");
    let mut object = serde_json::to_value(&plain).unwrap();
    object.as_object_mut().unwrap().remove("icon");
    object.as_object_mut().unwrap().remove("color");
    assert_eq!(serde_json::from_value::<Category>(object).unwrap(), plain);
}
