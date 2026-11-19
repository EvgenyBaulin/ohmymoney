//! The two comparisons of names the starter data makes with Foundation, without its tables.

/// `folding(options: .caseInsensitive, locale: en_US_POSIX)`: full Unicode case folding — each
/// character upper-cased, then lower-cased, so «ß» folds to «ss» and an Armenian ligature to its
/// two letters, as Foundation folds them.
pub fn case_folded(text: &str) -> String {
    text.chars().map(|c| c.to_uppercase().collect::<String>().to_lowercase()).collect()
}

/// `caseInsensitiveCompare(_:) == .orderedSame`.
pub fn same_ignoring_case(left: &str, right: &str) -> bool {
    case_folded(left) == case_folded(right)
}
