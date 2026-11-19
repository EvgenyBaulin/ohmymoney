//! Port of EventDaysTests.swift.
#![allow(non_snake_case)]

use core_kit::DateOnly;
use core_kit::kit::date_only::civil;
use core_kit::model::{Event, EventKind};

fn day(day: i64, month: i64) -> DateOnly {
    DateOnly::new(2026, month, day)
}

fn day_of(day: i64, month: i64, year: i64) -> DateOnly {
    DateOnly::new(year, month, day)
}

fn event(start: DateOnly, end: DateOnly) -> Event {
    Event { name: "Trip".into(), kind: EventKind::Trip, start_date: start, end_date: end, ..Default::default() }
}

fn days_between(from: DateOnly, to: DateOnly) -> i64 {
    civil::day_number(to) - civil::day_number(from)
}

#[test]
fn aOneDayEventIsAllowed() {
    let moved = event(day(26, 9), day(30, 9)).ending_on(day(26, 9));
    assert_eq!(moved.start_date, day(26, 9));
    assert_eq!(moved.end_date, day(26, 9));
    assert!(moved.covers(day(26, 9)));
    assert!(!moved.covers(day(27, 9)));
}

#[test]
fn aTwoDayEventIsAllowed() {
    let moved = event(day(26, 9), day(26, 9)).ending_on(day(27, 9));
    assert_eq!(moved.start_date, day(26, 9));
    assert_eq!(moved.end_date, day(27, 9));
    assert!(moved.covers(day(27, 9)));
}

#[test]
fn anEndBeforeTheStartIsTheStart() {
    let moved = event(day(10, 7), day(20, 7)).ending_on(day(1, 7));
    assert_eq!(moved.start_date, day(10, 7));
    assert_eq!(moved.end_date, day(10, 7));
}

#[test]
fn aStartPastTheEndTakesTheEndAlong() {
    let moved = event(day(10, 7), day(20, 7)).starting_on(day(1, 8));
    assert_eq!(moved.start_date, day(1, 8));
    assert_eq!(moved.end_date, day(11, 8));
    // Across the end of a year and a leap day the length is kept too.
    let winter = event(day_of(30, 12, 2027), day_of(2, 1, 2028)).starting_on(day_of(28, 2, 2028));
    assert_eq!(winter.end_date, day_of(2, 3, 2028));
}

#[test]
fn aStartBeforeTheEndKeepsTheEnd() {
    let trip = event(day(10, 7), day(20, 7));
    assert_eq!(trip.starting_on(day(5, 7)).end_date, day(20, 7));
    assert_eq!(trip.starting_on(day(15, 7)).end_date, day(20, 7));
    let one_day = trip.starting_on(day(20, 7));
    assert_eq!(one_day.start_date, day(20, 7));
    assert_eq!(one_day.end_date, day(20, 7));
    assert_eq!(one_day.id, trip.id);
    assert_eq!(one_day.name, trip.name);
}

/// SplitMix64, as the Swift test's dice.
struct EventDice(u64);

impl EventDice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, bound: u64) -> i64 {
        (self.next() % bound) as i64
    }
}

#[test]
fn theEndIsNeverBeforeTheStart() {
    let mut dice = EventDice(0x4556_454E_5444_4159);
    let origin = day_of(1, 1, 2024);
    for _ in 0..2_000 {
        let start = civil::shift(origin, dice.below(1_500));
        let end = civil::shift(start, dice.below(60));
        let mut current = event(start, end);
        for _ in 0..8 {
            let target = civil::shift(origin, dice.below(1_600));
            let before = current.clone();
            if dice.below(2) == 0 {
                current = current.starting_on(target);
                assert_eq!(current.start_date, target);
                if before.end_date < target {
                    assert_eq!(
                        days_between(current.start_date, current.end_date),
                        days_between(before.start_date, before.end_date)
                    );
                } else {
                    assert_eq!(current.end_date, before.end_date);
                }
            } else {
                current = current.ending_on(target);
                assert_eq!(current.start_date, before.start_date);
                assert_eq!(current.end_date, target.max(before.start_date));
            }
            assert!(current.end_date >= current.start_date);
        }
    }
}
