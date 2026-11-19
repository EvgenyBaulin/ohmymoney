//! Port of CoreAccountingTests/EntryCompletenessTests.swift: when Enter on a new operation stops
//! to ask for the category or the subcategory instead of saving the words into the note alone.
#![allow(non_snake_case)]

mod common;

use common::entry_fixture::*;
use core_accounting::entry_completeness::EntryCompleteness;

#[test]
fn theGap() {
    let tree = tree();
    for case in cases() {
        assert_eq!(EntryCompleteness::gap(&case.draft, &tree), case.gap, "{}", case.name);
    }
}
