//! A time zone as Foundation's `TimeZone(identifier:)` knows one: a name of the IANA database
//! (links included), or a fixed offset written `GMT`, `UTC`, `GMT+3`, `GMT+0300`, `UTC+03:00`.

use std::str::FromStr;

use chrono::{LocalResult, NaiveDateTime, Offset, TimeZone as _};
use chrono_tz::Tz;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Named(Tz),
    /// Seconds east of Greenwich.
    Fixed(i32),
}

/// A time zone. Two zones are the same when their identifiers are, as with Foundation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Zone {
    identifier: String,
    kind: Kind,
}

impl Zone {
    /// The zone of an identifier, or `None` for one no system knows. `UTC` is Greenwich, as
    /// Foundation names it: `GMT`.
    pub fn from_identifier(identifier: &str) -> Option<Zone> {
        if identifier == "GMT" || identifier == "UTC" {
            return Some(Zone::fixed(0));
        }
        if let Some(seconds) = fixed_offset(identifier) {
            return Some(Zone::fixed(seconds));
        }
        let tz = Tz::from_str(identifier).ok()?;
        Some(Zone { identifier: identifier.to_string(), kind: Kind::Named(tz) })
    }

    /// A zone a fixed number of seconds east of Greenwich: `GMT`, `GMT+0300`, `GMT-0530`.
    pub fn fixed(seconds_from_gmt: i32) -> Zone {
        let identifier = if seconds_from_gmt == 0 {
            "GMT".to_string()
        } else {
            let sign = if seconds_from_gmt < 0 { '-' } else { '+' };
            let magnitude = seconds_from_gmt.unsigned_abs();
            format!("GMT{sign}{:02}{:02}", magnitude / 3600, magnitude % 3600 / 60)
        };
        Zone { identifier, kind: Kind::Fixed(seconds_from_gmt) }
    }

    pub fn utc() -> Zone {
        Zone::fixed(0)
    }

    pub fn moscow() -> Zone {
        Zone { identifier: "Europe/Moscow".to_string(), kind: Kind::Named(Tz::Europe__Moscow) }
    }

    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    /// Seconds east of Greenwich at the moment `utc_seconds`.
    pub fn seconds_from_gmt(&self, utc_seconds: i64) -> i32 {
        match self.kind {
            Kind::Fixed(seconds) => seconds,
            Kind::Named(tz) => match chrono::DateTime::from_timestamp(utc_seconds, 0) {
                Some(moment) => tz.offset_from_utc_datetime(&moment.naive_utc()).fix().local_minus_utc(),
                None => 0,
            },
        }
    }

    /// The moment, in seconds since 1970, a wall-clock time of this zone names. A time the
    /// clocks skip is moved forward by the gap; a time the clocks show twice is the first of the
    /// two — what Foundation's calendar does.
    pub fn utc_seconds(&self, local: NaiveDateTime) -> i64 {
        match self.kind {
            Kind::Fixed(seconds) => local.and_utc().timestamp() - i64::from(seconds),
            Kind::Named(tz) => match tz.from_local_datetime(&local) {
                LocalResult::Single(moment) => moment.timestamp(),
                LocalResult::Ambiguous(first, second) => first.timestamp().min(second.timestamp()),
                LocalResult::None => {
                    // In a gap: the offset in force before it, applied to the wall time, lands
                    // after the gap by as much as the time was inside it.
                    let guess = local.and_utc().timestamp();
                    let before = self.seconds_from_gmt(guess - 86_400);
                    guess - i64::from(before)
                }
            },
        }
    }
}

/// `GMT+3`, `GMT+0300`, `GMT+03:00`, `UTC-5`: seconds east of Greenwich.
fn fixed_offset(identifier: &str) -> Option<i32> {
    let rest = identifier.strip_prefix("GMT").or_else(|| identifier.strip_prefix("UTC"))?;
    let sign = match rest.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits = &rest[1..];
    let (hours, minutes) = if let Some((h, m)) = digits.split_once(':') {
        (h, m)
    } else if digits.len() > 2 {
        digits.split_at(digits.len() - 2)
    } else {
        (digits, "0")
    };
    if hours.is_empty()
        || hours.len() > 2
        || !hours.bytes().all(|b| b.is_ascii_digit())
        || !minutes.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let hours: i32 = hours.parse().ok()?;
    let minutes: i32 = minutes.parse().ok()?;
    if hours > 18 || minutes > 59 {
        return None;
    }
    Some(sign * (hours * 3600 + minutes * 60))
}
