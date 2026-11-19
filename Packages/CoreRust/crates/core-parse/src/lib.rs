//! Reading what a person types: the entry line on 24+ languages, formulas, dates, bank texts,
//! receipts, questions. A port of the Swift target `CoreParse`: the same readings to the
//! character.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod auto_entry;
pub mod command_palette;
pub mod entry_language;
pub mod exact_fraction;
pub mod expression;
pub mod input_line_parser;
pub mod lexicon;
pub mod product_page_parser;
pub mod questions;
pub mod quick_entry;
pub mod rate_text;
pub mod reading;
pub mod receipt;
pub mod regex;
pub mod screenshot_match;
pub mod shared_import;
pub mod sms_format;
pub mod tag_text;
pub mod text_normalizer;
pub mod wide_decimal;

pub use entry_language::{EntryLanguageWords, EntryLexicon};
pub use exact_fraction::ExactFraction;
pub use expression::{ExpressionEvaluator, ExpressionLexer, NumberRule};
pub use input_line_parser::InputLineParser;
pub use reading::{CashbackReading, InputLineReading, TermReading, TermUnit};
pub use text_normalizer::{InputWord, TextNormalizer};
