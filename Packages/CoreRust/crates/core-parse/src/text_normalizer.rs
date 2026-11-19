//! Words of the entry line and the text folding shared by the parser and the dictionaries.

use std::collections::BTreeSet;

use core_kit::kit::{character, text};
use core_kit::model::ParserVocabulary;
use unicode_segmentation::UnicodeSegmentation;

use crate::entry_language::{EntryLanguageWords, EntryLexicon};
use crate::expression::ExpressionLexer;
use core_kit::kit::starter_language::StarterLanguage;

/// `String.lowercased()` of Swift: every scalar mapped on its own, without the context rules
/// (a final sigma stays σ).
pub fn lowercased(written: &str) -> String {
    written.chars().flat_map(char::to_lowercase).collect()
}

/// `String.uppercased()` of Swift, scalar by scalar.
pub fn uppercased(written: &str) -> String {
    written.chars().flat_map(char::to_uppercase).collect()
}

/// Text folding shared by the parser and the dictionaries.
pub struct TextNormalizer;

const EDGE_PUNCTUATION: &[&str] =
    &[".", ",", ";", ":", "!", "?", "\"", "'", "\u{00AB}", "\u{00BB}", "(", ")", "[", "]", "\u{2026}", "\u{2014}", "-"];

/// Every quote that may stand on either side of a number, whichever way round a language
/// writes it. None of them is ever part of a number.
const QUOTES: &[&str] = &[
    "\"", "'", "\u{00AB}", "\u{00BB}", "\u{201C}", "\u{201D}", "\u{201E}", "\u{2018}", "\u{2019}", "\u{201A}",
    "\u{2039}", "\u{203A}",
];

/// What may close a number without being part of it besides the quotes: the punctuation of a
/// sentence.
const AMOUNT_TRAILING_EXTRA: &[&str] = &[".", ",", ";", ":", "!", "?", "\u{2026}"];

/// Endings a Russian word may change when it is declined. Only the last one is dropped.
const SOFT_ENDINGS: &[&str] = &["а", "е", "и", "о", "у", "ы", "э", "ю", "я", "ь", "й"];

impl TextNormalizer {
    pub fn normalized(written: &str) -> String {
        let folded: String =
            lowercased(written).graphemes(true).map(|c| if c == "ё" || c == "е\u{308}" { "е" } else { c }).collect();
        trimming(&folded, |c| EDGE_PUNCTUATION.contains(&c), |c| EDGE_PUNCTUATION.contains(&c))
    }

    pub fn amount_text(written: &str) -> String {
        trimming(written, |c| QUOTES.contains(&c), |c| QUOTES.contains(&c) || AMOUNT_TRAILING_EXTRA.contains(&c))
    }

    pub fn trimming_edge_punctuation(written: &str) -> String {
        trimming(written, |c| EDGE_PUNCTUATION.contains(&c), |c| EDGE_PUNCTUATION.contains(&c))
    }

    /// "Ани" and "Аня", "Пятёрочке" and "Пятёрочка": one changed ending is still the same name.
    /// Used only right after a marker word ("для", "в"), never for a blind scan. The one
    /// two-letter ending read is «-ой» of a feminine surname behind «для».
    pub fn loosely_equal(lhs: &str, rhs: &str) -> bool {
        if lhs == rhs {
            return true;
        }
        if text::count(lhs) < 3 || text::count(rhs) < 3 {
            return false;
        }
        let right = stems(rhs);
        stems(lhs).iter().any(|s| right.contains(s))
    }

    /// A person's name in any case after «с», «за» and the like: «Машей», «Петей», «Андреем» —
    /// the instrumental endings `loosely_equal` does not read — as well as «Машу», «Маше».
    pub fn same_person(lhs: &str, rhs: &str) -> bool {
        if Self::loosely_equal(lhs, rhs) {
            return true;
        }
        if text::count(lhs) < 4 || text::count(rhs) < 3 {
            return false;
        }
        let right = stems(rhs);
        ["ей", "ем", "ём", "ом"].iter().any(|ending| lhs.ends_with(ending) && right.contains(&drop_last(lhs, 2)))
    }
}

