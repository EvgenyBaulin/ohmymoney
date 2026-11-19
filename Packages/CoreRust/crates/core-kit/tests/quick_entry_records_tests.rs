//! Port of QuickEntryRecordsTests.swift (card data, notes of days, lines for later).
#![allow(non_snake_case)]

mod common;

use std::collections::BTreeSet;

use common::{day, plus};
use core_kit::model::{CardDetails, DayNote, DayNoteStorage, DayNotes, Network, PendingDraft, Problem};
use core_kit::{Instant, MonthKey, Uuid};

fn with_check_digit(body: &str) -> String {
    (0..=9).map(|check| format!("{body}{check}")).find(|n| CardDetails::is_valid(n)).unwrap_or(body.to_string())
}

fn number(n: &str) -> CardDetails {
    CardDetails::new(None, Some(n.to_string()), None, None, None)
}

fn last4(l: &str) -> CardDetails {
    CardDetails::new(Some(l.to_string()), None, None, None, None)
}

fn month(year: i64, month: i64) -> MonthKey {
    MonthKey { year, month }
}

// Card data

#[test]
fn theLastDigitsAreTakenFromTheNumber() {
    let n = with_check_digit("220070123456789");
    let details = number(&n);
    assert_eq!(details.last4.as_deref(), Some(&n[n.len() - 4..]));
    assert!(details.problems().is_empty());
    assert_eq!(details.masked(), Some(format!("•••• {}", &n[n.len() - 4..])));
}

#[test]
fn theNumberIsReadFromWhatTheOwnerTypes() {
    assert_eq!(CardDetails::digits("2200 7012 3456 7890"), "2200701234567890");
    assert_eq!(CardDetails::digits("2200-7012-3456-7890 "), "2200701234567890");
    assert_eq!(number("4111 1111 1111 1111").number.as_deref(), Some("4111111111111111"));
}

#[test]
fn theCheckDigitCatchesASlip() {
    assert!(CardDetails::is_valid("4111111111111111"));
    assert!(!CardDetails::is_valid("4111111111111112"));
    assert!(!CardDetails::is_valid("41111111111"));
    assert!(!CardDetails::is_valid("41111111111111111111"));
    assert!(!CardDetails::is_valid("4111a11111111111"));
    assert_eq!(number("4111111111111112").problems(), vec![Problem::BadNumber]);
}

#[test]
fn onlyTheLastDigitsMakeACardToo() {
    let details = last4("3230");
    assert!(details.problems().is_empty());
    assert_eq!(details.number, None);
    assert_eq!(last4("32a0").problems(), vec![Problem::BadLast4]);
    assert_eq!(last4("323").problems(), vec![Problem::BadLast4]);
}

#[test]
fn theLastDigitsMustAgreeWithTheNumber() {
    let details = CardDetails::new(Some("0000".into()), Some("4111111111111111".into()), None, None, None);
    assert_eq!(details.problems(), vec![Problem::Last4DoesNotMatchNumber]);
}

#[test]
fn theSystemIsFoundByTheFirstDigits() {
    assert_eq!(CardDetails::network_of("2200701234567890"), Some(Network::Mir));
    assert_eq!(CardDetails::network_of("4111111111111111"), Some(Network::Visa));
    assert_eq!(CardDetails::network_of("5555555555554444"), Some(Network::Mastercard));
    assert_eq!(CardDetails::network_of("2221000000000009"), Some(Network::Mastercard));
    assert_eq!(CardDetails::network_of("6759649826438453"), Some(Network::Maestro));
    assert_eq!(CardDetails::network_of("6200000000000005"), Some(Network::Unionpay));
    assert_eq!(CardDetails::network_of("378282246310005"), Some(Network::Amex));
    assert_eq!(CardDetails::network_of("9999999999999999"), None);
    assert_eq!(CardDetails::network_of("4111"), None);
    assert_eq!(number("4111111111111111").network, Some(Network::Visa));
}

#[test]
fn theExpiryIsReadInTheWaysItIsWritten() {
    let may2028 = Some(month(2028, 5));
    assert_eq!(CardDetails::expiry_from("05/28"), may2028);
    assert_eq!(CardDetails::expiry_from("5/2028"), may2028);
    assert_eq!(CardDetails::expiry_from("05.28"), may2028);
    assert_eq!(CardDetails::expiry_from("2028-05"), may2028);
    for bad in ["13/28", "0528", "05/1899", ""] {
        assert_eq!(CardDetails::expiry_from(bad), None, "{bad}");
    }
}

#[test]
fn aCardRunsOutAtTheEndOfItsMonth() {
    let details = CardDetails::new(None, None, None, Some(month(2026, 10)), None);
    assert!(!details.is_expired(day(2026, 10, 31)));
    assert!(details.is_expired(day(2026, 11, 1)));
    assert!(!CardDetails::default().is_expired(day(2099, 1, 1)));
    assert_eq!(CardDetails::new(None, None, None, Some(month(2026, 13)), None).problems(), vec![Problem::BadExpiry]);
}

