//! The few string operations of Foundation the core relies on, written out so they behave
//! the same on every platform: characters are extended grapheme clusters (what a Swift
//! `Character` is), and the trimming sets are those of `CharacterSet`.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;
use unicode_segmentation::UnicodeSegmentation;

/// The characters of `text` as a person sees them: "\r\n" is one, so is a letter with its
/// combining accent.
pub fn characters(text: &str) -> Vec<&str> {
    text.graphemes(true).collect()
}

/// Number of characters, as Swift's `String.count` counts them.
pub fn count(text: &str) -> usize {
    text.graphemes(true).count()
}

/// The first `n` characters (`String.prefix`).
pub fn prefix(text: &str, n: usize) -> String {
    text.graphemes(true).take(n).collect()
}

/// Everything after the first `n` characters (`String.dropFirst`).
pub fn drop_first(text: &str, n: usize) -> String {
    text.graphemes(true).skip(n).collect()
}

/// `CharacterSet.whitespacesAndNewlines`: the separators of Unicode (Z*) and U+0009…U+000D,
/// U+0085 — the White_Space property, which is what `char::is_whitespace` reads.
pub fn is_whitespace_or_newline(c: char) -> bool {
    c.is_whitespace()
}

/// `CharacterSet.whitespaces`: the space separators (Zs) and the tab, no line breaks.
pub fn is_whitespace_only(c: char) -> bool {
    c == '\t'
        || (c.is_whitespace() && !matches!(c, '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'))
}

/// `trimmingCharacters(in: .whitespacesAndNewlines)`.
pub fn trimmed(text: &str) -> &str {
    text.trim_matches(is_whitespace_or_newline)
}

/// `trimmingCharacters(in: .whitespaces)`.
pub fn trimmed_spaces(text: &str) -> &str {
    text.trim_matches(is_whitespace_only)
}

/// `Character.isWhitespace`: the first scalar of the character is a white space.
pub fn is_whitespace_character(character: &str) -> bool {
    character.chars().next().is_some_and(char::is_whitespace)
}

/// An ASCII digit standing alone, not carrying a combining mark: "1" yes, "1\u{301}" no.
pub fn is_ascii_digit_character(character: &str) -> bool {
    character.len() == 1 && character.as_bytes()[0].is_ascii_digit()
}

/// `Character.isNumber` restricted to ASCII, as the parsers ask it: `isASCII && isNumber`.
pub fn is_ascii_number_character(character: &str) -> bool {
    is_ascii_digit_character(character)
}

/// `String.lowercased()`.
pub fn lowercased(text: &str) -> String {
    text.to_lowercase()
}

/// `String.uppercased()`.
pub fn uppercased(text: &str) -> String {
    text.to_uppercase()
}

/// `folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil)`: lower case,
/// every combining mark taken away after canonical decomposition — «Ёлка» becomes «елка»,
/// «Peso Uruguayo» stays as it is.
pub fn folded(text: &str) -> String {
    let lowered = text.to_lowercase();
    let stripped: String = lowered.nfd().filter(|c| !is_combining_mark(*c)).collect();
    stripped.nfc().collect()
}

/// `String.capitalized`-free first-letter upper case: the first character in upper case, the
/// rest as it is (`String(name.prefix(1)).uppercased() + name.dropFirst()`).
pub fn uppercasing_first(text: &str) -> String {
    let mut graphemes = text.graphemes(true);
    match graphemes.next() {
        Some(first) => first.to_uppercase() + graphemes.as_str(),
        None => String::new(),
    }
}

/// `split(separator:maxSplits:omittingEmptySubsequences:)` over the characters of `text`, a
/// character being a separator when `is_separator` says so. After `max_splits` pieces the rest
/// of the text is the last piece, as it is.
pub fn split_where(
    text: &str,
    is_separator: impl Fn(&str) -> bool,
    max_splits: usize,
    omitting_empty: bool,
) -> Vec<&str> {
    let mut result: Vec<&str> = Vec::new();
    if max_splits == 0 || text.is_empty() {
        if !(text.is_empty() && omitting_empty) {
            result.push(text);
        }
        return result;
    }
    let mut start = 0;
    for (offset, character) in text.grapheme_indices(true) {
        if offset < start || !is_separator(character) {
            continue;
        }
        let appended = !(start == offset && omitting_empty);
        if appended {
            result.push(&text[start..offset]);
        }
        start = offset + character.len();
        if appended && result.len() == max_splits {
            break;
        }
    }
    if start != text.len() || !omitting_empty {
        result.push(&text[start..]);
    }
    result
}

/// `split(separator:)`: every piece between separators, the empty ones left out.
pub fn split_on(text: &str, separator: char) -> Vec<&str> {
    let mut buffer = [0u8; 4];
    let separator: &str = separator.encode_utf8(&mut buffer);
    let separator = separator.to_string();
    split_where(text, |c| c == separator, usize::MAX, true)
}
