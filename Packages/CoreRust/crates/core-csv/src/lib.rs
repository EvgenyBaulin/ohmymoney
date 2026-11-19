//! The CSV of the OhMyMoney core: the export tables (60 files, one description for Export and the
//! transfer archive), reading and writing RFC 4180 CSV, pasted tables, the move from other apps
//! (CSV, XLSX) and the statements of banks. A port of the Swift target `CoreCSV`: the same files
//! byte for byte, the same rows, the same names.
//!
//! No floating point touches money, nothing here panics on data, and nothing here is unsafe.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod cell;
pub mod csv_reader;
pub mod csv_value;
pub mod csv_writer;
pub mod export_tables;
pub mod gregorian;
pub mod migration;
pub mod paste_table;
pub mod reconciliation_breakdown;
pub mod statements;
pub mod swift_text;

pub use csv_reader::CsvError;
pub use csv_writer::CsvWriter;
pub use export_tables::{ExportRow, ExportTable};
