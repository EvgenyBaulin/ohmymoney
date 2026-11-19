//! Port of CoreSampleTests/SampleSequenceTests.swift: the generator's sequence of random draws,
//! pinned to the digests the Swift core gives.
#![allow(non_snake_case)]

mod common;

use core_kit::{CalendarContext, DateOnly};
use core_sample::SampleDataGenerator;

fn ending_on() -> DateOnly {
    DateOnly::new(2026, 9, 18)
}

/// Six months, the size every other test of the project generates.
#[test]
fn sixMonthsDrawTheSameSequence() {
    let set = SampleDataGenerator::new(20_260_920).generate(6, ending_on(), None, &CalendarContext::moscow(), "en", 1);
    assert_eq!(set.entries.len(), 419, "the number of operations moved");
    assert_eq!(
        common::sequence_digest(&set),
        "682cbd41b46464a5c93abb831598382e7cad43c2303c7516d9e3ee9232a253aa",
        "the generator drew a different sequence"
    );
}

/// The large set too: its density path draws far more, and a shift there is just as costly.
#[test]
fn theLargeSetDrawsTheSameSequence() {
    let set = SampleDataGenerator::new(20_260_918).generate(
        SampleDataGenerator::LARGE_SET_MONTHS,
        ending_on(),
        None,
        &CalendarContext::moscow(),
        "en",
        SampleDataGenerator::LARGE_SET_DENSITY,
    );
    assert_eq!(common::sequence_digest(&set), "76f6ce60c4f8439d005ff83c7cc0a8c5027ec78cdfc2a0133a60ea48c57ac69f");
}
