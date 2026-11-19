//! The copies of the database over time: which the rule of keeping thins, what «Освободить
//! место» may remove, when the copy of the day is taken and when the weekly check is due.

use std::collections::BTreeSet;

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use core_kit::kit::date_only::civil;
use core_kit::{CalendarContext, DateOnly, Instant, Zone};

/// The calendar the rules count days and weeks in: Gregorian, in one zone, with weeks that start
/// on `first_weekday` (1 = Sunday … 7 = Saturday, as Foundation numbers them) and whose first
/// week of a year has at least `minimum_days_in_first_week` days of it — Foundation's `Calendar`
/// the app hands in. Monday and four days are the weeks of ISO 8601.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupCalendar {
    pub zone: Zone,
    pub first_weekday: i64,
    pub minimum_days_in_first_week: i64,
}

impl BackupCalendar {
    pub fn new(zone: Zone, first_weekday: i64, minimum_days_in_first_week: i64) -> Self {
        BackupCalendar {
            zone,
            first_weekday: first_weekday.clamp(1, 7),
            minimum_days_in_first_week: minimum_days_in_first_week.clamp(1, 7),
        }
    }

    fn context(&self) -> CalendarContext {
        CalendarContext::in_zone(self.zone.clone())
    }

    /// The local day of a moment.
    pub fn day_of(&self, moment: Instant) -> DateOnly {
        self.context().day_of(moment)
    }

    /// `startOfDay(for:)`.
    pub fn start_of_day(&self, moment: Instant) -> Instant {
        let context = self.context();
        context.start_of_day(context.day_of(moment))
    }

    /// Whole days from the day of `from` to the day of `to`, as
    /// `dateComponents([.day], from: startOfDay(from), to: startOfDay(to))` counts them.
    pub fn days_between(&self, from: Instant, to: Instant) -> i64 {
        civil::day_number(self.day_of(to)) - civil::day_number(self.day_of(from))
    }

    /// Foundation's weekday of a day: 1 = Sunday … 7 = Saturday.
    fn weekday(day: DateOnly) -> i64 {
        civil::weekday_index(day) % 7 + 1
    }

    /// The first day of week 1 of `year`.
    fn first_week_start(&self, year: i64) -> i64 {
        let january_first = civil::day_number(DateOnly::new(year, 1, 1));
        let offset = (Self::weekday(DateOnly::new(year, 1, 1)) - self.first_weekday + 7) % 7;
        let start = january_first - offset;
        if 7 - offset >= self.minimum_days_in_first_week { start } else { start + 7 }
    }

    /// `(yearForWeekOfYear, weekOfYear)` of a day.
    pub fn week_of_year(&self, day: DateOnly) -> (i64, i64) {
        let number = civil::day_number(day);
        let mut year = day.year;
        if number >= self.first_week_start(year + 1) {
            year += 1;
        } else if number < self.first_week_start(year) {
            year -= 1;
        }
        (year, (number - self.first_week_start(year)).div_euclid(7) + 1)
    }

    /// The next moment after `moment` that the clocks of the zone show as `hour`:00:00; on a
    /// day the clocks skip that time, the moment they land after the gap.
    pub fn next_time(&self, moment: Instant, hour: u32) -> Instant {
        let start = self.day_of(moment);
        for shift in 0..3 {
            let day = civil::shift(start, shift);
            let Some(date) = NaiveDate::from_ymd_opt(day.year as i32, day.month as u32, day.day as u32) else {
                continue;
            };
            let Some(time) = NaiveTime::from_hms_opt(hour, 0, 0) else { continue };
            let candidate = Instant::from_seconds(self.zone.utc_seconds(NaiveDateTime::new(date, time)));
            if candidate > moment {
                return candidate;
            }
        }
        moment.adding_seconds(24 * 3600)
    }
}

/// Why a copy was taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackupKind {
    /// Taken after a change of the data.
    Change,
    /// The copy of the day, with a readable folder beside it.
    Daily,
    /// Written before the schema was migrated: never thinned, never deleted by itself.
    BeforeUpdate,
    BeforeRestore,
    BeforeImport,
    /// Taken before the repair of the database removed orphan rows.
    BeforeRepair,
}