fn drop_last(written: &str, n: usize) -> String {
    let characters = text::characters(written);
    characters[..characters.len().saturating_sub(n)].concat()
}

fn stems(written: &str) -> Vec<String> {
    let mut stems = Vec::new();
    let characters = text::characters(written);
    match characters.last() {
        Some(last) if SOFT_ENDINGS.contains(last) => stems.push(drop_last(written, 1)),
        _ => stems.push(written.to_string()),
    }
    if written.ends_with("ой") {
        stems.push(drop_last(written, 2));
    }
    stems.into_iter().filter(|s| text::count(s) >= 2).collect()
}

fn trimming(written: &str, leading: impl Fn(&str) -> bool, trailing: impl Fn(&str) -> bool) -> String {
    let characters = text::characters(written);
    let mut start = 0;
    let mut end = characters.len();
    while start < end && leading(characters[start]) {
        start += 1;
    }
    while end > start && trailing(characters[end - 1]) {
        end -= 1;
    }
    characters[start..end].concat()
}

/// One word of the entry line, remembered together with the offset it starts at so tokens can
/// be highlighted later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputWord {
    /// Exactly as typed — this is what ends up in the note.
    pub original: String,
    /// Lower case, "ё" folded into "е", punctuation trimmed off both ends. Used for every
    /// dictionary and keyword comparison.
    pub normalized: String,
    /// The part that may still be read as a number. The currency pass shortens it when the
    /// currency is glued to the amount ("250р" → "250").
    pub amount_text: String,
    /// Offset of the first character in the line, in characters.
    pub start: usize,
    pub claimed: bool,
    /// A currency glued to the number but switched off in the settings ("250usd" with the
    /// dollar off). The number is still read; this text stays in the note.
    pub ignored_currency: Option<String>,
}

/// Spaces people paste as a thousand separator: `1 250,50` must stay one amount.
const HARD_SPACES: &[&str] = &["\u{00A0}", "\u{202F}", "\u{2009}"];

/// Characters that take no room and say nothing, brought in by pasted text: a zero-width space,
/// a word joiner, a byte order mark, a soft hyphen.
const INVISIBLE: &[&str] = &["\u{200B}", "\u{2060}", "\u{FEFF}", "\u{00AD}"];

impl InputWord {
    pub fn new(original: &str, start: usize) -> Self {
        InputWord {
            original: original.to_string(),
            normalized: TextNormalizer::normalized(original),
            amount_text: TextNormalizer::amount_text(original),
            start,
            claimed: false,
            ignored_currency: None,
        }
    }

    /// Splits a line into words. A non-breaking or thin space breaks a word everywhere but
    /// between two digits, where it groups thousands.
    pub fn split(line: &str) -> Vec<InputWord> {
        let characters = text::characters(line);
        let mut words = Vec::new();
        let mut buffer: Vec<&str> = Vec::new();
        let mut buffer_start = 0;
        for (offset, c) in characters.iter().enumerate() {
            if INVISIBLE.contains(c) {
                continue;
            }
            let breaks = if HARD_SPACES.contains(c) {
                !buffer.last().is_some_and(|b| ExpressionLexer::is_digit(b))
                    || !characters[offset + 1..]
                        .iter()
                        .find(|n| !INVISIBLE.contains(n))
                        .is_some_and(|n| ExpressionLexer::is_digit(n))
            } else {
                character::is_whitespace(c)
            };
            if breaks {
                if !buffer.is_empty() {
                    words.push(InputWord::new(&buffer.concat(), buffer_start));
                    buffer.clear();
                }
                continue;
            }
            if buffer.is_empty() {
                buffer_start = offset;
            }
            buffer.push(c);
        }
        if !buffer.is_empty() {
            words.push(InputWord::new(&buffer.concat(), buffer_start));
        }
        words
    }

