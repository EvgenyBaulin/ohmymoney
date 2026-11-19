//! The rule of keeping copies (day, week, month), the plan of freeing space, and the weekly
//! check of the database.
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeMap, BTreeSet};

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use common::SplitMix64;
use core_archive::backups::{
    BackupCalendar, BackupEntry, BackupKind, backup_space, backup_thinning, integrity_schedule,
};
use core_kit::kit::date_only::civil;
use core_kit::{Instant, Zone};

fn calendar() -> BackupCalendar {
    BackupCalendar::new(Zone::from_identifier("Europe/Moscow").unwrap(), 2, 4)
}

fn date(y: i32, m: u32, d: u32, h: u32, min: u32) -> Instant {
    let local =
        NaiveDateTime::new(NaiveDate::from_ymd_opt(y, m, d).unwrap(), NaiveTime::from_hms_opt(h, min, 0).unwrap());
    Instant::from_seconds(calendar().zone.utc_seconds(local))
}

/// Noon of 2026-10-20, Moscow.
fn now() -> Instant {
    date(2026, 10, 20, 12, 0)
}

fn days_ago(ago: i64, hour: u32) -> Instant {
    let day = civil::shift(calendar().day_of(now()), -ago);
    date(day.year as i32, day.month as u32, day.day as u32, hour, 0)
}

fn entry(id: &str, ago: i64, hour: u32, kind: BackupKind, verified: bool, bytes: i64) -> BackupEntry {
    BackupEntry { id: id.into(), moment: days_ago(ago, hour), kind, is_verified: verified, bytes }
}

fn change(id: &str, ago: i64, hour: u32) -> BackupEntry {
    entry(id, ago, hour, BackupKind::Change, true, 1_000)
}

fn of_kind(id: &str, ago: i64, hour: u32, kind: BackupKind) -> BackupEntry {
    entry(id, ago, hour, kind, true, 1_000)
}

fn sized(id: &str, ago: i64, kind: BackupKind, bytes: i64) -> BackupEntry {
    entry(id, ago, 10, kind, true, bytes)
}

fn deleted(entries: &[BackupEntry]) -> BTreeSet<String> {
    backup_thinning::deletions(entries, now(), &calendar()).into_iter().map(|e| e.id).collect()
}

fn set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

fn age_in_days(entry: &BackupEntry) -> i64 {
    calendar().days_between(entry.moment, now())
}

fn newest_first(entries: &[BackupEntry]) -> Vec<BackupEntry> {
    let mut sorted = entries.to_vec();
    sorted.sort_by(backup_thinning::newer);
    sorted
}

#[test]
fn everyCopyOfTodayStays() {
    let copies: Vec<BackupEntry> = (0..12).map(|h| change(&format!("t{h}"), 0, h)).collect();
    assert!(deleted(&copies).is_empty());
}

#[test]
fn theLastWeekKeepsTheLatestOfEachDay() {
    let copies = [change("a", 1, 9), change("b", 1, 18), change("c", 3, 8), change("d", 3, 9)];
    assert_eq!(deleted(&copies), set(&["a", "c"]));
}

#[test]
fn thePastYearKeepsTheLatestOfEachWeek() {
    // 2026-10-05 is a Monday, 15 days ago: Monday to Sunday (9 days ago) is one week, and Sunday
    // 4 Oct (16 days ago) is the week before.
    let copies = [change("mon", 15, 10), change("tue", 14, 10), change("sun", 9, 10), change("prev", 16, 10)];
    let gone = deleted(&copies);
    assert!(gone.contains("mon") && gone.contains("tue"));
    assert!(!gone.contains("sun") && !gone.contains("prev"));
}

