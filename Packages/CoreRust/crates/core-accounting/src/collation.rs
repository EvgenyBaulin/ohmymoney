//! `String.compare(_:options: [.caseInsensitive], locale:)` of Foundation, as the lists of the
//! core order names by it.
//!
//! Foundation hands the comparison to the collation of the locale. Without a collation table at
//! hand this compares the way the common locales do for the names the owner types: letters by
//! their base letter, case not counted, a letter with a mark right after the same letter without
//! one («е» before «ё» before «ж»), and only then by the marks. Scripts keep their Unicode order
//! (Latin before Cyrillic), as the root collation has it.

use std::cmp::Ordering;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Base letters, lower case, the marks taken away.
fn primary(text: &str) -> Vec<char> {
    text.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect()
}

/// The whole text in lower case: what tells «е» from «ё» once the base letters are equal.
fn secondary(text: &str) -> Vec<char> {
    text.nfd().flat_map(char::to_lowercase).collect()
}

/// Ascending, descending or the same, case not counted.
pub fn compare_case_insensitive(left: &str, right: &str) -> Ordering {
    primary(left).cmp(&primary(right)).then_with(|| secondary(left).cmp(&secondary(right)))
}