    /// The bilingual path is unchanged. Other languages additionally accept local decimal
    /// digits, thousand words, and adjacent keywords and numbers on keyboards that omit word
    /// spaces.
    pub fn localized_split(line: &str, lexicon: &EntryLexicon, vocabulary: &ParserVocabulary) -> Vec<InputWord> {
        let Some(local) = &lexicon.localized else { return Self::split(line) };
        let protected = vocabulary
            .people
            .iter()
            .chain(&vocabulary.places)
            .chain(&vocabulary.payment_methods)
            .chain(&vocabulary.events)
            .chain(&vocabulary.goals)
            .chain(&vocabulary.debts)
            .chain(vocabulary.cards.iter().map(|c| &c.entry));
        let names: BTreeSet<String> =
            protected.flat_map(|e| e.spellings()).map(|s| TextNormalizer::normalized(&s)).collect();
        let compact = matches!(
            lexicon.language,
            StarterLanguage::ChineseSimplified
                | StarterLanguage::ChineseTraditional
                | StarterLanguage::Ja
                | StarterLanguage::Ko
                | StarterLanguage::Th
        );
        let mut keywords: Vec<String> = [
            local.today,
            local.yesterday,
            local.day_before_yesterday,
            local.income,
            local.salary,
            local.expense,
            local.refund,
            local.reimbursement,
            local.transfer,
            local.debt,
            local.goal,
            local.from,
            local.to,
        ]
        .iter()
        .flat_map(|t| EntryLanguageWords::alternatives(t))
        .filter(|k| !k.contains(' '))
        .collect();
        keywords.sort_by_key(|k| std::cmp::Reverse(text::count(k)));
        let mut result = Vec::new();
        for word in Self::split(line) {
            let parts = if compact && !names.contains(&word.normalized) {
                compact_parts(&word, &keywords, &names, lexicon)
            } else {
                vec![word]
            };
            for mut part in parts {
                part.amount_text = if lexicon.is_thousand(&part.normalized) {
                    "k".into()
                } else {
                    lexicon.amount_text(&part.amount_text)
                };
                result.push(part);
            }
        }
        result
    }
}

fn compact_parts(
    word: &InputWord,
    keywords: &[String],
    names: &BTreeSet<String>,
    lexicon: &EntryLexicon,
) -> Vec<InputWord> {
    let characters = text::characters(&word.original);
    let mut known_names: Vec<&String> = names.iter().collect();
    known_names.sort_by_key(|n| std::cmp::Reverse(text::count(n)));
    let starts_with = |from: usize, prefix: &str| lowercased(&characters[from..].concat()).starts_with(prefix);
    let numeric_at = |index: usize, separators: bool| {
        text::characters(&lexicon.amount_text(characters[index])).first().is_some_and(|c| {
            ExpressionLexer::is_digit(c)
                || ExpressionLexer::operator_kind(c).is_some()
                || (separators && ExpressionLexer::is_decimal_separator(c))
        })
    };
    let mut cursor = 0;
    let mut parts = Vec::new();
    while cursor < characters.len() {
        let matched = known_names
            .iter()
            .map(|n| n.as_str())
            .find(|n| starts_with(cursor, n))
            .or_else(|| keywords.iter().map(String::as_str).find(|k| starts_with(cursor, k)));
        if let Some(found) = matched {
            let length = text::count(found);
            let end = (cursor + length).min(characters.len());
            parts.push(InputWord::new(&characters[cursor..end].concat(), word.start + cursor));
            cursor = end.max(cursor + 1);
            continue;
        }
        // Keep an unknown name or note whole. A trailing amount can still stand next to it.
        let numeric = numeric_at(cursor, false);
        let mut end = cursor + 1;
        while end < characters.len() {
            if numeric_at(end, true) != numeric {
                break;
            }
            if !numeric && keywords.iter().any(|k| starts_with(end, k)) {
                break;
            }
            end += 1;
        }
        parts.push(InputWord::new(&characters[cursor..end].concat(), word.start + cursor));
        cursor = end;
    }
    parts
}