/// One copy of the database as the rules of keeping and freeing space see it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BackupEntry {
    pub id: String,
    pub moment: Instant,
    pub kind: BackupKind,
    /// Passed its check after it was written. A copy that failed it is not counted.
    pub is_verified: bool,
    pub bytes: i64,
}

/// How many copies are kept as time passes: today every copy; the last week one a day; up to a
/// year one a week; older one a month. Of the copies of a day, week or month the latest stays.
///
/// The copies of the day are thinned among themselves, on a track of their own, and the others
/// among themselves. Three things are never deleted: a copy written before an update, a copy
/// that did not pass its check, and any copy while a newer one has not been verified. The newest
/// copy always stays, since nothing newer stands in its bucket.
pub mod backup_thinning {
    use super::*;

    /// The days after today that are kept one a day.
    pub const DAILY_DAYS: i64 = 7;
    /// The days after which copies are kept one a month rather than one a week.
    pub const WEEKLY_DAYS: i64 = 365;

    /// Newest first; of one moment, the later name.
    pub fn newer(left: &BackupEntry, right: &BackupEntry) -> std::cmp::Ordering {
        right.moment.cmp(&left.moment).then_with(|| right.id.as_bytes().cmp(left.id.as_bytes()))
    }

    /// The slot of time a copy falls in. Today has none: every copy of today is kept.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
    pub enum Bucket {
        Day(DateOnly),
        Week { year: i64, week: i64 },
        Month { year: i64, month: i64 },
    }

    pub fn bucket(moment: Instant, today: Instant, calendar: &BackupCalendar) -> Option<Bucket> {
        let age = calendar.days_between(moment, today);
        let day = calendar.day_of(moment);
        if age <= 0 {
            return None;
        }
        if age <= DAILY_DAYS {
            return Some(Bucket::Day(day));
        }
        if age <= WEEKLY_DAYS {
            let (year, week) = calendar.week_of_year(day);
            return Some(Bucket::Week { year, week });
        }
        Some(Bucket::Month { year: day.year, month: day.month })
    }

    /// The ids of the copies every newer copy of which is verified.
    pub(crate) fn blocked(newest_first: &[&BackupEntry]) -> BTreeSet<String> {
        let mut blocked = BTreeSet::new();
        let mut saw_unverified = false;
        for entry in newest_first {
            if saw_unverified {
                blocked.insert(entry.id.clone());
            }
            if !entry.is_verified {
                saw_unverified = true;
            }
        }
        blocked
    }

    /// The copies the rule would delete now, oldest first.
    pub fn deletions(entries: &[BackupEntry], now: Instant, calendar: &BackupCalendar) -> Vec<BackupEntry> {
        let mut newest_first: Vec<&BackupEntry> = entries.iter().collect();
        newest_first.sort_by(|a, b| newer(a, b));
        let blocked = blocked(&newest_first);
        let today = calendar.start_of_day(now);
        let mut seen: BTreeSet<(bool, Bucket)> = BTreeSet::new();
        let mut doomed = Vec::new();
        for entry in newest_first.iter().filter(|e| e.kind != BackupKind::BeforeUpdate && e.is_verified) {
            let Some(bucket) = bucket(entry.moment, today, calendar) else { continue };
            if seen.insert((entry.kind == BackupKind::Daily, bucket)) {
                continue;
            }
            if !blocked.contains(&entry.id) {
                doomed.push((*entry).clone());
            }
        }
        doomed.reverse();
        doomed
    }
}

/// Free space on the disk the copies lie on, and what «Освободить место» may remove. Nothing
/// here deletes: the plan is computed once, shown, and removed only after the owner agrees.
pub mod backup_space {
    use super::*;

    /// The warning appears when less than this is free — a gigabyte as Finder counts it.
    pub const LOW_THRESHOLD_BYTES: i64 = 1_000_000_000;

    /// Free space below the threshold. Exactly the threshold is enough.
    pub fn is_low(free_bytes: i64) -> bool {
        free_bytes < LOW_THRESHOLD_BYTES
    }

