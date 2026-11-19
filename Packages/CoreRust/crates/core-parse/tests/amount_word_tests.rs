//! The number inside a word of the entry line.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_kit::kit::text;
use core_parse::expression::ExpressionLexer;
use core_parse::text_normalizer::{InputWord, TextNormalizer};

#[test]
fn quotesAreNotPartOfTheNumber() {
    for (word, number) in [
        ("«250»", "250"),
        ("\"250\"", "250"),
        ("'250'", "250"),
        ("«2,5k»", "2,5k"),
        ("250…", "250"),
        ("250.", "250"),
        ("250,", "250"),
        ("250!", "250"),
        ("250?", "250"),
        ("250;", "250"),
        ("250:", "250"),
        ("«1 250,50»", "1 250,50"),
        ("(100+50).", "(100+50)"),
        ("250»,", "250"),
        ("\"250\".", "250"),
        ("\u{201C}250\u{201D}", "250"),
        ("\u{201E}250\u{201C}", "250"),
        ("\u{2018}250\u{2019}", "250"),
        ("\u{201A}250\u{2018}", "250"),
        ("\u{2039}250\u{203A}", "250"),
        ("\u{203A}250\u{2039}", "250"),
        ("\u{00BB}250\u{00AB}", "250"),
        ("\u{201D}250\u{201D}", "250"),
        ("\u{2019}250\u{2019}", "250"),
    ] {
        assert_eq!(TextNormalizer::amount_text(word), number, "{word}");
    }
}

#[test]
fn bracketsAndSignsStay() {
    for (word, number) in [("(250)", "(250)"), ("-250", "-250"), ("+250", "+250"), ("250-", "250-")] {
        assert_eq!(TextNormalizer::amount_text(word), number, "{word}");
    }
}

#[test]
fn aQuotedAmountIsTheAmount() {
    for line in [
        "кофе «250»",
        "кофе \"250\"",
        "кофе '250'",
        "кофе 250…",
        "кофе \u{201C}250\u{201D}",
        "кофе \u{201A}250\u{2018}",
        "кофе \u{2039}250\u{203A}",
        "кофе \u{00BB}250\u{00AB}",
    ] {
        let result = parse(line);
        assert_eq!(result.amount, Some(dec("250")), "«{line}»");
        assert_eq!(result.note, "кофе", "«{line}»");
    }
}

fn words(line: &str) -> Vec<String> {
    InputWord::split(line).into_iter().map(|w| w.original).collect()
}

#[test]
fn spacesAndInvisibleCharacters() {
    assert_eq!(words("кофе 1\u{00A0}250,50"), ["кофе", "1\u{00A0}250,50"]);
    assert_eq!(words("кофе 1\u{202F}250\u{2009}000"), ["кофе", "1\u{202F}250\u{2009}000"]);
    assert_eq!(words("вчера\u{00A0}кофе 250"), ["вчера", "кофе", "250"]);
    assert_eq!(words("кофе 250\u{00A0}"), ["кофе", "250"]);
    assert_eq!(words("кофе 12\u{200B}50"), ["кофе", "1250"]);
    assert_eq!(words("ко\u{00AD}фе 2\u{2060}5\u{FEFF}0"), ["кофе", "250"]);
    assert_eq!(words("  кофе   250  "), ["кофе", "250"]);
    assert!(words("").is_empty());
    assert_eq!(words("1 250"), ["1", "250"]);
    assert_eq!(InputWord::split("кофе  250").iter().map(|w| w.start).collect::<Vec<_>>(), [0, 6]);
}

#[test]
fn wordsOfRandomLines() {
    let mut state: u64 = 1_250;
    let mut below = |bound: usize| -> usize {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) % bound as u64) as usize
    };
    let alphabet = [
        "1", "2", "5", "0", "к", "о", "ф", "е", "a", ",", ".", "+", " ", " ", "\u{00A0}", "\u{202F}", "\u{2009}", "\t",
    ];
    let hard_spaces = ["\u{00A0}", "\u{202F}", "\u{2009}"];
    for _ in 0..20_000 {
        let count = 1 + below(16);
        let line: String = (0..count).map(|_| alphabet[below(alphabet.len())]).collect();
        let characters = text::characters(&line);
        let mut previous_end = 0;
        for word in InputWord::split(&line) {
            let letters = text::characters(&word.original);
            assert!(!letters.is_empty(), "«{line}»");
            assert!(!letters.iter().any(|l| *l == " " || *l == "\t"), "«{line}»");
            for (index, letter) in letters.iter().enumerate() {
                if !hard_spaces.contains(letter) {
                    continue;
                }
                let between = index > 0
                    && index + 1 < letters.len()
                    && ExpressionLexer::is_digit(letters[index - 1])
                    && ExpressionLexer::is_digit(letters[index + 1]);
                assert!(between, "«{line}»: «{}»", word.original);
            }
            assert!(word.start >= previous_end, "«{line}»");
            assert_eq!(characters[word.start..word.start + letters.len()], letters[..], "«{line}»");
            previous_end = word.start + letters.len();
        }
    }
}
