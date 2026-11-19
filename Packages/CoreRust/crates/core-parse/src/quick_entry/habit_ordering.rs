//! Templates in the order of the owner's habits: what he enters at this part of the day and on
//! this weekday comes first.

use std::collections::HashMap;

use core_kit::kit::name_key::NameKey;
use core_kit::model::Template;
use core_kit::{CalendarContext, Instant, Uuid};

use super::bank_scan::is_ascii_digit_char;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DayPart {
    Night,
    Morning,
    Day,
    Evening,
}

impl DayPart {
    pub fn from_hour(hour: i64) -> DayPart {
        match hour {
            5..=10 => Self::Morning,
            11..=16 => Self::Day,
            17..=22 => Self::Evening,
            _ => Self::Night,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HabitEvent {
    pub label: String,
    pub occurred_at: Instant,
    pub time_zone_id: Option<String>,
}

impl HabitEvent {
    pub fn new(label: &str, occurred_at: Instant) -> Self {
        HabitEvent { label: label.into(), occurred_at, time_zone_id: None }
    }
}

pub struct HabitOrdering;

impl HabitOrdering {
    pub const MEMORY_DAYS: i64 = 180;

    /// The words of a line up to its amount, folded: «Кофе 300» and «кофе ? ₽» are one habit.
    pub fn label(source: &str) -> String {
        let mut words = Vec::new();
        for token in source.split(' ').filter(|t| !t.is_empty()) {
            let has_digit = core_kit::kit::text::characters(token).iter().any(|c| is_ascii_digit_char(c));
            if has_digit || token.starts_with('?') {
                break;
            }
            if ["—", "–", "-", ":"].contains(&token) {
                break;
            }
            words.push(token);
        }
        NameKey::fold(&words.join(" "))
    }

    pub fn scores(
        templates: &[Template],
        history: &[HabitEvent],
        now: Instant,
        calendar: &CalendarContext,
    ) -> HashMap<Uuid, i64> {
        let today = calendar.day_of(now);
        let part = DayPart::from_hour(calendar.time_of_day(now).hour);
        let weekday = calendar.weekday_index(today);
        let oldest = calendar.adding_days(-Self::MEMORY_DAYS, today);
        let mut weights: HashMap<String, i64> = HashMap::new();
        for event in history.iter().filter(|e| e.occurred_at <= now) {
            let zone = event.time_zone_id.as_deref();
            let event_part = DayPart::from_hour(calendar.time_of_day_recorded(event.occurred_at, zone).hour);
            let event_day = calendar.day_of_recorded(event.occurred_at, zone);
            if event_day < oldest {
                continue;
            }
            let same_part = event_part == part;
            let same_weekday = calendar.weekday_index(event_day) == weekday;
            *weights.entry(Self::label(&event.label)).or_default() +=
                if same_part { 2 } else { 0 } + if same_weekday { 1 } else { 0 };
        }
        let mut result = HashMap::new();
        for template in templates {
            result
                .entry(template.id)
                .or_insert_with(|| weights.get(&Self::label(&template.text)).copied().unwrap_or(0));
        }
        result
    }

    pub fn ordered(
        templates: &[Template],
        history: &[HabitEvent],
        now: Instant,
        calendar: &CalendarContext,
    ) -> Vec<Template> {
        let mut live: Vec<Template> = templates.iter().filter(|t| !t.archived).cloned().collect();
        let score = Self::scores(&live, history, now, calendar);
        live.sort_by(|left, right| {
            right
                .pinned
                .cmp(&left.pinned)
                .then_with(|| score.get(&right.id).unwrap_or(&0).cmp(score.get(&left.id).unwrap_or(&0)))
                .then_with(|| right.use_count.cmp(&left.use_count))
                .then_with(|| NameKey::fold(&left.text).cmp(&NameKey::fold(&right.text)))
        });
        live
    }
}
