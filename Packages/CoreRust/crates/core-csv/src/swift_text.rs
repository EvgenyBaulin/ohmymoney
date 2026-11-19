//! String comparisons as Swift makes them: two strings are equal when they are canonically
//! equivalent ("é" written as one scalar or as "e" and a combining accent is the same text).

use unicode_normalization::UnicodeNormalization;

/// `a == b` of Swift's `String`.
pub fn same(a: &str, b: &str) -> bool {
    a == b || a.nfc().eq(b.nfc())
}

/// `a < b` of Swift's `String`: the canonical (NFC) forms compared scalar by scalar.
pub fn less(a: &str, b: &str) -> bool {
    a.nfc().lt(b.nfc())
}

/// The order of two strings as Swift sorts them.
pub fn order(a: &str, b: &str) -> std::cmp::Ordering {
    a.nfc().cmp(b.nfc())
}
