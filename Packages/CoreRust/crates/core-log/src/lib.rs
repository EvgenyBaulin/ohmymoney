//! The journal of the OhMyMoney core: what a line is, how it is written, how the files roll
//! round, and the filter that checks a journal holds no amount, title or name. A port of the
//! Swift target `CoreLog`: the same lines to the byte.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod log_event;
pub mod log_level;
pub mod log_privacy;
pub mod log_rotation;
pub mod log_value;

pub use log_event::{LogEvent, LogLine};
pub use log_level::{LogCategory, LogLevel};
pub use log_privacy::LogPrivacy;
pub use log_rotation::LogRotation;
pub use log_value::{LogPair, LogValue};