#[test]
fn olderThanAYearKeepsTheLatestOfEachMonth() {
    let copies = [change("x1", 500, 10), change("x2", 499, 10), change("x3", 470, 10)];
    let gone = deleted(&copies);
    let month = |e: &BackupEntry| calendar().day_of(e.moment).month;
    let months: BTreeSet<i64> = copies.iter().map(month).collect();
    for m in months {
        let of_month: Vec<BackupEntry> = copies.iter().filter(|e| month(e) == m).cloned().collect();
        let kept: Vec<&BackupEntry> = of_month.iter().filter(|e| !gone.contains(&e.id)).collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].id, newest_first(&of_month)[0].id);
    }
}

#[test]
fn aCopyBeforeAnUpdateIsNeverDeleted() {
    let copies: Vec<BackupEntry> =
        (0..5).map(|i| of_kind(&format!("u{i}"), 400 + i, 10, BackupKind::BeforeUpdate)).collect();
    assert!(deleted(&copies).is_empty());
}

/// The copy of the morning is not pushed out by the copies after changes of the evening.
#[test]
fn theCopyOfTheDayKeepsItsPlaceAgainstTheCopiesAfterChanges() {
    let mut copies = vec![of_kind("daily", 3, 9, BackupKind::Daily)];
    copies.extend((10..=22).map(|h| change(&format!("change{h}"), 3, h)));
    let gone = deleted(&copies);
    assert!(!gone.contains("daily"));
    assert_eq!(gone, (10..=21).map(|h| format!("change{h}")).collect());
}

#[test]
fn theCopiesOfTheDayAreThinnedAmongThemselves() {
    let copies = [
        of_kind("d1", 3, 6, BackupKind::Daily),
        of_kind("d2", 3, 15, BackupKind::Daily),
        of_kind("w1", 40, 6, BackupKind::Daily),
        of_kind("w2", 47, 6, BackupKind::Daily),
        change("o1", 40, 7),
        change("o2", 47, 7),
    ];
    let gone = deleted(&copies);
    assert!(gone.contains("d1") && !gone.contains("d2"));
    // Dailies in different weeks each keep their week; so do the others of those weeks.
    assert!(!gone.contains("w1") && !gone.contains("w2"));
    assert!(!gone.contains("o1") && !gone.contains("o2"));
}

#[test]
fn aCopyIsNotDeletedWhileANewerOneIsNotVerified() {
    let copies = [entry("new", 2, 20, BackupKind::Change, false, 1_000), change("mid", 2, 12), change("old", 2, 8)];
    assert!(deleted(&copies).is_empty());
    let fine: Vec<BackupEntry> = copies.iter().map(|c| BackupEntry { is_verified: true, ..c.clone() }).collect();
    assert_eq!(deleted(&fine), set(&["mid", "old"]));
}

#[test]
fn anUnverifiedCopyIsNeverDeleted() {
    let copies = [change("a", 3, 20), entry("bad", 3, 10, BackupKind::Change, false, 1_000)];
    assert!(!deleted(&copies).contains("bad"));
}

