//! Resolves days and months in an explicit time zone. The app passes the system zone, tests
//! pass a fixed one, and the rates module passes `Europe/Moscow` where the Bank of Russia
//! publishes its daily rates.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};

use crate::kit::date_only::{DateOnly, MonthKey, civil};
use crate::kit::instant::Instant;
use crate::kit::travel_day::TravelDay;
use crate::kit::zone::Zone;

/// A Gregorian calendar in one time zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarContext {
    pub time_zone: Zone,
    /// 1 = Monday … 7 = Sunday, shared by every weekly comparison and report.
    pub first_weekday: i64,
    /// The zone an operation recorded without one is read in: Moscow, where every operation of
    /// the earlier versions was recorded. `None` — the zone of the calendar itself, which is
    /// what a test with a fixed zone wants.
    pub unrecorded_zone: Option<Zone>,
}

/// A time on a clock, without a day: what the owner picks for a moment of a known day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TimeOfDay {
    /// 0…23.
    pub hour: i64,
    /// 0…59.
    pub minute: i64,
}

impl TimeOfDay {
    pub fn new(hour: i64, minute: i64) -> Self {
        TimeOfDay { hour: hour.clamp(0, 23), minute: minute.clamp(0, 59) }
    }
}

const MILLIS_PER_DAY: i64 = 86_400_000;

impl CalendarContext {
    pub fn new(time_zone: Zone, unrecorded_zone: Option<Zone>, first_weekday: i64) -> Self {
        CalendarContext {
            time_zone,
            unrecorded_zone,
            first_weekday: if (1..=7).contains(&first_weekday) { first_weekday } else { 1 },
        }
    }

    /// A calendar in `zone`, weeks from Monday, operations without a zone read in it too.
    pub fn in_zone(zone: Zone) -> Self {
        CalendarContext::new(zone, None, 1)
    }

    pub fn moscow() -> Self {
        CalendarContext::in_zone(Zone::moscow())
    }

    pub fn utc() -> Self {
        CalendarContext::in_zone(Zone::utc())
    }

    /// The zone of the device; an operation recorded without a zone stays on its Moscow day
    /// whatever zone the device travels to.
    pub fn system(device_zone: Zone) -> Self {
        CalendarContext::new(device_zone, Some(TravelDay::moscow_zone()), 1)
    }

    /// The wall-clock time `instant` shows in this calendar's zone.
    fn local(&self, instant: Instant) -> NaiveDateTime {
        let seconds = instant.millis.div_euclid(1000);
        let offset = i64::from(self.time_zone.seconds_from_gmt(seconds));
        let local_millis = instant.millis.saturating_add(offset * 1000);
        chrono::DateTime::from_timestamp_millis(local_millis).map(|moment| moment.naive_utc()).unwrap_or_default()
    }

    pub fn day_of(&self, instant: Instant) -> DateOnly {
        use chrono::Datelike;
        let local = self.local(instant);
        DateOnly::new(i64::from(local.year()), i64::from(local.month()), i64::from(local.day()))
    }

    /// The zone an operation recorded in `zone_id` is read in: that zone, or — when none was
    /// recorded or the identifier is unknown — `unrecorded_zone`, else this calendar's own.
    pub fn zone_recorded_in(&self, zone_id: Option<&str>) -> Zone {
        zone_id
            .and_then(Zone::from_identifier)
            .or_else(|| self.unrecorded_zone.clone())
            .unwrap_or_else(|| self.time_zone.clone())
    }

    /// The day of an operation in the zone it was recorded in: a dinner at 21:00 in Bali stays
    /// on its day after the device comes home.
    pub fn day_of_recorded(&self, instant: Instant, zone_id: Option<&str>) -> DateOnly {
        let zone = self.zone_recorded_in(zone_id);
        if zone == self.time_zone {
            return self.day_of(instant);
        }
        CalendarContext::in_zone(zone).day_of(instant)
    }

    /// The day of an operation: the day its instant is on in the zone it was recorded in.
    pub fn day_of_transaction(&self, transaction: &crate::model::Transaction) -> DateOnly {
        self.day_of_recorded(transaction.occurred_at, transaction.time_zone_id.as_deref())
    }

    /// The day of a transfer, read the way an operation's is.
    pub fn day_of_transfer(&self, transfer: &crate::model::Transfer) -> DateOnly {
        self.day_of_recorded(transfer.occurred_at, transfer.time_zone_id.as_deref())
    }

    /// The day a count anchors the balances on: the day of its moment in the zone it was made
    /// in. A count without a zone it can read, or without a moment, is on the day it was dated.
    pub fn day_of_reconciliation(&self, reconciliation: &crate::model::Reconciliation) -> DateOnly {
        match (reconciliation.reconciled_at, reconciliation.time_zone_id.as_deref()) {
            (Some(at), Some(zone_id)) if Zone::from_identifier(zone_id).is_some() => {
                self.day_of_recorded(at, Some(zone_id))
            }
            _ => reconciliation.date,
        }
    }

