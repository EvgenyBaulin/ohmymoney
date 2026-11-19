//! Several operations in one line, split by «;»: «кофе 300; такси 500».

use core_kit::DateOnly;
use core_kit::kit::text;
use core_kit::model::{ParsedInput, TransactionKind};

use crate::input_line_parser::InputLineParser;

#[derive(Debug, Clone, PartialEq)]
pub struct MultiEntryPart {
    pub text: String,
    pub parsed: ParsedInput,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultiEntryReading {
    pub parts: Vec<MultiEntryPart>,
    pub truncated: bool,
}

impl MultiEntryReading {
    pub fn is_batch(&self) -> bool {
        self.parts.len() > 1
    }

    pub fn is_saveable(&self) -> bool {
        !self.parts.is_empty() && !self.truncated && self.parts.iter().all(|p| p.parsed.is_saveable())
    }

    pub fn first_problem(&self) -> Option<usize> {
        self.parts.iter().position(|p| !p.parsed.is_saveable())
    }
}

pub struct MultiEntryLine;

impl MultiEntryLine {
    pub const MAX_PARTS: usize = 30;

    pub fn split(line: &str) -> Vec<String> {
        text::split_where(line, |c| c == ";" || c == "；", usize::MAX, true)
            .into_iter()
            .map(|piece| text::trimmed(piece).to_string())
            .filter(|piece| !piece.is_empty())
            .collect()
    }

    pub fn contains_separator(line: &str) -> bool {
        line.contains(';') || line.contains('；')
    }

    pub fn read(
        line: &str,
        parser: &InputLineParser,
        today: DateOnly,
        kind: Option<TransactionKind>,
    ) -> MultiEntryReading {
        let all = Self::split(line);
        let truncated = all.len() > Self::MAX_PARTS;
        let parts = all
            .into_iter()
            .take(Self::MAX_PARTS)
            .map(|part| {
                let parsed = parser.parse(&part, today, kind);
                MultiEntryPart { text: part, parsed }
            })
            .collect();
        MultiEntryReading { parts, truncated }
    }
}
