//! The time zone an operation is recorded in and the day it stays on (`transactions.time_zone`).
//! The instant is UTC and never changes; the day and the time of day are read in the zone the
//! device was in when the operation was written, so a trip does not shuffle the days of its
//! spending after the device comes home.

use crate::kit::calendar_context::{CalendarContext, TimeOfDay};
use crate::kit::date_only::DateOnly;
use crate::kit::instant::Instant;
use crate::kit::zone::Zone;

pub struct TravelDay;

impl TravelDay {
    /// The zone of every operation recorded before the zone was kept.
    pub const MOSCOW_ID: &'static str = "Europe/Moscow";

    pub fn moscow_zone() -> Zone {
        Zone::moscow()
    }

    /// What a new operation records: the identifier of the zone of the device. Moscow is
    /// recorded as `None` — the same thing every older operation reads as, so a home database
    /// stays the way it was.
    pub fn recorded_id(zone: &Zone) -> Option<String> {
        if zone.identifier() == Self::MOSCOW_ID { None } else { Some(zone.identifier().to_string()) }
    }

    fn zone(zone_id: Option<&str>) -> Zone {
        zone_id.and_then(Zone::from_identifier).unwrap_or_else(Self::moscow_zone)
    }

    /// The day `instant` is on in the zone `zone_id` names; `None` or an unknown name read as
    /// Moscow.
    pub fn day(instant: Instant, zone_id: Option<&str>) -> DateOnly {
        CalendarContext::in_zone(Self::zone(zone_id)).day_of(instant)
    }

    /// The clock time `instant` shows in the zone `zone_id` names.
    pub fn time_of_day(instant: Instant, zone_id: Option<&str>) -> TimeOfDay {
        CalendarContext::in_zone(Self::zone(zone_id)).time_of_day(instant)
    }
}

impl crate::model::Transfer {
    /// The transfer as it is written now, on a device in `zone`: a new one records that zone; an
    /// edit of `previous` that leaves the moment where it was keeps the zone it was recorded in,
    /// and one that moves the moment is a new date typed on this device.
    pub fn recorded_in(&self, zone: &Zone, previous: Option<&crate::model::Transfer>) -> crate::model::Transfer {
        let mut written = self.clone();
        written.time_zone_id = match previous {
            Some(previous) if previous.occurred_at == self.occurred_at => previous.time_zone_id.clone(),
            _ => TravelDay::recorded_id(zone),
        };
        written
    }
}
