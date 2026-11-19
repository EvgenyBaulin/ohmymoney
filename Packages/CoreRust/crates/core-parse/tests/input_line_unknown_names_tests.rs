//! Незнакомые имена в строке.
#![allow(non_snake_case)]

mod common;

use common::*;

#[test]
fn anUnknownPlaceComesWithItsMarker() {
    let russian = parse("кофе 300 в Кофемании");
    assert_eq!(russian.unknown_place_name.as_deref(), Some("Кофемании"));
    assert_eq!(russian.unknown_place_phrase.as_deref(), Some("в Кофемании"));
    assert_eq!(russian.note, "кофе");
    let english = parse("lunch 500 at Kofemania.");
    assert_eq!(english.unknown_place_name.as_deref(), Some("Kofemania"));
    assert_eq!(english.unknown_place_phrase.as_deref(), Some("at Kofemania"));
}

#[test]
fn anUnknownPersonComesWithItsMarker() {
    let russian = parse("обед 700 для Пети");
    assert_eq!(russian.unknown_person_name.as_deref(), Some("Пети"));
    assert_eq!(russian.unknown_person_phrase.as_deref(), Some("для Пети"));
    let english = parse("gift 700 For Peter,");
    assert_eq!(english.unknown_person_name.as_deref(), Some("Peter"));
    assert_eq!(english.unknown_person_phrase.as_deref(), Some("For Peter"));
}

#[test]
fn aPossessiveBetweenTheMarkerAndTheNameComesWithThem() {
    let ritz = parse("dinner 3000 at the Ritz");
    assert_eq!(ritz.unknown_place_name.as_deref(), Some("Ritz"));
    assert_eq!(ritz.unknown_place_phrase.as_deref(), Some("at the Ritz"));
    let canteen = parse("обед 500 в нашей столовой");
    assert_eq!(canteen.unknown_place_phrase.as_deref(), Some("в нашей столовой"));
    let petya = parse("подарок 700 для моего Пети");
    assert_eq!(petya.unknown_person_name.as_deref(), Some("Пети"));
    assert_eq!(petya.unknown_person_phrase.as_deref(), Some("для моего Пети"));
}

#[test]
fn aKnownNameHasNoPhrase() {
    let result = parse("coffee 250 at Starbucks для Ани");
    assert_eq!(result.unknown_place_phrase, None);
    assert_eq!(result.unknown_person_phrase, None);
}
