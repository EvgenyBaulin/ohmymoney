//! The meanings of ICU (`NSRegularExpression`) the statement profiles rely on. Every expectation
//! here was taken from Foundation; the full cross-check is the `CoreCSV/regex` vector topic.
#![allow(non_snake_case)]

use core_regex::Regex;

fn groups(pattern: &str, text: &str, insensitive: bool) -> Option<Vec<Option<String>>> {
    let regex = Regex::new(pattern, insensitive).expect("pattern compiles");
    regex.first_match(text).map(|m| (0..m.len()).map(|i| m.group(i)).collect())
}

fn whole(pattern: &str, text: &str, insensitive: bool) -> Option<String> {
    groups(pattern, text, insensitive).and_then(|g| g[0].clone())
}

#[test]
fn blanksAreTheWhiteSpaceProperty() {
    assert!(whole(r"\s", "\u{85}", false).is_some());
    assert!(whole(r"\s", "\u{0B}", false).is_some());
    assert!(whole(r"\s", "\u{A0}", false).is_some());
    assert!(whole(r"\s", "\u{180E}", false).is_none());
    assert!(whole(r"\s", "\u{200B}", false).is_none());
}

#[test]
fn theEndMatchesBeforeOneFinalLineBreak() {
    assert!(whole("^a$", "a\n", false).is_some());
    assert!(whole("^a$", "a\r\n", false).is_some());
    assert!(whole("^a$", "a\u{2028}", false).is_some());
    assert!(whole("^a$", "a\n\n", false).is_none());
}

#[test]
fn theDotStopsAtLineBreaks() {
    assert!(whole("a.b", "a\rb", false).is_none());
    assert!(whole("a.b", "a\u{2028}b", false).is_none());
    assert!(whole("a.b", "a\u{85}b", false).is_none());
    assert!(whole("a.b", "a\u{0C}b", false).is_none());
}

#[test]
fn caseInsensitiveClassesCloseOverCase() {
    assert!(whole("ё", "Ё", true).is_some());
    assert!(whole(r"\p{Lu}", "a", true).is_some());
    assert!(whole("[А-Я]", "ё", true).is_none());
    assert!(whole("σ", "ς", true).is_some());
    assert!(whole("Σ", "ς", true).is_some());
    assert!(whole("(?-i:A)b", "aB", true).is_none());
    assert_eq!(whole("(?-i:A)b", "AB", true).as_deref(), Some("AB"));
}

#[test]
fn categoriesAreGeneralCategories() {
    assert!(whole(r"\p{Lu}", "Ⅻ", false).is_none());
    assert_eq!(whole(r"\p{L}+", "Ⅻab", false).as_deref(), Some("ab"));
    assert!(whole(r"\p{Ll}", "ª", false).is_none());
    assert!(whole(r"\p{Lu}", "ǅ", false).is_none());
    assert_eq!(whole(r"\d+", "١٢٣", false).as_deref(), Some("١٢٣"));
}

#[test]
fn groupsThatTookNoPartAreNone() {
    assert_eq!(groups("(a)|(b)", "b", false), Some(vec![Some("b".into()), None, Some("b".into())]));
    assert_eq!(groups("(a*)*b", "aab", false), Some(vec![Some("aab".into()), Some(String::new())]));
    assert_eq!(groups("(a+?)(b*)", "aabb", false), Some(vec![Some("a".into()), Some("a".into()), Some(String::new())]));
}

#[test]
fn lookaheadAndScopedFlags() {
    assert_eq!(whole("x(?!y)", "xyxz", false).as_deref(), Some("x"));
    assert_eq!(whole("(?i:ab)c", "ABc", false).as_deref(), Some("ABc"));
    assert!(whole("(?i:ab)c", "ABC", false).is_none());
    assert_eq!(whole("^(?:a|ab)c$", "abc", false).as_deref(), Some("abc"));
}

#[test]
fn brokenPatternsAreRefused() {
    for pattern in ["(", "[z-a]", "a**", r"\p{Nonsense}"] {
        assert!(Regex::new(pattern, false).is_err(), "{pattern}");
    }
}
