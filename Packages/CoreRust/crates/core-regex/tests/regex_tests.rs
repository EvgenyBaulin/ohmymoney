//! The meanings of ICU (`NSRegularExpression`) the statement profiles rely on. Every expectation
//! here was taken from Foundation; the full cross-check is the `CoreCSV/regex` vector topic.
#![allow(non_snake_case)]

use core_regex::Regex;

fn groups(pattern: &str, text: &str, insensitive: bool) -> Option<Vec<Option<String>>> {
    let regex = Regex::new(pattern, insensitive).expect("pattern compiles");
    regex.first_match(text).map(|m| (0..m.len()).map(|i| m.group(i, text).map(String::from)).collect())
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

// The tests the engine of the bank messages, receipts and product pages brought with it.

fn captured(pattern: &str, text: &str) -> Option<Vec<Option<String>>> {
    let regex = Regex::new(pattern, false).unwrap();
    regex.first_match(text).map(|m| (0..=regex.group_count()).map(|i| m.group(i, text).map(String::from)).collect())
}

#[test]
fn the_patterns_of_this_core_read() {
    let sber = r"^(?:MIR|VISA|MC|MASTERCARD|MAESTRO)-?(\d{4}) (\d{2}:\d{2}) (?:Покупка|Оплата) ([\d.]+)р (.+?) Баланс: ([\d.]+)р$";
    let found = captured(sber, "MIR-1111 07:55 Покупка 450р SAMPLE CAFE Баланс: 12300р").unwrap();
    assert_eq!(found[1].as_deref(), Some("1111"));
    assert_eq!(found[4].as_deref(), Some("SAMPLE CAFE"));
    assert_eq!(found[5].as_deref(), Some("12300"));
    let time = r"(?<![\d:])([01]?\d|2[0-3]):([0-5]\d)(?::([0-5]\d))?(?![\d])";
    assert_eq!(captured(time, "Время 18:32:05").unwrap()[1].as_deref(), Some("18"));
    assert_eq!(captured(time, "Время 18:32:05").unwrap()[3].as_deref(), Some("05"));
    assert!(captured(time, "123:45").is_none());
    let html = Regex::new(r"(?s)<!--.*?-->", false).unwrap();
    assert_eq!(html.replace_all("a<!-- x\ny -->b<!--z-->c", ""), "abc");
    let meta = Regex::new(r#"(?is)<meta\b((?:[^>"']|"[^"]*"|'[^']*')*)>"#, false).unwrap();
    assert_eq!(meta.matches("<META name='a'><meta content=\"b>c\">").len(), 2);
    let letters = Regex::new(r"(?:^|[^\p{L}])(?:ФН)[\s:№#.=-]*([0-9oо][0-9oо \x{00A0}]*)", false).unwrap();
    assert_eq!(letters.first_match("ФН: 9960 4403").unwrap().group(1, "ФН: 9960 4403"), Some("9960 4403"));
    assert!(Regex::new("(unclosed", false).is_err());
    assert!(Regex::new("[z-a]", false).is_err());
    let named = Regex::new("(a)(?:b)(?<name>c)", false).unwrap();
    assert_eq!(named.group_count(), 2);
    assert_eq!(named.group_index("name"), Some(2));
    assert_eq!(Regex::escaped("1.5$ (x)"), r"1\.5\$ \(x\)");
}

#[test]
fn a_huge_text_fails_to_match_rather_than_overflowing_the_stack() {
    let tag = Regex::new(r#"(?is)<meta\b((?:[^>"']|"[^"]*"|'[^']*')*)>"#, false).unwrap();
    let short = format!("<meta {}>", "a".repeat(250));
    assert_eq!(tag.matches(&short).len(), 1);
    let long = format!("<meta {}>", "a".repeat(20_000));
    assert_eq!(tag.matches(&long).len(), 1);
    let huge = format!("<meta {}>", "a".repeat(400_000));
    let _ = tag.matches(&huge);
}

#[test]
fn multilineAndFreeSpacingFlags() {
    assert_eq!(whole("(?m)^b$", "a\nb\nc", false).as_deref(), Some("b"));
    assert!(whole("^b$", "a\nb\nc", false).is_none());
    assert_eq!(whole("(?x) a b # comment\n c", "abc", false).as_deref(), Some("abc"));
    assert_eq!(whole("(?s)a.b", "a\nb", false).as_deref(), Some("a\nb"));
    assert_eq!(whole("(?<=x)y", "xy", false).as_deref(), Some("y"));
    assert!(whole("(?<!x)y", "xy", false).is_none());
}

#[test]
fn aPatternOfTheCoreThatDoesNotCompileMatchesNothing() {
    let broken = Regex::known("(unclosed");
    assert!(!broken.is_match("unclosed"));
    assert_eq!(broken.group_count(), 0);
}