/// Years of synthetic copies: the invariants of the rule, on many random histories.
#[test]
fn propertiesHoldOverYearsOfCopies() {
    let mut random = SplitMix64::new(20_261_020);
    let kinds = [
        BackupKind::Change,
        BackupKind::Change,
        BackupKind::Change,
        BackupKind::Daily,
        BackupKind::BeforeUpdate,
        BackupKind::BeforeRestore,
        BackupKind::BeforeImport,
    ];
    for round in 0..60 {
        let mut copies = Vec::new();
        let count = random.next() % 700 + 20;
        for index in 0..count {
            let ago = (random.next() % 1_100) as i64;
            let hour = (random.next() % 24) as u32;
            let kind = kinds[(random.next() % kinds.len() as u64) as usize];
            let verified = !random.next().is_multiple_of(40);
            copies.push(entry(&format!("r{round}-{index}"), ago, hour, kind, verified, 1_000));
        }
        let gone = deleted(&copies);
        let by_id: BTreeMap<String, BackupEntry> = copies.iter().map(|c| (c.id.clone(), c.clone())).collect();
        let sorted = newest_first(&copies);
        for id in &gone {
            let copy = &by_id[id];
            assert_ne!(copy.kind, BackupKind::BeforeUpdate);
            assert!(copy.is_verified);
            assert!(sorted.iter().take_while(|e| &e.id != id).all(|e| e.is_verified));
        }
        for copy in copies.iter().filter(|c| age_in_days(c) <= 0) {
            assert!(!gone.contains(&copy.id));
        }
        if let Some(newest) = sorted.iter().find(|e| e.kind != BackupKind::BeforeUpdate) {
            assert!(!gone.contains(&newest.id));
        }
        // The week keeps the latest verified copy of every day, of the copies of the day and of
        // the others each on its own.
        let kept: Vec<BackupEntry> = copies.iter().filter(|c| !gone.contains(&c.id)).cloned().collect();
        for age in 1..=backup_thinning::DAILY_DAYS {
            for daily in [true, false] {
                let of_day: Vec<BackupEntry> = copies
                    .iter()
                    .filter(|c| {
                        c.kind != BackupKind::BeforeUpdate
                            && c.is_verified
                            && age_in_days(c) == age
                            && (c.kind == BackupKind::Daily) == daily
                    })
                    .cloned()
                    .collect();
                if let Some(latest) = newest_first(&of_day).first() {
                    assert!(kept.contains(latest), "{} of {age} days ago", if daily { "daily" } else { "other" });
                }
            }
        }
        // A copy of the day is still there however old, one a month.
        let old_dailies: Vec<BackupEntry> = copies
            .iter()
            .filter(|c| c.kind == BackupKind::Daily && c.is_verified && age_in_days(c) > backup_thinning::WEEKLY_DAYS)
            .cloned()
            .collect();
        if let Some(latest) = newest_first(&old_dailies).first() {
            assert!(kept.contains(latest));
        }
        // A second pass over what is left has nothing more to delete when nothing is unverified.
        if copies.iter().all(|c| c.is_verified) {
            assert!(deleted(&kept).is_empty());
        }
    }
}

// MARK: Free space

const GIGABYTE: i64 = 1_000_000_000;

#[test]
fn theWarningStartsBelowAGigabyteExactly() {
    assert!(backup_space::is_low(GIGABYTE - 1));
    assert!(!backup_space::is_low(GIGABYTE));
    assert!(!backup_space::is_low(GIGABYTE + 1));
}

#[test]
fn freeingTakesTheOldestChangesFirstThenDailiesOlderThanAYear() {
    let entries = [
        sized("c-new", 0, BackupKind::Change, 100),
        sized("c-mid", 30, BackupKind::Change, 100),
        sized("c-old", 200, BackupKind::Change, 100),
        sized("d-old", 500, BackupKind::Daily, 100),
        sized("d-young", 100, BackupKind::Daily, 100),
        sized("u", 800, BackupKind::BeforeUpdate, 100),
        sized("r", 700, BackupKind::BeforeRestore, 100),
    ];
    let plan = backup_space::free_up(&entries, 0, now(), &calendar());
    assert_eq!(plan.removals.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["c-old", "c-mid", "d-old"]);
    assert!(plan.stays_low);
    assert_eq!(plan.bytes(), 300);
}

#[test]
fn freeingStopsOnceThereIsRoom() {
    let entries = [
        sized("a", 300, BackupKind::Change, 600_000_000),
        sized("b", 200, BackupKind::Change, 600_000_000),
        sized("c", 100, BackupKind::Change, 600_000_000),
        sized("n", 0, BackupKind::Change, 1),
    ];
    let plan = backup_space::free_up(&entries, 500_000_000, now(), &calendar());
    assert_eq!(plan.removals.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["a"]);
    assert!(!plan.stays_low);
}

