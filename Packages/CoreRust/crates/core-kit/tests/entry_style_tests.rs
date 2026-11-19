//! Port of EntryStyleTests.swift.
#![allow(non_snake_case)]

use core_kit::model::EntryStyle;

#[test]
fn theStandardStyleIsTheLine() {
    assert_eq!(EntryStyle::STANDARD, EntryStyle::Line);
    assert_eq!(EntryStyle::from_stored(None), EntryStyle::Line);
}

#[test]
fn aStoredWordIsReadBack() {
    assert_eq!(EntryStyle::from_stored(Some("form")), EntryStyle::Form);
    assert_eq!(EntryStyle::from_stored(Some("line")), EntryStyle::Line);
}

#[test]
fn anUnknownWordIsTheStandardStyle() {
    for stored in ["", "panel", "FORM", " form", "1"] {
        assert_eq!(EntryStyle::from_stored(Some(stored)), EntryStyle::Line, "«{stored}»");
    }
}

#[test]
fn theRawValuesAreTheContract() {
    let raw: Vec<&str> = EntryStyle::ALL.iter().map(|s| s.raw_value()).collect();
    assert_eq!(raw, ["line", "form"]);
}

#[test]
fn onlyTheLineAssists() {
    assert!(EntryStyle::Line.assists());
    assert!(!EntryStyle::Form.assists());
}
