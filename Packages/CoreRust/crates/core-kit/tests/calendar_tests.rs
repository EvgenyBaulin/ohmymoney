//! Port of CoreKitTests/CalendarTests.swift — «Days and months are resolved in an explicit time zone».
#![allow(non_snake_case)]

mod common;
use common::*;
use core_kit::{CalendarContext, DateOnly, MonthKey, TimeOfDay};

#[test]
fn isoRoundTrip() {
    let parsed = DateOnly::from_iso("2026-09-17");
    assert_eq!(parsed, Some(day(2026, 9, 17)));
    assert_eq!(parsed.map(|d| d.iso()).as_deref(), Some("2026-09-17"));
    assert_eq!(DateOnly::from_iso("2026-13-01"), None);
}

#[test]
fn monthsWrapAroundTheYear() {
    let december = MonthKey::new(2026, 12);
    assert_eq!(december.next(), MonthKey::new(2027, 1));
    assert_eq!(MonthKey::new(2026, 1).previous(), MonthKey::new(2025, 12));
    assert_eq!(december.first_day(), day(2026, 12, 1));
}

#[test]
fn daysInMonthFollowTheCalendar() {
    let context = CalendarContext::utc();
    assert_eq!(context.days_in_month(MonthKey::new(2026, 2)), 28);
    assert_eq!(context.days_in_month(MonthKey::new(2028, 2)), 29);
    assert_eq!(context.days_in_month(MonthKey::new(2026, 9)), 30);
}

#[test]
fn weekdayIndexStartsOnMonday() {
    let context = CalendarContext::utc();
    assert_eq!(context.weekday_index(day(2026, 9, 14)), 1);
    assert_eq!(context.weekday_index(day(2026, 9, 20)), 7);
}

#[test]
fn dayBoundaryFollowsTheGivenZone() {
    let moscow = CalendarContext::moscow();
    let utc = CalendarContext::utc();
    let instant = plus(utc.start_of_day(day(2026, 9, 17)), 22 * 3600 + 1800);
    assert_eq!(utc.day_of(instant), day(2026, 9, 17));
    assert_eq!(moscow.day_of(instant), day(2026, 9, 18));
}

#[test]
fn aMomentOfADayAndATime() {
    let moscow = CalendarContext::moscow();
    let today = day(2026, 9, 26);
    let moment = moscow.moment(today, 9, 30);
    assert_eq!(moment, plus(CalendarContext::utc().start_of_day(today), 6 * 3600 + 1800));
    assert_eq!(moscow.day_of(moment), today);
    assert_eq!(moscow.moment(today, 0, 0), moscow.start_of_day(today));
    let late = moscow.moment(today, 23, 59);
    assert_eq!(moscow.day_of(late), today);
    assert!(late < moscow.start_of_day(day(2026, 9, 27)));
}

#[test]
fn timeOfDayRoundTrip() {
    let moscow = CalendarContext::moscow();
    let today = day(2026, 9, 26);
    for hour in [0, 7, 12, 23] {
        for minute in [0, 5, 59] {
            let moment = moscow.moment(today, hour, minute);
            assert_eq!(moscow.time_of_day(moment), TimeOfDay::new(hour, minute));
        }
    }
    let with_seconds = plus(moscow.moment(today, 14, 5), 23);
    assert_eq!(moscow.time_of_day(with_seconds), TimeOfDay::new(14, 5));
    assert_eq!(TimeOfDay::new(25, -3), TimeOfDay::new(23, 0));
}
