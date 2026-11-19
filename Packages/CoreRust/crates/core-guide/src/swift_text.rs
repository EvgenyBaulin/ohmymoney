//! The string operations of Swift the guide relies on, written out so they behave the same on
//! every platform. A Swift `String` is a sequence of characters (extended grapheme clusters)
//! compared by canonical equivalence: «ё» precomposed and «е» with its combining diaeresis are one
//! character, and an accent joins the letter before it into another character.

use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

/// `==` of two Swift strings: canonical equivalence.
pub fn equal(left: &str, right: &str) -> bool {
    left == right || left.nfc().eq(right.nfc())
}

fn characters(text: &str) -> Vec<&str> {
    text.graphemes(true).collect()
}

/// `contains` of a Swift string: the characters of `needle` appear one after another among the
/// characters of `text`. An empty needle is never contained.
pub fn contains(text: &str, needle: &str) -> bool {
    let wanted = characters(needle);
    if wanted.is_empty() {
        return false;
    }
    let found = characters(text);
    found.windows(wanted.len()).any(|window| window.iter().zip(&wanted).all(|(a, b)| equal(a, b)))
}

/// `hasPrefix`: the first characters of `text` are those of `prefix`.
pub fn has_prefix(text: &str, prefix: &str) -> bool {
    let mut found = text.graphemes(true);
    prefix.graphemes(true).all(|character| found.next().is_some_and(|other| equal(character, other)))
}

/// `dropFirst()`: everything after the first character.
pub fn drop_first(text: &str) -> String {
    text.graphemes(true).skip(1).collect()
}

/// `split(separator:omittingEmptySubsequences: false)` by one character.
pub fn split_on(text: &str, separator: char) -> Vec<String> {
    let mut pieces = vec![String::new()];
    let mark = separator.to_string();
    for character in text.graphemes(true) {
        if equal(character, &mark) {
            pieces.push(String::new());
        } else if let Some(last) = pieces.last_mut() {
            last.push_str(character);
        }
    }
    pieces
}

/// `Int(_:)` of a piece of text: an optional sign, then ASCII digits that fit.
pub fn int(text: &str) -> Option<i64> {
    text.parse().ok()
}

/// `lowercased()`: each scalar on its own, so a final «Σ» becomes «σ», not «ς».
pub fn lowercased(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

/// `replacingOccurrences(of:with:)` of one character by a text: every character canonically
/// equal to `character` is replaced; one carrying another mark is not.
pub fn replacing(text: &str, character: &str, with: &str) -> String {
    text.graphemes(true).map(|found| if equal(found, character) { with } else { found }).collect()
}

/// `CharacterSet.whitespacesAndNewlines`: the White_Space property and U+200B, which Apple keeps
/// from older Unicode.
pub fn is_whitespace_or_newline(c: char) -> bool {
    c.is_whitespace() || c == '\u{200B}'
}

/// `trimmingCharacters(in: .whitespacesAndNewlines)`.
pub fn trimmed(text: &str) -> &str {
    text.trim_matches(is_whitespace_or_newline)
}
