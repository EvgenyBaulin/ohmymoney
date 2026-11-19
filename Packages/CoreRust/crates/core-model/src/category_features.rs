//! What the model sees of an operation.
//!
//! Everything here is part of the model file: change how a word is cut and every count in every
//! saved model means something else. So it is frozen, `VERSION` says which freezing this is, and
//! a file made under another one is refused rather than misread.

use std::collections::BTreeSet;

use core_kit::Uuid;
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

/// Bumped whenever anything in this file changes what it produces.
pub const VERSION: i64 = 1;

/// A note is a line, not a document. These bound what one operation can cost.
pub const WORD_LIMIT: usize = 40;
pub const GRAM_LIMIT: usize = 120;

/// Swift's `Character.isLetter`: the first scalar of the character is alphabetic.
fn is_letter(character: &str) -> bool {
    character.chars().next().is_some_and(char::is_alphabetic)
}

/// Swift's `isNumber && isASCII` for a character: one ASCII scalar that is a digit (`asciiValue`
/// is there for one ASCII scalar or CR LF, and CR LF is no number).
fn is_ascii_digit(character: &str) -> bool {
    let mut scalars = character.chars();
    matches!((scalars.next(), scalars.next()), (Some(c), None) if c.is_ascii_digit())
}

/// One shape for text before anything is counted:
///
/// * composed form, so «ё» typed two ways is one letter;
/// * lower case scalar by scalar, as Swift's `lowercased()`: not dependent on a locale, so the
///   Turkish `I` is no trap here, and with no context either — a final «Σ» is «σ», not «ς»;
/// * `ё` folded to `е`, as the rest of the app folds it;
/// * anything that is not a letter or an ASCII digit becomes a space, so punctuation, currency
///   signs and emoji cannot make two spellings of one word;
/// * every run of digits becomes `#`, so «заказ 12345» and «заказ 67» are the same order.
///
/// Characters are what a reader sees as one — grapheme clusters, as Swift's `Character`.
pub fn normalize(text: &str) -> String {
    let lowered: String = text.nfc().flat_map(char::to_lowercase).collect();
    let mut folded = String::with_capacity(lowered.len());
    let mut in_number = false;
    for character in lowered.graphemes(true) {
        if is_ascii_digit(character) {
            if !in_number {
                folded.push('#');
                in_number = true;
            }
            continue;
        }
        in_number = false;
        if character == "ё" {
            folded.push('е');
        } else if is_letter(character) {
            folded.push_str(character);
        } else {
            folded.push(' ');
        }
    }
    split_words(&folded).join(" ")
}

/// The pieces of `text` between characters that are a lone space. Swift splits the folded text by
/// its characters, and a space followed by a mark that is a letter of its own — a vowel sign at
/// the start of a word — is one character there, not a space.
fn split_words(text: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut start = 0;
    for (offset, character) in text.grapheme_indices(true) {
        if character == " " {
            if offset > start {
                words.push(&text[start..offset]);
            }
            start = offset + 1;
        }
    }
    if text.len() > start {
        words.push(&text[start..]);
    }
    words
}

/// The words of a note, each counted once however often it is repeated: a word said three times
/// is not three times the evidence.
pub fn words(text: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut words = Vec::new();
    for word in split_words(&normalize(text)) {
        if !seen.insert(word.to_string()) {
            continue;
        }
        words.push(word.to_string());
        if words.len() == WORD_LIMIT {
            break;
        }
    }
    words
}

/// Three-letter grams inside each word, with the edges of the word marked. Inside a word and not
/// across the whole line, so word order means nothing and an ending cannot hide a word from
/// itself — «кофе» and «кофею» still share three grams of four.
pub fn grams(text: &str) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut grams = Vec::new();
    for word in split_words(&normalize(text)) {
        let padded = format!("_{word}_");
        let characters: Vec<&str> = padded.graphemes(true).collect();
        if characters.len() < 3 {
            continue;
        }
        for start in 0..=(characters.len() - 3) {
            let gram: String = characters[start..start + 3].concat();
            if !seen.insert(gram.clone()) {
                continue;
            }
            grams.push(gram);
            if grams.len() == GRAM_LIMIT {
                return grams;
            }
        }
    }
    grams
}

/// Thresholds in whole rubles, about three to a decade. A bucket is found by comparing, not by
/// taking a logarithm: the same amount gives the same bucket on every platform, for ever.
pub const AMOUNT_THRESHOLDS: [i64; 13] =
    [50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000, 20_000, 50_000, 100_000, 200_000, 500_000];

pub fn amount_bucket(whole: i64) -> i64 {
    AMOUNT_THRESHOLDS.iter().filter(|threshold| whole >= **threshold).count() as i64
}

/// Every key of one example, sorted and without repeats. Sorted because the order the model walks
/// its features in must never depend on how a map happened to hash.
pub fn keys(
    text: &str,
    place: Option<Uuid>,
    payment_method: Option<Uuid>,
    for_whom: &str,
    person: Option<Uuid>,
    weekday: i64,
    amount_whole: i64,
) -> Vec<String> {
    let mut keys = BTreeSet::new();
    for word in words(text) {
        keys.insert(format!("w:{word}"));
    }
    for gram in grams(text) {
        keys.insert(format!("c:{gram}"));
    }
    keys.insert(format!("p:{}", place.map(|p| p.uuid_string()).unwrap_or_else(|| "none".into())));
    keys.insert(format!("m:{}", payment_method.map(|p| p.uuid_string()).unwrap_or_else(|| "none".into())));
    keys.insert(format!("f:{for_whom}"));
    if let Some(person) = person {
        keys.insert(format!("fp:{}", person.uuid_string()));
    }
    keys.insert(format!("d:{weekday}"));
    keys.insert(format!("a:{}", amount_bucket(amount_whole)));
    keys.into_iter().collect()
}
