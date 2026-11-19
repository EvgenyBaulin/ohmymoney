//! The shared value types and contracts of the OhMyMoney core — money, days, currencies and
//! the model every other part of the core builds on. A port of the Swift target `CoreKit`: the
//! same rules, the same numbers to the last unit, the same names.
//!
//! No floating point touches money, nothing here panics on data, and nothing here is unsafe.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

#[macro_use]
pub mod macros;
pub mod kit;
pub mod learning;
pub mod model;

pub use kit::amount_e4::AmountE4;
pub use kit::calendar_context::{CalendarContext, Clock, FixedClock, SystemClock, TimeOfDay};
pub use kit::core_error::{ArchiveProblem, CoreError};
pub use kit::currency_code::{CurrencyCode, Money};
pub use kit::date_only::{DateOnly, MonthKey};
pub use kit::instant::Instant;
pub use kit::uuid::Uuid;
pub use kit::zone::Zone;
pub use rust_decimal::Decimal;
