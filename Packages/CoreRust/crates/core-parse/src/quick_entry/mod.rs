//! Quick entry beyond one line: bank texts and pastes, corrections, tips, several operations in
//! a line, template blanks, habits and places.

pub(crate) mod bank_dates;
pub mod bank_merchants;
pub mod bank_message;
pub mod bank_paste;
pub(crate) mod bank_scan;
pub mod bank_text_parser;
pub mod correction_line;
pub mod habit_ordering;
pub mod multi_entry_line;
pub mod place_suggestions;
pub mod template_blank;
pub mod tip_line;

pub use bank_merchants::{BankMerchantResolved, BankMerchants};
pub use bank_message::*;
pub use bank_paste::*;
pub use bank_text_parser::BankTextParser;
pub use correction_line::*;
pub use habit_ordering::*;
pub use multi_entry_line::*;
pub use place_suggestions::*;
pub use template_blank::TemplateBlank;
pub use tip_line::*;