    /// What the button would remove, in the order it would.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Plan {
        pub removals: Vec<BackupEntry>,
        /// The free space would still be under the threshold after the removals.
        pub stays_low: bool,
    }

    impl Plan {
        pub fn bytes(&self) -> i64 {
            self.removals.iter().map(|e| e.bytes).sum()
        }

        pub fn is_empty(&self) -> bool {
            self.removals.is_empty()
        }
    }

    /// The oldest copies «after a change» first, then the daily copies older than a year, oldest
    /// first — only as many as are needed to bring the free space up to the threshold. A copy
    /// written before an update, a restore or an import is never on the list; nor is the newest
    /// copy, one that did not pass its check, or one with an unverified copy newer.
    pub fn free_up(entries: &[BackupEntry], free_bytes: i64, now: Instant, calendar: &BackupCalendar) -> Plan {
        if !is_low(free_bytes) {
            return Plan { removals: Vec::new(), stays_low: false };
        }
        let mut newest_first: Vec<&BackupEntry> = entries.iter().collect();
        newest_first.sort_by(|a, b| backup_thinning::newer(a, b));
        let blocked = backup_thinning::blocked(&newest_first);
        let newest = newest_first.first().map(|e| e.id.clone());
        let today = calendar.start_of_day(now);
        let allowed = |entry: &BackupEntry| {
            entry.is_verified && !blocked.contains(&entry.id) && Some(&entry.id) != newest.as_ref()
        };
        let oldest_first: Vec<&BackupEntry> = newest_first.iter().rev().copied().collect();
        let changes = oldest_first.iter().filter(|e| e.kind == BackupKind::Change && allowed(e));
        let old_dailies = oldest_first.iter().filter(|e| {
            e.kind == BackupKind::Daily
                && allowed(e)
                && calendar.days_between(e.moment, today) > backup_thinning::WEEKLY_DAYS
        });
        let mut removals = Vec::new();
        let mut freed = 0i64;
        for entry in changes.chain(old_dailies) {
            if free_bytes + freed >= LOW_THRESHOLD_BYTES {
                break;
            }
            removals.push((*entry).clone());
            freed += entry.bytes;
        }
        Plan { removals, stays_low: free_bytes + freed < LOW_THRESHOLD_BYTES }
    }

    /// «Удалить старше года» for the copies written before updates: the ones older than a year,
    /// the newest of them left alone.
    pub fn before_update_older_than_a_year(
        entries: &[BackupEntry],
        now: Instant,
        calendar: &BackupCalendar,
    ) -> Vec<BackupEntry> {
        let mut updates: Vec<&BackupEntry> = entries.iter().filter(|e| e.kind == BackupKind::BeforeUpdate).collect();
        updates.sort_by(|a, b| backup_thinning::newer(a, b));
        let today = calendar.start_of_day(now);
        let mut gone: Vec<BackupEntry> = updates
            .iter()
            .skip(1)
            .filter(|e| calendar.days_between(e.moment, today) > backup_thinning::WEEKLY_DAYS)
            .map(|e| (*e).clone())
            .collect();
        gone.reverse();
        gone
    }

    /// The next 03:00 local time after `moment`: when a running app takes the copy of the new
    /// day.
    pub fn next_daily_run(moment: Instant, calendar: &BackupCalendar) -> Instant {
        calendar.next_time(moment, 3)
    }
}

/// When the database is checked by itself: once a week, quietly. «Проверить сейчас» is outside
/// the schedule and moves it — the next check comes a week after the last, whichever it was.
pub mod integrity_schedule {
    use super::*;

    /// A week, in seconds.
    pub const INTERVAL_SECONDS: i64 = 7 * 24 * 3600;

    /// Whether the weekly check is due: never done, or a week or more ago. A check dated in the
    /// future (the clock was set back) is due: its date means nothing.
    pub fn is_due(last_check: Option<Instant>, now: Instant) -> bool {
        let Some(last_check) = last_check else { return true };
        if last_check > now {
            return true;
        }
        now.millis_since(last_check) >= INTERVAL_SECONDS * 1000
    }
}
