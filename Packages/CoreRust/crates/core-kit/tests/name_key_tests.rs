//! Port of CoreKitTests/NameKeyTests.swift — «Names compared as the entry line compares them».
#![allow(non_snake_case)]

use core_kit::kit::name_key::NameKey;

#[test]
fn theCaseDoesNotCount() {
    assert_eq!(NameKey::fold("Отпуск"), NameKey::fold("отпуск"));
    assert_eq!(NameKey::fold("ОТПУСК"), "отпуск");
    assert_eq!(NameKey::fold("Trip"), NameKey::fold("TRIP"));
    assert_eq!(NameKey::fold("Trip"), "trip");
}

#[test]
fn yoIsYe() {
    assert_eq!(NameKey::fold("Ёлка"), "елка");
    assert_eq!(NameKey::fold("ёлка"), NameKey::fold("Елка"));
    assert_eq!(NameKey::fold("Лёша"), "леша");
}

#[test]
fn onlyTheSpacesAroundItGo() {
    assert_eq!(NameKey::fold("  Сбер "), "сбер");
    assert_eq!(NameKey::fold("\tСбер"), "сбер");
    assert_eq!(NameKey::fold("Т Банк"), "т банк");
    assert_ne!(NameKey::fold("Т Банк"), NameKey::fold("ТБанк"));
    assert_ne!(NameKey::fold("Т  Банк"), NameKey::fold("Т Банк"));
}

#[test]
fn otherNamesStayApart() {
    assert_ne!(NameKey::fold("Отпуск"), NameKey::fold("Отпуски"));
    assert_ne!(NameKey::fold("Е"), NameKey::fold("Э"));
    assert_eq!(NameKey::fold(""), "");
    assert_eq!(NameKey::fold("   "), "");
}

#[test]
fn aKeyIsItsOwnKey() {
    for name in ["Отпуск", " Ёлка ", "Т-Банк", "Cash", "Лёша и Ёжик", ""] {
        let key = NameKey::fold(name);
        assert_eq!(NameKey::fold(&key), key, "{name}");
    }
}
