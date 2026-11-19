//! Formats of bank messages: a regular expression with named columns, read into a bank
//! message. Built-in formats, a folder of formats, the owner's own, and the proposal of a
//! format from a message the scanner read.

pub mod format;
pub mod sms_built_in_formats;
pub mod sms_format_folder;
pub mod sms_format_library;
pub mod sms_format_proposal;
pub mod sms_format_reading;
pub mod sms_format_validator;

pub use format::{SmsColumn, SmsFormat, SmsFormatProblem};
pub use sms_format_folder::*;
pub use sms_format_library::*;
pub use sms_format_proposal::SmsFormatProposal;
pub use sms_format_reading::*;
pub use sms_format_validator::SmsFormatValidator;
