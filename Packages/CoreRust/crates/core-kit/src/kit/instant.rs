//! A moment in time, UTC, to the millisecond: what the database stores as
//! `YYYY-MM-DD HH:MM:SS.SSS` and what the core compares and adds.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Milliseconds since 1970-01-01 00:00:00 UTC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Instant {
    pub millis: i64,
}

impl Instant {
    pub const EPOCH: Instant = Instant { millis: 0 };

    /// The moment of the device clock.
    pub fn now() -> Self {
        use crate::kit::calendar_context::{Clock, SystemClock};
        SystemClock.now()
    }

    pub const fn from_millis(millis: i64) -> Self {
        Instant { millis }
    }

    pub const fn from_seconds(seconds: i64) -> Self {
        Instant { millis: seconds.saturating_mul(1000) }
    }

    /// The moment `seconds` later (earlier for a negative number).
    pub const fn adding_seconds(self, seconds: i64) -> Self {
        Instant { millis: self.millis.saturating_add(seconds.saturating_mul(1000)) }
    }

    pub const fn adding_millis(self, millis: i64) -> Self {
        Instant { millis: self.millis.saturating_add(millis) }
    }

    /// Whole seconds since 1970, rounded toward negative infinity.
    pub const fn seconds(self) -> i64 {
        self.millis.div_euclid(1000)
    }

    /// Seconds between this moment and `other`, `self − other`, as milliseconds.
    pub const fn millis_since(self, other: Instant) -> i64 {
        self.millis.saturating_sub(other.millis)
    }
}

impl fmt::Display for Instant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match chrono::DateTime::from_timestamp_millis(self.millis) {
            Some(moment) => write!(f, "{}", moment.format("%Y-%m-%dT%H:%M:%S%.3fZ")),
            None => write!(f, "{}ms", self.millis),
        }
    }
}
