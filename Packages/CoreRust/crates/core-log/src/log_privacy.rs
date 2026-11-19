//! The check behind the privacy rule of the journal: the journal is run through a filter, and
//! the test fails if an amount, a title or a name got into a line.
//!
//! It is given what must never appear — the amounts, people, categories, places, events and
//! notes of whatever data the journal was gathered on — and says which of them did.

use core_kit::kit::{character, text};
use unicode_segmentation::UnicodeSegmentation;

pub struct LogPrivacy;

/// What may stand between the digits of one formatted amount: a space of any width, a comma,
/// a point, an apostrophe.
const SEPARATORS: &[&str] = &[" ", "\u{00A0}", "\u{202F}", "\u{2009}", ",", ".", "'", "\u{2019}"];

/// The shape of `LogLine::stamp`: `0` is any digit, `+` a sign.
const STAMP_SHAPE: &str = "0000-00-00T00:00:00.000+00:00";

impl LogPrivacy {
    /// Anything shorter than this is not evidence: a two-letter name or a one-digit amount
    /// would match half the alphabet and every line with a number in it.
    pub const SHORTEST_MEANINGFUL: usize = 3;

    pub fn offences(text: &str, values: &[&str]) -> Vec<String> {
        let lowered = text::lowercased(text);
        let tightened = without_whitespace(&lowered);
        let numbers_of_text = Self::numbers(text);
        let mut found = Vec::new();
        for value in values {
            let needle = text::lowercased(value);
            if text::count(&needle) < Self::SHORTEST_MEANINGFUL {
                continue;
            }
            if lowered.contains(&needle) {
                found.push(value.to_string());
                continue;
            }
            // «Кофе с молоком» in the log as «Кофесмолоком» is the same leak.
            let tight = without_whitespace(&needle);
            if text::count(&tight) >= Self::SHORTEST_MEANINGFUL && tightened.contains(&tight) {
                found.push(value.to_string());
                continue;
            }
            // An amount survives losing its separators: 12 345,67 → 1234567. Looked for inside
            // each number of the text, never across two: `upserted=15 removed=0` is not «1500».
            let digits: String = value.graphemes(true).filter(|c| character::is_number(c)).collect();
            if text::count(&digits) >= 4 && numbers_of_text.iter().any(|n| n.contains(&digits)) {
                found.push(value.to_string());
            }
        }
        found
    }

    /// The numbers of a text, each as its digits alone: a digit, and the digits that follow it
    /// through one separator at a time. The stamps of the journal's lines are left out first —
    /// a time is never an amount, and its seconds and thousandths would read as one number.
    pub fn numbers(text: &str) -> Vec<String> {
        let stripped = Self::without_stamps(text);
        let characters: Vec<&str> = stripped.graphemes(true).collect();
        let mut numbers = Vec::new();
        let mut current = String::new();
        for (index, c) in characters.iter().enumerate() {
            if character::is_number(c) {
                current.push_str(c);
            } else if !current.is_empty()
                && SEPARATORS.contains(c)
                && index + 1 < characters.len()
                && character::is_number(characters[index + 1])
            {
                continue;
            } else if !current.is_empty() {
                numbers.push(std::mem::take(&mut current));
            }
        }
        if !current.is_empty() {
            numbers.push(current);
        }
        numbers
    }

    pub fn without_stamps(text: &str) -> String {
        let characters: Vec<&str> = text.graphemes(true).collect();
        let shape: Vec<char> = STAMP_SHAPE.chars().collect();
        let mut kept = String::new();
        let mut index = 0;
        while index < characters.len() {
            if is_stamp(&characters, index, &shape) {
                kept.push(' ');
                index += shape.len();
            } else {
                kept.push_str(characters[index]);
                index += 1;
            }
        }
        kept
    }

    /// Every line of a journal, checked at once.
    pub fn offences_in_lines(lines: &[&str], values: &[&str]) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for line in lines {
            for value in Self::offences(line, values) {
                if !found.contains(&value) {
                    found.push(value);
                }
            }
        }
        found
    }
}

fn without_whitespace(text: &str) -> String {
    text.graphemes(true).filter(|c| !character::is_whitespace(c)).collect()
}

fn is_stamp(characters: &[&str], start: usize, shape: &[char]) -> bool {
    if start + shape.len() > characters.len() {
        return false;
    }
    shape.iter().enumerate().all(|(offset, s)| {
        let c = characters[start + offset];
        match s {
            '0' => character::is_ascii(c) && character::is_number(c),
            '+' => c == "+" || c == "-",
            other => c.chars().eq(std::iter::once(*other)),
        }
    })
}
