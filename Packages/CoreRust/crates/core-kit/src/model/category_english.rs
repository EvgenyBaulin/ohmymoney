//! Port of CoreKit/Model/CategoryEnglish.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// What makes an English name of a category on the device. The app supplies it; the core only
/// cleans the answer.
pub trait CategoryNameTranslating: Send + Sync {
    fn is_available(&self) -> bool;
    fn english(&self, name: &str) -> Option<String>;
}

impl CategoryTranslation {
    pub const LONGEST: usize = 80;

    /// The first line of an answer that says anything, without quotes, spaces and final points;
    /// `None` when nothing is left or it is longer than a name.
    pub fn cleaned(answer: &str) -> Option<String> {
        const QUOTES: &str = "\"'«»“”„`";
        let is_line_break =
            |c: char| matches!(c, '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
        let first_line = answer.split(is_line_break).find(|line| !text::trimmed_spaces(line).is_empty()).unwrap_or("");
        let strip = |value: &str| -> String {
            value.trim_matches(|c: char| text::is_whitespace_only(c) || QUOTES.contains(c)).to_string()
        };
        let mut name = strip(first_line);
        while name.ends_with('.') {
            name.pop();
        }
        let name = strip(&name);
        if name.is_empty() || text::count(&name) > Self::LONGEST {
            return None;
        }
        Some(name)
    }
}
