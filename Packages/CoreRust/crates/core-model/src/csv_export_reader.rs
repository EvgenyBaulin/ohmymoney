//! Reads the application's own CSV export back into the rows the model learns from.
//!
//! Three of the files are enough: the operations, their parts, and the categories so that a system
//! category can be told from an ordinary one. It reads and never writes. The day of an operation is
//! the day in the zone it was recorded in, and the amount is whole rubles rounded half away from
//! zero, as the application asks.

use std::collections::BTreeMap;
use std::path::Path;

use core_csv::export_tables::{CATEGORIES, TRANSACTION_PARTS, TRANSACTIONS};
use core_csv::{CsvError, csv_reader, csv_value};
use core_kit::kit::decimal_math;
use core_kit::model::{CategoryKind, CategorySource, SystemRole};
use core_kit::{CalendarContext, DateOnly, Uuid};

use crate::category_example::{CategoryExample, CategoryQuery};
use crate::category_model_options::recency;
use crate::category_training::{self, Row};

/// Why the export could not be read.
#[derive(Debug)]
pub enum ReaderError {
    Io(std::io::Error),
    Csv(CsvError),
}

impl std::fmt::Display for ReaderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReaderError::Io(error) => write!(f, "{error}"),
            ReaderError::Csv(error) => write!(f, "{error:?}"),
        }
    }
}

impl std::error::Error for ReaderError {}

type Records = Vec<BTreeMap<String, String>>;

pub struct CsvExportReader {
    transactions: Records,
    parts: Records,
    categories: Records,
    calendar: CalendarContext,
}

impl CsvExportReader {
    /// `calendar` is the owner's: the one the application reads days in.
    pub fn new(folder: &Path, calendar: CalendarContext) -> Result<Self, ReaderError> {
        let rows = |name: &str| -> Result<Records, ReaderError> {
            let data = std::fs::read(folder.join(name)).map_err(ReaderError::Io)?;
            csv_reader::dictionaries(&data).map_err(ReaderError::Csv)
        };
        Ok(CsvExportReader {
            transactions: rows(TRANSACTIONS.file_name)?,
            parts: rows(TRANSACTION_PARTS.file_name)?,
            categories: rows(CATEGORIES.file_name)?,
            calendar,
        })
    }

    /// The same reader over the bytes of the three files.
    pub fn from_data(
        transactions: &[u8],
        parts: &[u8],
        categories: &[u8],
        calendar: CalendarContext,
    ) -> Result<Self, ReaderError> {
        Ok(CsvExportReader {
            transactions: csv_reader::dictionaries(transactions).map_err(ReaderError::Csv)?,
            parts: csv_reader::dictionaries(parts).map_err(ReaderError::Csv)?,
            categories: csv_reader::dictionaries(categories).map_err(ReaderError::Csv)?,
            calendar,
        })
    }

    pub fn examples(&self) -> Vec<CategoryExample> {
        category_training::examples(&self.rows())
    }

    pub fn rows(&self) -> Vec<Row> {
        let mut system_role: BTreeMap<String, SystemRole> = BTreeMap::new();
        let mut parent_of: BTreeMap<String, String> = BTreeMap::new();
        for category in &self.categories {
            let Some(id) = category.get("id").filter(|id| !id.is_empty()) else {
                continue;
            };
            if let Some(value) = category.get("system_role").and_then(|role| SystemRole::from_raw_value(role)) {
                system_role.insert(id.clone(), value);
            }
            if let Some(parent) = category.get("parent_id").filter(|parent| !parent.is_empty()) {
                parent_of.insert(id.clone(), parent.clone());
            }
        }
        let mut by_id: BTreeMap<&str, &BTreeMap<String, String>> = BTreeMap::new();
        for transaction in &self.transactions {
            if let Some(id) = transaction.get("id") {
                by_id.insert(id, transaction);
            }
        }

        self.parts
            .iter()
            .filter_map(|part| {
                let part_id = uuid(part.get("id"))?;
                let transaction = by_id.get(part.get("transaction_id").map(String::as_str).unwrap_or(""))?;
                let category_id = part.get("category_id").map(String::as_str).unwrap_or("");
                let role = system_role
                    .get(category_id)
                    .copied()
                    .or_else(|| parent_of.get(category_id).and_then(|parent| system_role.get(parent).copied()));
                let moment = csv_value::read_instant(transaction.get("occurred_at").map(String::as_str).unwrap_or(""))?;
                let day = self.calendar.day_of_recorded(moment, non_empty(transaction.get("time_zone")));
                Some(Row {
                    part_id,
                    category_id: uuid(Some(&category_id.to_string())),
                    system_role: role,
                    category_source: CategorySource::from_raw_value(
                        part.get("category_source").map(String::as_str).unwrap_or(""),
                    )
                    .unwrap_or(CategorySource::Manual),
                    external_id: non_empty(transaction.get("external_id")).map(str::to_string),
                    is_deleted: non_empty(transaction.get("deleted_at")).is_some(),
                    query: CategoryQuery {
                        day,
                        weekday: weekday(day),
                        kind: if transaction.get("kind").map(String::as_str) == Some("income") {
                            CategoryKind::Income
                        } else {
                            CategoryKind::Expense
                        },
                        text: non_empty(part.get("note"))
                            .or_else(|| non_empty(transaction.get("note")))
                            .unwrap_or("")
                            .to_string(),
                        place_id: uuid(transaction.get("place_id")),
                        payment_method_id: uuid(transaction.get("payment_method_id")),
                        for_whom: non_empty(part.get("for_whom")).unwrap_or("me").to_string(),
                        for_person_id: uuid(part.get("for_person_id")),
                        amount_whole: whole(part.get("amount_rub").or_else(|| part.get("amount"))),
                    },
                })
            })
            .collect()
    }
}

fn non_empty(text: Option<&String>) -> Option<&str> {
    text.map(String::as_str).filter(|text| !text.is_empty())
}

/// `UUID(uuidString: text.uppercased())`, the upper case scalar by scalar as Swift's.
fn uuid(text: Option<&String>) -> Option<Uuid> {
    let text = non_empty(text)?;
    let upper: String = text.chars().flat_map(char::to_uppercase).collect();
    Uuid::parse(&upper)
}

/// The export writes an amount as a decimal string with a point; the model sees it in whole
/// rubles, rounded half away from zero, and only to find which bucket it falls in.
fn whole(text: Option<&String>) -> i64 {
    non_empty(text)
        .and_then(decimal_math::foundation_decimal)
        .and_then(|value| decimal_math::int64_rounding(value).ok())
        .unwrap_or(0)
}

/// The day of the week without a calendar: 1 is Monday. 1970-01-01 was a Thursday.
pub fn weekday(day: DateOnly) -> i64 {
    let number = recency::day_number(day);
    ((number % 7) + 7 + 3) % 7 + 1
}
