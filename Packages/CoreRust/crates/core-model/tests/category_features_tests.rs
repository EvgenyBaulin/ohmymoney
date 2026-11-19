//! What the model sees of an operation. The shape of these features is part of the model file, so
//! changing any of it means a new feature version — hence tests that pin them exactly.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_model::category_features::{self, GRAM_LIMIT, WORD_LIMIT};

#[test]
fn textIsFoldedToOneShapeBeforeAnythingIsCounted() {
    assert_eq!(category_features::normalize("Кофе, 250₽ — ЁЛКА!"), "кофе # елка");
    assert_eq!(category_features::normalize("  Taxi   to   the   Airport "), "taxi to the airport");
    assert_eq!(category_features::normalize("счёт №12/34"), "счет # #");
    assert_eq!(category_features::normalize(""), "");
}

/// Every run of digits becomes one token, so «заказ 12345» and «заказ 67» are the same order.
#[test]
fn everyNumberBecomesTheSameToken() {
    assert_eq!(category_features::words("заказ 12345"), category_features::words("заказ 67"));
}

/// Three-letter grams are taken inside a word, with its edges marked.
#[test]
fn gramsAreTakenInsideAWordWithItsEdgesMarked() {
    assert_eq!(category_features::grams("кофе"), ["_ко", "коф", "офе", "фе_"]);
    let coffee: BTreeSet<String> = category_features::grams("кофе").into_iter().collect();
    let coffees: BTreeSet<String> = category_features::grams("кофею").into_iter().collect();
    assert!(coffee.intersection(&coffees).count() >= 3);
}

#[test]
fn aWordRepeatedInOneNoteIsCountedOnce() {
    assert_eq!(category_features::words("кофе кофе кофе"), ["кофе"]);
}

/// Long notes are bounded: a paste of a whole receipt must not become ten thousand features.
#[test]
fn theNumberOfFeaturesIsBounded() {
    let long = (0..500).map(|i| format!("слово{i}")).collect::<Vec<_>>().join(" ");
    assert!(category_features::words(&long).len() <= WORD_LIMIT);
    assert!(category_features::grams(&long).len() <= GRAM_LIMIT);
}

/// The amount is a bucket, found by comparing whole units — no logarithm.
#[test]
fn theAmountBecomesABucketThatGrowsWithIt() {
    assert_eq!(category_features::amount_bucket(0), 0);
    assert_eq!(category_features::amount_bucket(49), 0);
    assert_eq!(category_features::amount_bucket(50), 1);
    assert!(category_features::amount_bucket(250) < category_features::amount_bucket(25_000));
    assert_eq!(
        category_features::amount_bucket(900_000),
        category_features::amount_bucket(9_000_000),
        "everything above the last threshold is one bucket"
    );
}

/// The keys of one example, in the one order the model ever sees them.
#[test]
fn aFeatureVectorIsSortedAndFreeOfDuplicates() {
    let keys = category_features::keys("кофе кофе", None, None, "me", None, 3, 250);
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted);
    assert_eq!(keys.len(), keys.iter().collect::<BTreeSet<_>>().len());
    assert!(keys.contains(&"w:кофе".to_string()));
    assert!(keys.contains(&"d:3".to_string()));
    assert!(keys.contains(&"f:me".to_string()));
}
