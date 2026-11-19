//! Port of ReconciliationZoneDayTests.swift. Synthetic data only.
#![allow(non_snake_case)]

use core_kit::kit::travel_day::TravelDay;
use core_kit::model::{Reconciliation, ReconciliationKind};
use core_kit::{AmountE4, CalendarContext, DateOnly, Zone};

const ZONES: [&str; 7] =
    ["UTC", "Europe/Moscow", "Asia/Makassar", "America/Los_Angeles", "Pacific/Auckland", "Asia/Kolkata", "Asia/Baku"];

fn calendar(id: &str) -> CalendarContext {
    CalendarContext::new(Zone::from_identifier(id).unwrap(), Some(TravelDay::moscow_zone()), 2)
}

fn early_count(zone: Option<&str>, date: DateOnly) -> Reconciliation {
    let makassar = CalendarContext::in_zone(Zone::from_identifier("Asia/Makassar").unwrap());
    let moment = makassar.start_of_day(date).adding_seconds(3600 + 30 * 60);
    Reconciliation {
        date,
        reconciled_at: Some(moment),
        actual_total_rub_e4: AmountE4::ZERO,
        kind: ReconciliationKind::Accounts,
        time_zone_id: zone.map(String::from),
        ..Default::default()
    }
}

#[test]
fn aCountWithoutAReadableZoneIsOnItsStoredDateInEveryCalendar() {
    for offset in 0..120 {
        let day = DateOnly::new(2026, 1 + offset % 12, 1 + (offset * 7) % 28);
        for unreadable in [None, Some(""), Some("   "), Some("Nowhere/Land")] {
            let count = early_count(unreadable, day);
            for id in ZONES {
                assert_eq!(
                    calendar(id).day_of_reconciliation(&count),
                    day,
                    "{unreadable:?} read in {id} moved {}",
                    day.iso()
                );
            }
        }
    }
}

#[test]
fn aCountWithoutAMomentIsOnItsDateWhateverItsZone() {
    let day = DateOnly::new(2026, 5, 9);
    let total = Reconciliation {
        date: day,
        reconciled_at: None,
        actual_total_rub_e4: AmountE4::ZERO,
        kind: ReconciliationKind::Total,
        time_zone_id: Some("Asia/Makassar".into()),
        ..Default::default()
    };
    for id in ZONES {
        assert_eq!(calendar(id).day_of_reconciliation(&total), day);
    }
}

#[test]
fn aCountWithAZoneIsOnTheDayOfItsMomentThereInEveryCalendar() {
    let date = DateOnly::new(2026, 3, 10);
    let count = early_count(Some("Asia/Makassar"), date);
    for id in ZONES {
        assert_eq!(calendar(id).day_of_reconciliation(&count), date);
    }
    // The same moment read as an old count (no zone) takes the stored date, not the day the
    // calendar's own zone puts the moment on.
    let old = early_count(None, date);
    assert_eq!(calendar("America/Los_Angeles").day_of_reconciliation(&old), date);
    let eve = DateOnly::new(2026, 3, 9);
    assert_eq!(calendar("Europe/Moscow").day_of_recorded(old.reconciled_at.unwrap(), None), eve);
    assert_eq!(calendar("Europe/Moscow").day_of_reconciliation(&old), date);
    // A zone that disagrees with the stored date wins: the day of the moment there.
    let mut shifted = count;
    shifted.date = DateOnly::new(2026, 3, 1);
    assert_eq!(calendar("UTC").day_of_reconciliation(&shifted), date);
}
