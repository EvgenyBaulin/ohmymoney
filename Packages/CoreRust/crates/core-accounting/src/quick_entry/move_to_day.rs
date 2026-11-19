//! Port of CoreAccounting/QuickEntry/MoveToDay.swift.

use core_kit::model::Transaction;
use core_kit::{CalendarContext, CurrencyCode, DateOnly, Instant};

/// What dragging an operation to another day of the spending calendar does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MovePlan {
    pub from_day: DateOnly,
    pub to_day: DateOnly,
    /// The same clock time on the new day, in the zone the operation was recorded in.
    pub occurred_at: Instant,
    pub changes_month: bool,
    pub needs_rate_of_new_day: bool,
    pub is_ahead: bool,
}

pub struct MoveToDay;

impl MoveToDay {
    /// The move, or `None` when the operation is already on that day.
    pub fn plan(
        transaction: &Transaction,
        day: DateOnly,
        today: DateOnly,
        calendar: &CalendarContext,
    ) -> Option<MovePlan> {
        let zone_id = transaction.time_zone_id.as_deref();
        let from = calendar.day_of_recorded(transaction.occurred_at, zone_id);
        if from == day {
            return None;
        }
        let clock = calendar.time_of_day_recorded(transaction.occurred_at, zone_id);
        let zone = CalendarContext::in_zone(calendar.zone_recorded_in(zone_id));
        let protected_rate = transaction.rate_source.is_some_and(|s| s.is_protected());
        Some(MovePlan {
            from_day: from,
            to_day: day,
            occurred_at: zone.moment(day, clock.hour, clock.minute),
            changes_month: from.month_key() != day.month_key(),
            needs_rate_of_new_day: transaction.currency != CurrencyCode::rub() && !protected_rate,
            is_ahead: day > today,
        })
    }
}
