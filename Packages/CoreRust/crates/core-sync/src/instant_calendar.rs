//! The calendar `Date.ISO8601FormatStyle` reads and writes a UTC moment with: the Julian calendar
//! before 15 October 1582 and the Gregorian one from that day on, as Foundation's Gregorian
//! calendar does. Reading is lenient the way Foundation is: a month must be 1–12 and a day 1–31,
//! but a day past the end of its month, an hour past 23 or a minute past 59 roll forward.

/// The first day of the Gregorian calendar, 1582-10-15, in days since 1970-01-01.
const GREGORIAN_START: i64 = -141_427;

/// Days from 1970-01-01 to a Gregorian date (H. Hinnant's `days_from_civil`); a day past the end
/// of its month counts on into the next.
fn gregorian_days(year: i64, month: i64, day: i64) -> i64 {
    let shifted_year = if month <= 2 { year - 1 } else { year };
    let era = shifted_year.div_euclid(400);
    let year_of_era = shifted_year - era * 400;
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The count of days of the Julian calendar is `365·y + ⌊y/4⌋ + day of the year`, from the 1st
/// of March of the shifted year; this offset puts 1582-10-05 (Julian) on 1582-10-15 (Gregorian).
const JULIAN_OFFSET: i64 = -719_470;

fn julian_days(year: i64, month: i64, day: i64) -> i64 {
    let shifted_year = if month <= 2 { year - 1 } else { year };
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    365 * shifted_year + shifted_year.div_euclid(4) + day_of_year + JULIAN_OFFSET
}

fn gregorian_date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn julian_date(days: i64) -> (i64, i64, i64) {
    let z = days - JULIAN_OFFSET;
    let cycle = z.div_euclid(1461);
    let day_of_cycle = z - cycle * 1461;
    let year_of_cycle = (day_of_cycle / 365).min(3);
    let day_of_year = day_of_cycle - 365 * year_of_cycle;
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 { shifted_month + 3 } else { shifted_month - 9 };
    let year = cycle * 4 + year_of_cycle + i64::from(month <= 2);
    (year, month, day)
}

/// Seconds since 1970 of `YYYY-MM-DDTHH:MM:SSZ`, read the way Foundation reads it; `None` for a
/// month outside 1–12 or a day outside 1–31.
pub fn seconds(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> Option<i64> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = if (year, month, day) < (1582, 10, 15) {
        julian_days(year, month, day)
    } else {
        gregorian_days(year, month, day)
    };
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

/// The moment as `Date.ISO8601FormatStyle` writes it in UTC, to the whole second (a fraction is
/// dropped toward the past): four digits of the year at least, a minus before a year before 1.
pub fn text(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let in_day = seconds.rem_euclid(86_400);
    let (year, month, day) = if days >= GREGORIAN_START { gregorian_date(days) } else { julian_date(days) };
    let year_text = if year < 0 { format!("-{:04}", -year) } else { format!("{year:04}") };
    format!("{year_text}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", in_day / 3600, in_day % 3600 / 60, in_day % 60)
}
