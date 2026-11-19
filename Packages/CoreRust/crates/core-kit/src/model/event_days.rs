//! Port of CoreKit/Model/EventDays.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

impl Event {
    /// The event moved to start on `day`; its end follows when it would fall before the start,
    /// keeping its length.
    pub fn starting_on(&self, day: DateOnly) -> Event {
        let mut event = self.clone();
        let length = (civil::day_number(self.end_date) - civil::day_number(self.start_date)).max(0);
        event.start_date = day;
        if event.end_date < day {
            event.end_date = civil::date(civil::day_number(day) + length);
        }
        event
    }

    pub fn ending_on(&self, day: DateOnly) -> Event {
        let mut event = self.clone();
        event.end_date = day.max(self.start_date);
        event
    }
}
