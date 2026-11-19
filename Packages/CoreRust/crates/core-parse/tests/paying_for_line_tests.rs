//! За кого строкой.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::Uuid;
use core_kit::model::{ParsedInput, ParserVocabulary, PayingForReading, TransactionKind, Way};

fn masha() -> Uuid {
    id("91")
}

fn petya() -> Uuid {
    id("92")
}

fn read(line: &str) -> ParsedInput {
    read_as(line, None)
}

fn read_as(line: &str, kind: Option<TransactionKind>) -> ParsedInput {
    let vocabulary = ParserVocabulary {
        people: vec![entry(masha(), "Маша", &[]), entry(petya(), "Петя", &[])],
        ..ParserVocabulary::default()
    };
    parser_with(vocabulary).parse(line, today(), kind)
}

fn reading(way: Way, person_id: Option<Uuid>, unknown_name: Option<&str>) -> PayingForReading {
    PayingForReading { way, person_id, unknown_name: unknown_name.map(String::from), people: Vec::new() }
}

#[test]
fn forSomebodyInAnyCase() {
    for line in ["ужин 1200 за машу", "за Машу ужин 1200", "ужин за маша 1200"] {
        let result = read(line);
        assert_eq!(result.paying_for, Some(reading(Way::ForSomebody, Some(masha()), None)), "{line}");
        assert_eq!(result.amount, Some(dec("1200")), "{line}");
        assert_eq!(result.note, "ужин", "{line}");
    }
}

#[test]
fn halfWithSomebody() {
    for line in ["пицца 900 пополам с машей", "пицца пополам с Петей 900", "pizza 900 split with маша"]
    {
        let result = read(line);
        assert_eq!(result.paying_for.as_ref().map(|p| p.way), Some(Way::Half), "{line}");
        assert!(result.paying_for.as_ref().and_then(|p| p.person_id).is_some(), "{line}");
    }
    assert_eq!(read("пицца 900 пополам с петей").paying_for.and_then(|p| p.person_id), Some(petya()));
}

#[test]
fn evenlyWithSeveralPeople() {
    for line in [
        "ужин 6000 поровну с машей и петей",
        "ужин поровну с Машей и Петей 6000",
        "dinner 6000 evenly with маша and петя",
    ] {
        let result = read(line);
        assert_eq!(result.paying_for.as_ref().map(|p| p.way), Some(Way::Evenly), "{line}");
        assert_eq!(result.paying_for.as_ref().map(|p| p.people.clone()), Some(vec![masha(), petya()]), "{line}");
        assert_eq!(result.amount, Some(dec("6000")), "{line}");
        assert!(result.note == "ужин" || result.note == "dinner", "{line}");
    }
}

#[test]
fn evenlyWithOnePersonIsHalf() {
    let result = read("ужин 900 поровну с машей");
    assert_eq!(result.paying_for.as_ref().map(|p| p.way), Some(Way::Half));
    assert_eq!(result.paying_for.and_then(|p| p.person_id), Some(masha()));
}

#[test]
fn evenlyBeforeAnUnknownNameIsNotGuessed() {
    let result = read("ужин 900 поровну с машей и олей");
    assert_eq!(result.paying_for.as_ref().map(|p| p.way), Some(Way::Half));
    assert_eq!(result.paying_for.and_then(|p| p.person_id), Some(masha()));
}

#[test]
fn aTreatIsAGift() {
    let result = read("угостил машу кофе 300");
    assert_eq!(result.paying_for, Some(reading(Way::Gift, Some(masha()), None)));
    assert_eq!(result.note, "кофе");
    assert_eq!(read("угостила маше 300").paying_for.and_then(|p| p.person_id), Some(masha()));
}

#[test]
fn anUnknownNameIsOfferedToBeAdded() {
    let result = read("кино 800 пополам с олей");
    assert_eq!(result.paying_for, Some(reading(Way::Half, None, Some("олей"))));
    assert_eq!(result.unknown_person_name.as_deref(), Some("олей"));
}

#[test]
fn zaBeforeAnythingElseIsJustAWord() {
    assert_eq!(read("кофе за 300").paying_for, None);
    assert_eq!(read("кофе за 300").amount, Some(dec("300")));
    assert_eq!(read("аванс за ремонт 5000").paying_for, None);
    assert_eq!(read("штраф 500 за парковку").paying_for, None);
    assert_eq!(read("угостил кофе 300").paying_for, None);
    assert_eq!(read("подарок кофе 300").note, "подарок кофе");
}

#[test]
fn onlyAnExpenseIsPaidForSomebody() {
    assert_eq!(read("+ 5000 за машу").paying_for, None);
    assert_eq!(read_as("1200 за машу", Some(TransactionKind::Income)).paying_for, None);
}