#[test]
fn thereIsNoPlaceForASecurityCode() {
    let card = CardDetails::new(
        Some("3230".into()),
        Some("4111111111111111".into()),
        Some("A".into()),
        Some(month(2028, 5)),
        None,
    );
    let value = serde_json::to_value(&card).unwrap();
    let keys: BTreeSet<String> = value.as_object().unwrap().keys().cloned().collect();
    let allowed: BTreeSet<String> = ["last4", "number", "holder", "expiry", "network"].map(String::from).into();
    assert!(keys.is_subset(&allowed));
    assert!(!keys.iter().any(|k| k.to_lowercase().contains("cvv") || k.to_lowercase().contains("cvc")));
}

#[test]
fn theCardSurvivesTheArchive() {
    let card = CardDetails::new(
        None,
        Some(with_check_digit("220070123456789")),
        Some("IVAN IVANOV".into()),
        Some(month(2028, 5)),
        None,
    );
    let back: CardDetails = serde_json::from_str(&serde_json::to_string(&card).unwrap()).unwrap();
    assert_eq!(back, card);
}

// Notes of days and lines for later

fn the_day() -> core_kit::DateOnly {
    day(2026, 10, 12)
}

fn now() -> Instant {
    Instant::from_seconds(1_760_000_000)
}

#[test]
fn aNoteIsTrimmedAndKept() {
    let note = DayNote::cleaned(the_day(), "  день рождения мамы \n", now()).unwrap();
    assert_eq!(note.text, "день рождения мамы");
    assert_eq!(note.day, the_day());
}

#[test]
fn anEmptyNoteIsNoNote() {
    assert_eq!(DayNote::cleaned(the_day(), "  \n ", now()), None);
}

#[test]
fn aNoteHasALimit() {
    let note = DayNote::cleaned(the_day(), &"я".repeat(DayNote::MAX_LENGTH + 50), now()).unwrap();
    assert_eq!(note.text.chars().count(), DayNote::MAX_LENGTH);
}

#[test]
fn oneNotePerDayAndAnEmptyTextRemovesIt() {
    let mut notes = DayNotes::default();
    notes.set("первая", the_day(), now());
    notes.set("вторая", the_day(), plus(now(), 60));
    assert_eq!(notes.get(the_day()).map(|n| n.text.as_str()), Some("вторая"));
    assert_eq!(notes.all().len(), 1);
    assert_eq!(notes.set("", the_day(), now()), None);
    assert_eq!(notes.get(the_day()), None);
}

#[test]
fn notesOfAStretchAreInOrder() {
    let mut notes = DayNotes::default();
    notes.set("c", day(2026, 10, 20), now());
    notes.set("a", day(2026, 10, 2), now());
    notes.set("b", day(2026, 10, 12), now());
    notes.set("out", day(2026, 11, 1), now());
    let found: Vec<String> = notes.notes_in(day(2026, 10, 1), day(2026, 10, 31)).into_iter().map(|n| n.text).collect();
    assert_eq!(found, ["a", "b", "c"]);
}

#[test]
fn twoRowsOfOneDayKeepTheLaterOne() {
    let older = DayNote::cleaned(the_day(), "старая", now()).unwrap();
    let newer = DayNote::cleaned(the_day(), "новая", plus(now(), 5)).unwrap();
    let text = |notes: DayNotes| notes.get(the_day()).map(|n| n.text.clone());
    assert_eq!(text(DayNotes::new(vec![newer.clone(), older.clone()])).as_deref(), Some("новая"));
    assert_eq!(text(DayNotes::new(vec![older, newer])).as_deref(), Some("новая"));
}

#[test]
fn theStoredNamesAreFixed() {
    assert_eq!(DayNoteStorage::TABLE, "day_notes");
    assert_eq!(PendingDraft::TABLE_NAME, "pending_drafts");
    assert_eq!(PendingDraft::CSV_COLUMNS, ["id", "text", "created_at", "resolved_at"]);
}

#[test]
fn aDraftIsAWaitingLine() {
    let draft = PendingDraft::new(Uuid::new_v4(), " ужин с Машей, потом дописать ", now(), None).unwrap();
    assert!(draft.is_waiting());
    assert_eq!(draft.text, "ужин с Машей, потом дописать");
    assert_eq!(PendingDraft::new(Uuid::new_v4(), "   ", now(), None), None);
}

#[test]
fn aDraftSurvivesTheArchive() {
    let draft = PendingDraft::new(Uuid::new_v4(), "кофе", now(), Some(plus(now(), 9))).unwrap();
    let back: PendingDraft = serde_json::from_str(&serde_json::to_string(&draft).unwrap()).unwrap();
    assert_eq!(back, draft);
    assert!(!back.is_waiting());
}
