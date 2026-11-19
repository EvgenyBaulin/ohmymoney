//! Reads «#отпуск #турция» out of a line: a word that starts with «#», has letters, digits,
//! «-» or «_» only and at least one letter. «#1» and «a#b» are not tags and stay in the text. A
//! comma or a full stop at the end of the word is punctuation, not part of the tag.

use std::collections::HashSet;

use core_kit::kit::{character, text};
use core_kit::model::tags::TagName;

/// A line with its tags taken out.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TaggedText {
    /// The line without the tag words, the spaces closed up.
    pub text: String,
    /// The tags in the order written, each once (two spellings of one name are one tag), as
    /// first typed and without the «#».
    pub tags: Vec<String>,
}

pub struct TagText;

const TRAILING: [char; 7] = [',', '.', ';', ':', '!', '?', ')'];

impl TagText {
    pub fn extract(line: &str) -> TaggedText {
        let mut kept: Vec<&str> = Vec::new();
        let mut tags = Vec::new();
        let mut seen = HashSet::new();
        for word in text::split_where(line, character::is_whitespace, usize::MAX, true) {
            match word.starts_with('#').then(|| Self::tag_name(word)).flatten() {
                Some(name) => {
                    if seen.insert(TagName::key(&name)) {
                        tags.push(name);
                    }
                }
                None => kept.push(word),
            }
        }
        TaggedText { text: kept.join(" "), tags }
    }

    fn tag_name(word: &str) -> Option<String> {
        TagName::normalized(word.trim_end_matches(TRAILING))
    }
}
