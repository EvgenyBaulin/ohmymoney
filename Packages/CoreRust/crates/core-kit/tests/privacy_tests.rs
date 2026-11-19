//! Port of PrivacyTests.swift. Synthetic data only.
#![allow(non_snake_case)]

use std::collections::{BTreeMap, BTreeSet};

use core_kit::Instant;
use core_kit::model::{PrivacyEvent, PrivacyJournal, PrivacyJournalEntry, PrivacySettings, UnlockMethod};

const NOW: Instant = Instant::from_seconds(1_800_000_000);

fn entry(days_ago: i64, event: PrivacyEvent) -> PrivacyJournalEntry {
    PrivacyJournalEntry::new(NOW.adding_seconds(-days_ago * 86_400), event)
}

// Settings

#[test]
fn everyKeyReadsItsDefaultWhenAbsent() {
    let settings = PrivacySettings::from_stored_values(&BTreeMap::new());
    assert!(settings.auto_hide_on_capture);
    assert!(!settings.read_only);
    assert_eq!(settings.journal_days, 365);
    assert_eq!(settings, PrivacySettings::default());
}

#[test]
fn storedTextsRoundTripAndUnreadableOnesGiveTheDefault() {
    let changed = PrivacySettings::new(false, true, 30);
    assert_eq!(PrivacySettings::from_stored_values(&changed.stored_values()), changed);
    let broken: BTreeMap<String, String> = [
        (PrivacySettings::AUTO_HIDE_ON_CAPTURE_KEY, "maybe"),
        (PrivacySettings::READ_ONLY_KEY, ""),
        (PrivacySettings::JOURNAL_DAYS_KEY, "a year"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    assert_eq!(PrivacySettings::from_stored_values(&broken), PrivacySettings::default());
}

#[test]
fn theDaysOfTheJournalStayInsideTheirRange() {
    assert_eq!(PrivacySettings::new(true, false, 0).journal_days, 1);
    assert_eq!(PrivacySettings::new(true, false, -5).journal_days, 1);
    assert_eq!(PrivacySettings::new(true, false, 100_000).journal_days, 3650);
    assert_eq!(PrivacySettings::STORAGE_KEYS.iter().collect::<BTreeSet<_>>().len(), 3);
}

// Entries

#[test]
fn everyEventHasATokenThatReadsBack() {
    let mut events = vec![
        PrivacyEvent::Opened,
        PrivacyEvent::Locked,
        PrivacyEvent::HiddenShown,
        PrivacyEvent::ExportedCopy,
        PrivacyEvent::ReadOnlyOn,
        PrivacyEvent::ReadOnlyOff,
    ];
    for &method in UnlockMethod::ALL {
        events.push(PrivacyEvent::Unlocked { method });
    }
    for event in &events {
        assert_eq!(PrivacyEvent::from_token(&event.token()).as_ref(), Some(event), "{}", event.token());
    }
    let tokens: BTreeSet<String> = events.iter().map(PrivacyEvent::token).collect();
    assert_eq!(tokens.len(), events.len(), "no two events share a token");
    assert_eq!(PrivacyEvent::from_token("unlocked:face"), None);
    assert_eq!(PrivacyEvent::from_token("somethingNew"), None);
}

#[test]
fn aLineIsJSONWithSortedKeysAndNoAmountOrName() {
    let line = PrivacyJournal::line(&PrivacyJournalEntry::new(
        Instant::from_seconds(1_800_000_000),
        PrivacyEvent::Unlocked { method: UnlockMethod::TouchID },
    ));
    assert_eq!(line, r#"{"at":"2027-01-15T08:00:00Z","event":"unlocked:touchID"}"#);
    assert!(!line.contains('\n'));
}

#[test]
fn aLineRoundTripsToTheSecond() {
    let entry = PrivacyJournalEntry::new(Instant::from_millis(1_800_000_000_750), PrivacyEvent::HiddenShown);
    let line = PrivacyJournal::line(&entry);
    assert_eq!(PrivacyJournal::entries(&line), vec![entry.clone()]);
    assert_eq!(entry.at.seconds(), 1_800_000_000);
}

#[test]
fn aTornOrUnknownLineIsSkippedAndTheRestStillReads() {
    let good = PrivacyJournal::line(&entry(1, PrivacyEvent::Opened));
    let later = PrivacyJournal::line(&entry(0, PrivacyEvent::Locked));
    let text = format!(
        "{good}\n{}\n{}\n{later}\n",
        r#"{"at":"2027-01-15T08:0"#, r#"{"at":"2027-01-15T08:00:00Z","event":"fromTheFuture"}"#
    );
    let read: Vec<PrivacyEvent> = PrivacyJournal::entries(&text).into_iter().map(|e| e.event).collect();
    assert_eq!(read, vec![PrivacyEvent::Opened, PrivacyEvent::Locked]);
    assert!(PrivacyJournal::entries("").is_empty());
}

// Keeping

#[test]
fn aLineOlderThanTheDaysKeptGoesAndTheRestStayInOrder() {
    let entries = [
        entry(400, PrivacyEvent::Opened),
        entry(366, PrivacyEvent::Locked),
        entry(300, PrivacyEvent::Opened),
        entry(10, PrivacyEvent::ExportedCopy),
        entry(0, PrivacyEvent::Opened),
    ];
    let kept = PrivacyJournal::kept(&entries, NOW, PrivacySettings::DEFAULT_JOURNAL_DAYS);
    assert_eq!(kept.len(), 3);
    let events: Vec<PrivacyEvent> = kept.iter().map(|e| e.event).collect();
    assert_eq!(events, vec![PrivacyEvent::Opened, PrivacyEvent::ExportedCopy, PrivacyEvent::Opened]);
    assert!(kept.windows(2).all(|pair| pair[0].at <= pair[1].at));
}

#[test]
fn theLineOfTheLastKeptDayStaysAndTheNextOneGoes() {
    let edge = PrivacyJournalEntry::new(PrivacyJournal::cutoff(NOW, 365), PrivacyEvent::Opened);
    let beyond = PrivacyJournalEntry::new(PrivacyJournal::cutoff(NOW, 365).adding_seconds(-1), PrivacyEvent::Opened);
    assert_eq!(PrivacyJournal::kept(&[edge.clone(), beyond], NOW, 365), vec![edge]);
}

#[test]
fn theDaysKeptFollowTheSettingAndAreClamped() {
    let entries = [entry(40, PrivacyEvent::Opened), entry(5, PrivacyEvent::Opened)];
    assert_eq!(PrivacyJournal::kept(&entries, NOW, 30).len(), 1);
    assert_eq!(PrivacyJournal::kept(&entries, NOW, 90).len(), 2);
    assert!(PrivacyJournal::kept(&entries, NOW, 0).is_empty(), "a day at the least");
}
