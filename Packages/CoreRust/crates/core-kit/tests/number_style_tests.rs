//! Port of CoreKitTests/NumberStyleTests.swift — «Number style».
#![allow(non_snake_case)]

mod common;
use common::*;
use core_kit::kit::number_text::{NumberStyle, NumberText};
use core_kit::kit::typed_number::TypedNumber;

const NBSP: &str = "\u{00A0}";
const MINUS: &str = NumberText::MINUS;

#[test]
fn pointStyleIsTheDefaultWriting() {
    assert_eq!(NumberText::amount_with(raw(12_345_600), true, MINUS, NumberStyle::Point), "1,234.56");
    assert_eq!(NumberText::style(), NumberStyle::Point);
    assert_eq!(NumberText::amount(raw(12_345_600)), "1,234.56");
}

#[test]
fn spaceStyleGroupsWithNoBreakSpaceAndCommaFraction() {
    let space = NumberStyle::Space;
    assert_eq!(NumberText::amount_with(raw(12_345_600), true, MINUS, space), format!("1{NBSP}234,56"));
    assert_eq!(NumberText::amount_with(raw(-12_345_600), true, MINUS, space), format!("\u{2212}1{NBSP}234,56"));
    assert_eq!(NumberText::amount_with(raw(12_345_000_000), true, MINUS, space), format!("1{NBSP}234{NBSP}500"));
    assert_eq!(NumberText::integer_with(-3_400, true, MINUS, space), format!("\u{2212}3{NBSP}400"));
    assert_eq!(NumberText::decimal_with(dec("1234.5"), 2, 2, true, MINUS, space), format!("1{NBSP}234,50"));
}

#[test]
fn textForFieldsKeepsThePointInEveryStyle() {
    let space = NumberStyle::Space;
    assert_eq!(NumberText::amount_with(raw(12_345_600), false, MINUS, space), "1234.56");
    assert_eq!(NumberText::decimal_with(dec("81.4321"), 0, 4, false, MINUS, space), "81.4321");
    assert_eq!(NumberText::plain(dec("1234.5")), "1234.5");
    assert_eq!(TypedNumber::read("1234,56").map(|r| r.canonical()).as_deref(), Some("1,234.56"));
}

#[test]
fn countsInASentenceFollowTheStyle() {
    assert_eq!(
        NumberText::grouping_counts_with(&[1250], "Delete 1250 rows", NumberStyle::Space),
        format!("Delete 1{NBSP}250 rows")
    );
    assert_eq!(NumberText::grouping_counts_with(&[1250], "Delete 1250 rows", NumberStyle::Point), "Delete 1,250 rows");
}

#[test]
fn theTwoStylesReadBackAsTheSameNumber() {
    let point = NumberText::amount_with(raw(12_345_600), true, MINUS, NumberStyle::Point);
    let space = NumberText::amount_with(raw(12_345_600), true, MINUS, NumberStyle::Space);
    assert_eq!(TypedNumber::parse(&point), TypedNumber::parse(&space.replace(NBSP, " ")));
}
