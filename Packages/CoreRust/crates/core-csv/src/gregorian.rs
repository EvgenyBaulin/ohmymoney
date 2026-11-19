//! The calendar `Calendar(identifier: .gregorian)` of Foundation in UTC: Gregorian from
//! 15 October 1582, Julian before it, the way ICU switches over.

use core_kit::DateOnly;
use core_kit::kit::date_only::civil;

/// The fields of one second of the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Components {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
}

/// Days since 1970-01-01 of the first Gregorian day, 1582-10-15.
const CUTOVER: i64 = -141_427;

/// Days since 1970 of the Julian day `year-month-day` (Julian Day Number arithmetic).
fn julian_day_number(year: i64, month: i64, day: i64) -> i64 {
    let a = (14 - month).div_euclid(12);
    let y = year + 4800 - a;
    let m = month + 12 * a - 3;
    let jdn = day + (153 * m + 2) / 5 + 365 * y + y.div_euclid(4) - 32_083;
    jdn - 2_440_588
}

fn julian_date(days: i64) -> (i64, i64, i64) {
    let c = days + 2_440_588 + 32_082;
    let d = (4 * c + 3).div_euclid(1461);
    let e = c - (1461 * d).div_euclid(4);
    let m = (5 * e + 2).div_euclid(153);
    let day = e - (153 * m + 2).div_euclid(5) + 1;
    let month = m + 3 - 12 * (m / 10);
    let year = d - 4800 + m / 10;
    (year, month, day)
}

/// Days since 1970 of a day given by fields; a day past the end of its month runs on into the
/// next ones, as a lenient calendar does.
pub fn day_number(year: i64, month: i64, day: i64) -> i64 {
    let gregorian = civil::day_number(DateOnly::new(year, month, 1)) + day - 1;
    if gregorian >= CUTOVER {
        return gregorian;
    }
    julian_day_number(year, month, 1) + day - 1
}

/// The fields of the second `seconds` after 1970 in UTC.
pub fn components(seconds: i64) -> Components {
    let days = seconds.div_euclid(86_400);
    let rest = seconds.rem_euclid(86_400);
    let (year, month, day) = if days >= CUTOVER {
        let date = civil::date(days);
        (date.year, date.month, date.day)
    } else {
        julian_date(days)
    };
    Components { year, month, day, hour: rest / 3600, minute: rest % 3600 / 60, second: rest % 60 }
}
