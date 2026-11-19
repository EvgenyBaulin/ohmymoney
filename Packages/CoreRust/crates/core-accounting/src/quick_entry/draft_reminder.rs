//! Port of CoreAccounting/QuickEntry/DraftReminder.swift.

use core_kit::model::PendingDraft;
use core_kit::{CalendarContext, Instant};

/// The evening reminder of lines left for later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DraftReminderLine {
    pub count: i64,
}

pub struct DraftReminder;

impl DraftReminder {
    pub const HOUR: i64 = 21;

    /// The drafts that still wait, the oldest first.
    pub fn waiting(drafts: &[PendingDraft]) -> Vec<PendingDraft> {
        let mut list: Vec<PendingDraft> = drafts.iter().filter(|d| d.is_waiting()).cloned().collect();
        list.sort_by_key(|d| d.created_at);
        list
    }

    /// The row of the day, or `None` before 21:00 and when nothing waits.
    pub fn line(drafts: &[PendingDraft], now: Instant, calendar: &CalendarContext) -> Option<DraftReminderLine> {
        let count = Self::waiting(drafts).len() as i64;
        if count == 0 || calendar.time_of_day(now).hour < Self::HOUR {
            return None;
        }
        Some(DraftReminderLine { count })
    }

    /// The next 21:00 strictly after `now`.
    pub fn next_fire(now: Instant, calendar: &CalendarContext) -> Instant {
        let today = calendar.day_of(now);
        let tonight = calendar.moment(today, Self::HOUR, 0);
        if tonight > now {
            return tonight;
        }
        calendar.moment(calendar.adding_days(1, today), Self::HOUR, 0)
    }
}
