//! Возврат денег: «от кого» и слова маркеров.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::model::{ParsedRole, ParsedToken, TransactionKind};

fn token(role: ParsedRole, text: &str) -> ParsedToken {
    ParsedToken { role, text: text.into() }
}

#[test]
fn moneyBackReadsFromWhom() {
    let result = parse("возврат денег 1700 от Ани");
    assert_eq!(result.kind, TransactionKind::Reimbursement);
    assert_eq!(result.amount, Some(dec("1700")));
    assert_eq!(result.person_id, Some(anya()));
    assert!(result.note.is_empty());
}

#[test]
fn moneyBackReadsFromInEnglish() {
    let result = parse("money back 1700 from Anya");
    assert_eq!(result.kind, TransactionKind::Reimbursement);
    assert_eq!(result.person_id, Some(anya()));
    assert!(result.note.is_empty());
}

#[test]
fn moneyBackChosenInThePanelReadsFrom() {
    let result = parser().parse("1700 от Ани", today(), Some(TransactionKind::Reimbursement));
    assert_eq!(result.person_id, Some(anya()));
    assert!(result.note.is_empty());
    let purchase = parser().parse("1700 от Ани", today(), Some(TransactionKind::Expense));
    assert_eq!(purchase.person_id, None);
    assert_eq!(purchase.note, "от Ани");
}

#[test]
fn forStillWorksForMoneyBack() {
    let result = parse("возврат денег 1700 для Ани");
    assert_eq!(result.kind, TransactionKind::Reimbursement);
    assert_eq!(result.person_id, Some(anya()));
}

#[test]
fn fromIsANoteWordOfAPurchase() {
    let result = parse("торт 900 от Ани");
    assert_eq!(result.kind, TransactionKind::Expense);
    assert_eq!(result.person_id, None);
    assert_eq!(result.for_whom, None);
    assert_eq!(result.note, "торт от Ани");
}

#[test]
fn fromIsANoteWordOfIncome() {
    let result = parse("+500 gift from John");
    assert_eq!(result.kind, TransactionKind::Income);
    assert_eq!(result.person_id, None);
    assert_eq!(result.note, "gift from John");
}

#[test]
fn anUnknownNameBehindFrom() {
    let result = parse("возврат денег 300 от Пети");
    assert_eq!(result.kind, TransactionKind::Reimbursement);
    assert_eq!(result.person_id, None);
    assert_eq!(result.unknown_person_name.as_deref(), Some("Пети"));
    assert_eq!(result.unknown_person_phrase.as_deref(), Some("от Пети"));
}

#[test]
fn tokensKeepTheirMarkers() {
    assert!(parse("+5000 для мамы").tokens.contains(&token(ParsedRole::ForWhom, "для мамы")));
    assert!(parse("+5000 для моей Маши").tokens.contains(&token(ParsedRole::Person, "для моей Маши")));
    assert!(parse("+5000 в Пятёрочке").tokens.contains(&token(ParsedRole::Place, "в Пятёрочке")));
    assert!(parse("5000 цель Квартира").tokens.contains(&token(ParsedRole::Goal, "цель Квартира")));
    assert!(parse("+5000 в День рождения").tokens.contains(&token(ParsedRole::Event, "в День рождения")));
    assert!(parse("+5000 Пятёрочка").tokens.contains(&token(ParsedRole::Place, "Пятёрочка")));
}