#[test]
fn nothingToFreeWhenThereIsRoomOrNothingMayGo() {
    let entries = [change("only", 0, 10), of_kind("u", 900, 10, BackupKind::BeforeUpdate)];
    assert!(backup_space::free_up(&entries, GIGABYTE, now(), &calendar()).is_empty());
    let plan = backup_space::free_up(&entries, 10, now(), &calendar());
    assert!(plan.is_empty() && plan.stays_low);
}

#[test]
fn freeingNeverTouchesAnUnverifiedOrAShadowedCopy() {
    let entries =
        [entry("bad", 5, 10, BackupKind::Change, false, 1_000), change("older", 50, 10), change("newest", 0, 10)];
    assert!(backup_space::free_up(&entries, 0, now(), &calendar()).is_empty());
}

#[test]
fn beforeUpdateCleanupLeavesTheNewestAndAnythingUnderAYear() {
    let entries = [
        of_kind("u1", 900, 10, BackupKind::BeforeUpdate),
        of_kind("u2", 500, 10, BackupKind::BeforeUpdate),
        of_kind("u3", 100, 10, BackupKind::BeforeUpdate),
        change("c", 900, 10),
    ];
    let gone = backup_space::before_update_older_than_a_year(&entries, now(), &calendar());
    assert_eq!(gone.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["u1", "u2"]);
    let single = [of_kind("only", 900, 10, BackupKind::BeforeUpdate)];
    assert!(backup_space::before_update_older_than_a_year(&single, now(), &calendar()).is_empty());
}

#[test]
fn manualCleanupKeepsTheNewestUpdateEvenIfEveryUpdateIsOverAYearOld() {
    let entries = [
        of_kind("old", 900, 10, BackupKind::BeforeUpdate),
        of_kind("newest-update", 500, 10, BackupKind::BeforeUpdate),
        of_kind("newer-daily", 1, 10, BackupKind::Daily),
    ];
    let ids = |list: Vec<BackupEntry>| list.into_iter().map(|e| e.id).collect::<Vec<_>>();
    assert_eq!(ids(backup_space::before_update_older_than_a_year(&entries, now(), &calendar())), ["old"]);
    let boundary = [
        of_kind("over-year", 366, 10, BackupKind::BeforeUpdate),
        of_kind("year", 365, 10, BackupKind::BeforeUpdate),
        of_kind("latest", 1, 10, BackupKind::BeforeUpdate),
    ];
    assert_eq!(ids(backup_space::before_update_older_than_a_year(&boundary, now(), &calendar())), ["over-year"]);
}

#[test]
fn theDailyRunIsAtThreeLocal() {
    assert_eq!(backup_space::next_daily_run(now(), &calendar()), date(2026, 10, 21, 3, 0));
    assert_eq!(backup_space::next_daily_run(date(2026, 10, 20, 1, 0), &calendar()), date(2026, 10, 20, 3, 0));
}

// MARK: The weekly check of the database

const CHECK_NOW: Instant = Instant::from_seconds(1_790_000_000);

#[test]
fn neverCheckedIsDue() {
    assert!(integrity_schedule::is_due(None, CHECK_NOW));
}

#[test]
fn aWeekMakesItDueAndLessDoesNot() {
    let week = integrity_schedule::INTERVAL_SECONDS;
    assert!(!integrity_schedule::is_due(Some(CHECK_NOW.adding_seconds(-week + 1)), CHECK_NOW));
    assert!(integrity_schedule::is_due(Some(CHECK_NOW.adding_seconds(-week)), CHECK_NOW));
    assert!(integrity_schedule::is_due(Some(CHECK_NOW.adding_seconds(-week - 1)), CHECK_NOW));
    assert!(!integrity_schedule::is_due(Some(CHECK_NOW), CHECK_NOW));
}

#[test]
fn aCheckFromTheFutureMeansNothing() {
    assert!(integrity_schedule::is_due(Some(CHECK_NOW.adding_seconds(86_400)), CHECK_NOW));
}
