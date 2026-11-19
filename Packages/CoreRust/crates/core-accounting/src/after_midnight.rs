//! Port of CoreAccounting/AfterMidnight.swift.

use core_kit::{CalendarContext, Instant};

/// The small hours: a purchase written between 00:00 and 04:00 is most often last evening's. The
/// entry line offers «Записать за вчера?» and never moves the day by itself.
pub struct AfterMidnight;

impl AfterMidnight {
    /// The offer stands before this hour of the local clock.
    pub const UNTIL_HOUR: i64 = 4;

    /// Whether `now` is in the small hours of the calendar's zone.
    pub fn is_small_hours(now: Instant, calendar: &CalendarContext) -> bool {
        calendar.time_of_day(now).hour < Self::UNTIL_HOUR
    }

    /// Whether to offer «yesterday» for an operation dated `occurred_at`: the clock is in the
    /// small hours and the operation still sits on today's day.
    pub fn offers_yesterday(occurred_at: Instant, now: Instant, calendar: &CalendarContext) -> bool {
        Self::is_small_hours(now, calendar) && calendar.day_of(occurred_at) == calendar.day_of(now)
    }

    /// The moment «yesterday» sets: the last minute of the day before `now`'s day.
    pub fn yesterday_moment(now: Instant, calendar: &CalendarContext) -> Instant {
        calendar.start_of_day(calendar.day_of(now)).adding_seconds(-60)
    }
}
