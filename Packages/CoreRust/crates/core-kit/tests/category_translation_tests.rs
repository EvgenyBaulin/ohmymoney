//! Port of CategoryTranslationTests.swift.
#![allow(non_snake_case)]

use core_kit::model::{Category, CategoryKind, CategoryTranslation};

#[test]
fn theEnglishNameIsOfTheNameItWasMadeOf() {
    let mut category = Category::new(CategoryKind::Expense, "Кафе");
    category.translation = Some(CategoryTranslation { english: "Cafes".into(), source: "Кафе".into() });
    assert_eq!(category.english_name().as_deref(), Some("Cafes"));
    assert_eq!(category.name, "Кафе", "the owner's name is never replaced");
    category.name = "Кафе и бары".into();
    assert_eq!(category.english_name(), None, "a renamed category waits for a new English name");
    assert_eq!(Category::new(CategoryKind::Expense, "Такси").english_name(), None);
}

#[test]
fn whatIsKeptOfAnAnswer() {
    assert_eq!(CategoryTranslation::cleaned("Groceries").as_deref(), Some("Groceries"));
    assert_eq!(CategoryTranslation::cleaned("  \"Groceries\".  ").as_deref(), Some("Groceries"));
    assert_eq!(CategoryTranslation::cleaned("«Taxi»").as_deref(), Some("Taxi"));
    assert_eq!(
        CategoryTranslation::cleaned("\n\nCoffee shops\nThis is a category of…").as_deref(),
        Some("Coffee shops")
    );
    assert_eq!(CategoryTranslation::cleaned("   "), None);
    assert_eq!(CategoryTranslation::cleaned(""), None);
    assert_eq!(CategoryTranslation::cleaned(&"word ".repeat(30)), None);
}
