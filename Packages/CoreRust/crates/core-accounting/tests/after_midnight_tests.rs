//! Port of CoreAccountingTests/AfterMidnightTests.swift: «записать за вчера?». The small hours
//! are fixed to Moscow, UTC+3, so the tests do not depend on the zone of the machine.
#![allow(non_snake_case)]

use core_accounting::after_midnight::AfterMidnight;
use core_kit::{CalendarContext, DateOnly, Instant, TimeOfDay};

fn local(calendar: &CalendarContext, iso: &str, hour: i64, minute: i64) -> Instant {
    calendar.start_of_day(DateOnly::from_iso(iso).unwrap()).adding_seconds(hour * 3600 + minute * 60)
}

#[test]
fn theSmallHoursAreMidnightUntilFour() {
    let c = CalendarContext::moscow();
    assert!(AfterMidnight::is_small_hours(local(&c, "2026-11-17", 0, 0), &c));
    assert!(AfterMidnight::is_small_hours(local(&c, "2026-11-17", 3, 59), &c));
    assert!(!AfterMidnight::is_small_hours(local(&c, "2026-11-17", 4, 0), &c));
    assert!(!AfterMidnight::is_small_hours(local(&c, "2026-11-17", 23, 59), &c));
}

#[test]
fn theOfferStandsWhileTheOperationIsOnTodaysDay() {
    let c = CalendarContext::moscow();
    let now = local(&c, "2026-11-17", 0, 30);
    assert!(AfterMidnight::offers_yesterday(now, now, &c));
    // Once yesterday is set, or any other day, there is nothing to offer.
    let yesterday = AfterMidnight::yesterday_moment(now, &c);
    assert!(!AfterMidnight::offers_yesterday(yesterday, now, &c));
    assert!(!AfterMidnight::offers_yesterday(local(&c, "2026-11-10", 12, 0), now, &c));
    // In the daytime the offer is never made.
    let noon = local(&c, "2026-11-17", 12, 0);
    assert!(!AfterMidnight::offers_yesterday(noon, noon, &c));
}

#[test]
fn yesterdayIsTheLastMinuteOfTheDayBefore() {
    let c = CalendarContext::moscow();
    let now = local(&c, "2026-11-17", 0, 5);
    let moment = AfterMidnight::yesterday_moment(now, &c);
    assert_eq!(c.day_of(moment), DateOnly::from_iso("2026-11-16").unwrap());
    assert_eq!(c.time_of_day(moment), TimeOfDay::new(23, 59));
    // The calendar day of «now» itself is not moved by the offer.
    assert_eq!(c.day_of(now), DateOnly::from_iso("2026-11-17").unwrap());
}

#[test]
fn theFirstOfTheMonthHasYesterdayInThePreviousMonth() {
    let c = CalendarContext::moscow();
    let now = local(&c, "2026-12-01", 1, 0);
    let moment = AfterMidnight::yesterday_moment(now, &c);
    assert_eq!(c.day_of(moment), DateOnly::from_iso("2026-11-30").unwrap());
}
