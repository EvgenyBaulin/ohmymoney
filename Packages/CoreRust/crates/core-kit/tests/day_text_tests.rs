//! Port of CoreKitTests/DayTextTests.swift — «A day and a month written as text».
#![allow(non_snake_case)]

mod common;
use common::*;
use core_kit::{CalendarContext, DateOnly, MonthKey};

#[test]
fn everyDayReadsBack() {
    let calendar = CalendarContext::utc();
    let mut today = day(2000, 1, 1);
    let mut count = 0;
    while today.year <= 2030 {
        let text = today.iso();
        assert_eq!(text.len(), 10, "{text}");
        assert_eq!(DateOnly::from_iso(&text), Some(today), "{text}");
        assert_eq!(MonthKey::from_iso(&today.month_key().iso()), Some(today.month_key()), "{text}");
        assert_eq!(MonthKey::from_iso(&text), Some(today.month_key()), "{text}");
        let data = serde_json::to_string(&[today]).unwrap();
        assert_eq!(serde_json::from_str::<Vec<DateOnly>>(&data).ok(), Some(vec![today]));
        today = calendar.adding_days(1, today);
        count += 1;
    }
    assert_eq!(count, 11_323);
}

#[test]
fn textThatIsNotADayIsRefused() {
    for text in [
        "2026-13-01",
        "2026-00-10",
        "2026-09-32",
        "2026-09-00",
        "2026-09",
        "",
        "2026-09-26T10:00",
        "26.09.2026",
        "2026/09/26",
        "2026-09-26-01",
        "year-09-26",
        "2026- 09-26",
    ] {
        assert_eq!(DateOnly::from_iso(text), None, "{text}");
    }
}

#[test]
fn aDayTheCalendarLacksIsKept() {
    let parsed = DateOnly::from_iso("2026-02-30").unwrap();
    assert_eq!(parsed, day(2026, 2, 30));
    assert_eq!(parsed.month_key(), MonthKey::new(2026, 2));
    assert_eq!(parsed.iso(), "2026-02-30");
}
