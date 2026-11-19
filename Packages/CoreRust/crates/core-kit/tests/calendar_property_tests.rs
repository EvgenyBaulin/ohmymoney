//! Port of CoreKitTests/CalendarPropertyTests.swift — «Days in a time zone against plain day counting».
#![allow(non_snake_case)]

mod common;
use common::*;
use core_kit::{CalendarContext, DateOnly, MonthKey, Zone};

const ZONES: [&str; 12] = [
    "UTC",
    "Europe/Moscow",
    "Europe/Berlin",
    "America/New_York",
    "America/Sao_Paulo",
    "America/Havana",
    "Asia/Beirut",
    "America/Santiago",
    "Australia/Lord_Howe",
    "Asia/Tehran",
    "America/Asuncion",
    "Pacific/Apia",
];

fn calendar(zone: &str) -> CalendarContext {
    CalendarContext::in_zone(Zone::from_identifier(zone).unwrap_or_else(|| panic!("{zone}")))
}

#[test]
fn aDayIsItsFirstNoonAndLastMoment() {
    for zone in ZONES {
        let calendar = calendar(zone);
        let first = plain::number(day(2011, 1, 1));
        let last = plain::number(day(2027, 12, 31));
        let skipped = day(2011, 12, 30);
        for number in first..=last {
            let today = plain::day(number);
            if zone == "Pacific/Apia" && today == skipped {
                continue;
            }
            let next = plain::day(number + 1);
            let start = calendar.start_of_day(today);
            assert_eq!(calendar.day_of(start), today, "{zone} {today}");
            assert_ne!(calendar.day_of(start.adding_millis(-1)), today, "{zone} {today}");
            assert_eq!(calendar.day_of(calendar.noon(today)), today, "{zone} {today}");
            assert_eq!(calendar.day_of(calendar.end_of_day(today)), today, "{zone} {today}");
            if !(zone == "Pacific/Apia" && next == skipped) {
                assert_eq!(calendar.end_of_day(today).adding_millis(1), calendar.start_of_day(next), "{zone} {today}");
            }
        }
    }
}

#[test]
fn daysMonthsAndWeekdays() {
    for zone in ZONES {
        let calendar = calendar(zone);
        let mut state: u64 = 2_026;
        let mut below = |bound: i64| -> i64 {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            ((state >> 33) % bound as u64) as i64
        };
        let first = plain::number(day(2011, 1, 1));
        let skipped = plain::number(day(2011, 12, 30));
        for _ in 0..3_000 {
            let number = first + below(5_000);
            let today = plain::day(number);
            let shift = below(801) - 400;
            if zone == "Pacific/Apia" && number.min(number + shift) <= skipped && skipped <= number.max(number + shift)
            {
                continue;
            }
            assert_eq!(calendar.adding_days(shift, today), plain::day(number + shift), "{zone} {today} + {shift}");
            assert_eq!(calendar.weekday_index(today), plain::weekday(number), "{zone} {today}");
            assert_eq!(calendar.days_in_month(today.month_key()), plain::length(today.month_key()), "{zone}");
        }
    }
}

/// Plain day counting: day numbers from 1 January of year 1 (a Monday).
mod plain {
    use super::*;

    pub fn is_leap(year: i64) -> bool {
        year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
    }

    pub fn length(month: MonthKey) -> i64 {
        match month.month {
            2 => {
                if is_leap(month.year) {
                    29
                } else {
                    28
                }
            }
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    }

    pub fn number(day: DateOnly) -> i64 {
        let years = day.year - 1;
        let mut count = years * 365 + years / 4 - years / 100 + years / 400;
        for month in 1..day.month {
            count += length(MonthKey::new(day.year, month));
        }
        count + day.day - 1
    }

    pub fn day(number: i64) -> DateOnly {
        let mut year = 1 + number / 366;
        while self::number(DateOnly::new(year + 1, 1, 1)) <= number {
            year += 1;
        }
        let mut rest = number - self::number(DateOnly::new(year, 1, 1));
        let mut month = 1;
        while rest >= length(MonthKey::new(year, month)) {
            rest -= length(MonthKey::new(year, month));
            month += 1;
        }
        DateOnly::new(year, month, rest + 1)
    }

    pub fn weekday(number: i64) -> i64 {
        number % 7 + 1
    }
}
