//! The analytics of the OhMyMoney core. A port of the Swift target `CoreAnalytics`, begun with
//! what every screen reads first: the `Ledger` — one flat list of every part of every live
//! operation, with the accounting rules of `core-accounting` already applied — the `Dataset` it
//! is built from, and the periods (`Period`, `DayRange`) its sums are asked for.
//!
//! No floating point touches money, nothing here panics on data, and nothing here is unsafe.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod dataset;
pub mod ledger;
pub mod period;

pub use dataset::{AnalyticsSettings, Dataset};
pub use ledger::{Ledger, LedgerChange, LedgerRow};
pub use period::{DayRange, Period, PeriodKind};
