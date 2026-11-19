//! Port of CoreSampleTests/SampleInvariantsTests.swift: the sample set holds its invariants on
//! month ends, leap days and both zones.
#![allow(non_snake_case)]

use core_kit::{AmountE4, CalendarContext, DateOnly};
use core_sample::SampleDataGenerator;

#[test]
fn everyDayEveryZone() {
    let days = [
        DateOnly::new(2026, 1, 31),
        DateOnly::new(2026, 3, 1),
        DateOnly::new(2028, 2, 29),
        DateOnly::new(2026, 12, 31),
        DateOnly::new(2026, 10, 1),
    ];
    for calendar in [CalendarContext::utc(), CalendarContext::moscow()] {
        for day in days {
            let base = SampleDataGenerator::new(5).generate(3, day, None, &calendar, "en", 1);
            let set = base.with_every_feature(5, &calendar, "en", None, false);
            for entry in &set.entries {
                let t = &entry.transaction;
                assert!(entry.is_balanced(), "unbalanced {}", day.iso());
                assert_eq!(
                    AmountE4::sum(entry.parts.iter().map(|p| p.amount_rub_e4)),
                    t.amount_rub_e4,
                    "rub {}",
                    day.iso()
                );
                for part in &entry.parts {
                    assert!(part.amount_e4.raw > 0, "nonpositive part {} ext {:?}", day.iso(), t.external_id);
                }
                assert!(t.amount_e4.raw > 0, "nonpositive total {} {:?}", day.iso(), t.external_id);
                let d = calendar.day_of(t.occurred_at);
                assert!(d >= set.first_day && d <= set.last_day, "outside range {} {}", d.iso(), day.iso());
            }
        }
    }
}