    /// The time on the clock of the zone an operation was recorded in.
    pub fn time_of_day_recorded(&self, instant: Instant, zone_id: Option<&str>) -> TimeOfDay {
        let zone = self.zone_recorded_in(zone_id);
        if zone == self.time_zone {
            return self.time_of_day(instant);
        }
        CalendarContext::in_zone(zone).time_of_day(instant)
    }

    fn naive(day: DateOnly, hour: u32, minute: u32) -> Option<NaiveDateTime> {
        let normalized = civil::normalized(day);
        let date = NaiveDate::from_ymd_opt(
            i32::try_from(normalized.year).ok()?,
            u32::try_from(normalized.month).ok()?,
            u32::try_from(normalized.day).ok()?,
        )?;
        Some(date.and_time(NaiveTime::from_hms_opt(hour, minute, 0)?))
    }

    /// The first moment of `day`. A day whose midnight the clocks skip starts when they land.
    pub fn start_of_day(&self, day: DateOnly) -> Instant {
        match Self::naive(day, 0, 0) {
            Some(local) => Instant::from_seconds(self.time_zone.utc_seconds(local)),
            None => Instant::EPOCH,
        }
    }

    /// The moment an operation dated `day` gets when nobody said at what time: the start of the
    /// day plus twelve hours, far from both midnights.
    pub fn noon(&self, day: DateOnly) -> Instant {
        self.start_of_day(day).adding_seconds(12 * 3600)
    }

    /// The last moment of the day: a millisecond before the next day starts. A day is not
    /// always twenty-four hours long, so it ends where the next begins.
    pub fn end_of_day(&self, day: DateOnly) -> Instant {
        self.start_of_day(self.adding_days(1, day)).adding_millis(-1)
    }

    /// The moment of `day` at `hour`:`minute`:00 in this calendar. On a day the clocks move, a
    /// time that does not exist there is read as the calendar reads it (the hour after the
    /// gap); the day itself is never left.
    pub fn moment(&self, day: DateOnly, hour: i64, minute: i64) -> Instant {
        let hour = u32::try_from(hour.clamp(0, 23)).unwrap_or(0);
        let minute = u32::try_from(minute.clamp(0, 59)).unwrap_or(0);
        let Some(local) = Self::naive(day, hour, minute) else { return self.start_of_day(day) };
        let moment = Instant::from_seconds(self.time_zone.utc_seconds(local));
        if self.day_of(moment) != day {
            return self.start_of_day(day);
        }
        moment
    }

    /// The hour and the minute `instant` shows on a clock in this calendar; seconds are dropped.
    pub fn time_of_day(&self, instant: Instant) -> TimeOfDay {
        use chrono::Timelike;
        let local = self.local(instant);
        TimeOfDay::new(i64::from(local.hour()), i64::from(local.minute()))
    }

    pub fn adding_days(&self, days: i64, origin: DateOnly) -> DateOnly {
        // Adding days keeps the time on the clock: from the start of a day it lands on the
        // start of the day `days` later, whatever the clocks did in between.
        civil::shift(self.day_of(self.start_of_day(origin)), days)
    }

    /// Number of days in a month, used by budgets, pacing and forecasts.
    pub fn days_in_month(&self, month: MonthKey) -> i64 {
        let first = civil::normalized(month.first_day());
        civil::days_in_month(first.year, first.month)
    }

    /// 1 = Monday … 7 = Sunday, so weekday statistics do not depend on the locale.
    pub fn weekday_index(&self, day: DateOnly) -> i64 {
        civil::weekday_index(self.day_of(self.start_of_day(day)))
    }

    pub fn week_start(&self, day: DateOnly) -> DateOnly {
        self.adding_days(-((self.weekday_index(day) - self.first_weekday + 7) % 7), day)
    }

    /// Milliseconds in a day of 24 hours.
    pub const MILLIS_PER_DAY: i64 = MILLIS_PER_DAY;
}

/// Injectable clock so forecasts, reminders and tests never read the wall clock directly.
pub trait Clock: Send + Sync {
    fn now(&self) -> Instant;
}

/// The clock of the device.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
            .unwrap_or(0);
        Instant::from_millis(millis)
    }
}

/// A clock that always says the same moment.
#[derive(Debug, Clone, Copy)]
pub struct FixedClock {
    pub now: Instant,
}

impl FixedClock {
    pub fn new(now: Instant) -> Self {
        FixedClock { now }
    }
}

impl Clock for FixedClock {
    fn now(&self) -> Instant {
        self.now
    }
}
