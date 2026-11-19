//! The rows of another application's table, read into operations with the mapping of its columns.
//! Transfers between that application's accounts are counted, not moved: the two sides would be
//! two operations here.

use std::collections::BTreeSet;

use core_kit::kit::name_key::NameKey;
use core_kit::kit::text;
use core_kit::model::CategoryKind;
use core_kit::{AmountE4, CurrencyCode, DateOnly};
use serde::{Deserialize, Serialize};

use super::migration_amounts;
use super::migration_columns::{MigrationMapping, MigrationRole};
use super::migration_dates;
use super::migration_table::MigrationTable;
use crate::statements::statement_descriptions::has_prefix;
use crate::statements::statement_model::{
    ImportedOperation, StatementCounterparty, StatementOperationKind, StatementUnparsedLine, StatementUnparsedReason,
};
use crate::statements::statement_text::collapse;
use crate::swift_text;

/// A category of the other application: its kind, its name and the name of its subcategory.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MigrationCategoryKey {
    pub kind: CategoryKind,
    pub parent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child: Option<String>,
}

impl MigrationCategoryKey {
    pub fn new(kind: CategoryKind, parent: &str, child: Option<&str>) -> Self {
        MigrationCategoryKey { kind, parent: parent.to_string(), child: child.map(String::from) }
    }

    /// The key that tells two categories apart: kind and the folded names.
    pub fn id(&self) -> String {
        [
            self.kind.raw_value().to_string(),
            NameKey::fold(&self.parent),
            NameKey::fold(self.child.as_deref().unwrap_or("")),
        ]
        .join("|")
    }

    pub fn title(&self) -> String {
        match &self.child {
            Some(child) => format!("{} / {}", self.parent, child),
            None => self.parent.clone(),
        }
    }
}

impl PartialOrd for MigrationCategoryKey {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// By kind, then by title without case.
impl Ord for MigrationCategoryKey {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        swift_text::order(self.kind.raw_value(), other.kind.raw_value())
            .then_with(|| swift_text::order(&text::lowercased(&self.title()), &text::lowercased(&other.title())))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MigrationOperation {
    pub operation: ImportedOperation,
    pub category: Option<MigrationCategoryKey>,
}

/// What the rows of a table make.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct MigrationParse {
    pub operations: Vec<MigrationOperation>,
    pub transfers: i64,
    pub zero_lines: i64,
    pub unparsed: Vec<StatementUnparsedLine>,
}

impl MigrationParse {
    pub fn period(&self) -> Option<(DateOnly, DateOnly)> {
        let days = self.operations.iter().map(|o| o.operation.moment.day);
        let first = days.clone().min()?;
        let last = days.max()?;
        Some((first, last))
    }

    /// The accounts of the file, each once (by folded name), in order of first use.
    pub fn account_names(&self) -> Vec<String> {
        let mut seen = BTreeSet::new();
        self.operations
            .iter()
            .map(|o| o.operation.account_ref.clone())
            .filter(|name| seen.insert(NameKey::fold(name)))
            .collect()
    }

    /// The categories of the file, each once, sorted.
    pub fn categories(&self) -> Vec<MigrationCategoryKey> {
        let mut seen = BTreeSet::new();
        let mut keys: Vec<MigrationCategoryKey> =
            self.operations.iter().filter_map(|o| o.category.clone()).filter(|k| seen.insert(k.id())).collect();
        keys.sort();
        keys
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Expense,
    Income,
    Refund,
    Transfer,
}

pub fn read(table: &MigrationTable, mapping: &MigrationMapping) -> MigrationParse {
    let mut result = MigrationParse::default();
    let profile_id = format!("migration.{}", mapping.source.raw_value());
    for (index, row) in table.rows.iter().enumerate() {
        let index = index as i64;
        let cell = |role: MigrationRole| table.cell(row, mapping.column(role));
        if !row.iter().any(|c| !text::trimmed_spaces(c).is_empty()) {
            continue;
        }
        let Some(moment) = migration_dates::parse(&cell(MigrationRole::Date), mapping.date_order) else {
            result.unparsed.push(StatementUnparsedLine {
                source_index: index,
                reason: StatementUnparsedReason::BadDate,
                amount: migration_amounts::parse(&cell(MigrationRole::Amount)).map(|r| r.amount),
            });
            continue;
        };
        let wording = kind(&cell(MigrationRole::Kind));
        // The money: one signed column, or a column each way.
        let mut amount: Option<AmountE4> = None;
        let mut cell_currency: Option<CurrencyCode> = None;
        let mut line_kind: Option<LineKind>;
        let mut account = cell(MigrationRole::Account);
        if mapping.column(MigrationRole::Income).is_some() || mapping.column(MigrationRole::Expense).is_some() {
            let income = migration_amounts::parse(&cell(MigrationRole::Income));
            let expense = migration_amounts::parse(&cell(MigrationRole::Expense));
            let incoming = income.as_ref().is_some_and(|r| !r.amount.is_zero());
            let outgoing = expense.as_ref().is_some_and(|r| !r.amount.is_zero());
            match (incoming, outgoing) {
                // Both sides filled: money moved between two accounts of the other application.
                (true, true) => line_kind = Some(LineKind::Transfer),
                (true, false) => {
                    amount = income.as_ref().map(|r| r.amount.magnitude());
                    cell_currency = income.as_ref().and_then(|r| r.currency.clone());
                    line_kind = Some(LineKind::Income);
                    let income_account = cell(MigrationRole::IncomeAccount);
                    if !income_account.is_empty() {
                        account = income_account;
                    }
                    if let Some(code) = currency_code(&cell(MigrationRole::IncomeCurrency)) {
                        cell_currency = Some(code);
                    }
                }
                (false, true) => {
                    amount = expense.as_ref().map(|r| AmountE4::new(r.amount.magnitude().raw.wrapping_neg()));
                    cell_currency = expense.as_ref().and_then(|r| r.currency.clone());
                    line_kind = Some(LineKind::Expense);
                }
                (false, false) => {
                    if income.is_some() || expense.is_some() {
                        result.zero_lines += 1;
                    } else {
                        result.unparsed.push(StatementUnparsedLine {
                            source_index: index,
                            reason: StatementUnparsedReason::AmountColumnsConflict,
                            amount: None,
                        });
                    }
                    continue;
                }
            }
        } else {
            let Some(reading) = migration_amounts::parse(&cell(MigrationRole::Amount)) else {
                result.unparsed.push(StatementUnparsedLine {
                    source_index: index,
                    reason: StatementUnparsedReason::BadAmount,
                    amount: None,
                });
                continue;
            };
            cell_currency = reading.currency.clone();
            let magnitude = reading.amount.magnitude();
            match wording {
                Some(LineKind::Expense) => {
                    amount = Some(AmountE4::new(magnitude.raw.wrapping_neg()));
                    line_kind = Some(LineKind::Expense);
                }
                Some(LineKind::Income) => {
                    amount = Some(magnitude);
                    line_kind = Some(LineKind::Income);
                }
                Some(LineKind::Refund) => {
                    amount = Some(magnitude);
                    line_kind = Some(LineKind::Refund);
                }
                Some(LineKind::Transfer) => line_kind = Some(LineKind::Transfer),
                None => {
                    amount = Some(reading.amount);
                    line_kind = Some(if reading.amount.is_negative() { LineKind::Expense } else { LineKind::Income });
                }
            }
        }
        if wording == Some(LineKind::Transfer) {
            line_kind = Some(LineKind::Transfer);
        }
        if line_kind == Some(LineKind::Transfer) {
            result.transfers += 1;
            continue;
        }
        let (Some(mut money), Some(kind_of_line)) = (amount, line_kind) else { continue };
        if money.is_zero() {
            result.zero_lines += 1;
            continue;
        }
        if kind_of_line == LineKind::Refund && money.is_negative() {
            money = money.magnitude();
        }
        // «Из» and «В»: which of the two is the account depends on the direction.
        let mut category_name = cell(MigrationRole::Category);
        if mapping.column(MigrationRole::From).is_some() || mapping.column(MigrationRole::To).is_some() {
            if kind_of_line == LineKind::Income {
                account = cell(MigrationRole::To);
                if category_name.is_empty() {
                    category_name = cell(MigrationRole::From);
                }
            } else {
                account = cell(MigrationRole::From);
                if category_name.is_empty() {
                    category_name = cell(MigrationRole::To);
                }
            }
        }
        let currency =
            currency_code(&cell(MigrationRole::Currency)).or(cell_currency).unwrap_or_else(|| CurrencyCode::new("RUB"));
        let category = category_key(
            &category_name,
            &cell(MigrationRole::Subcategory),
            if kind_of_line == LineKind::Income { CategoryKind::Income } else { CategoryKind::Expense },
        );
        let payee = cell(MigrationRole::Payee);
        let description = collapse(&cell(MigrationRole::Description));
        let comment = collapse(&cell(MigrationRole::Comment));
        // What the operation is called: the description, else the shop, else the comment, else the
        // category, so the line is never nameless.
        let title = category.as_ref().map(|c| c.title()).unwrap_or_default();
        let name =
            [&description, &payee, &comment, &title].into_iter().find(|s| !s.is_empty()).cloned().unwrap_or_default();
        let operation = ImportedOperation {
            profile_id: profile_id.clone(),
            source_index: index,
            account_ref: collapse(&account),
            moment,
            amount: money,
            currency,
            kind: if kind_of_line == LineKind::Refund {
                StatementOperationKind::PurchaseRefund
            } else {
                StatementOperationKind::Unknown
            },
            description: name.clone(),
            counterparty: StatementCounterparty {
                name: (!payee.is_empty()).then(|| payee.clone()),
                ..StatementCounterparty::default()
            },
            merchant: (!payee.is_empty()).then(|| payee.clone()),
            bank_category: category.as_ref().map(|c| c.title()),
            comment: if comment.is_empty() || swift_text::same(&comment, &name) { None } else { Some(comment) },
            ..ImportedOperation::default()
        };
        result.operations.push(MigrationOperation { operation, category });
    }
    result
}

/// The direction a «type» cell names, in Russian or English.
pub fn kind(raw: &str) -> Option<LineKind> {
    let folded = NameKey::fold(raw);
    let word = folded.trim_matches(|c| c == '.' || c == ' ');
    if word.is_empty() {
        return None;
    }
    let starts = |prefixes: &[&str]| prefixes.iter().any(|p| has_prefix(word, p));
    if starts(&["transfer", "перевод", "перемещ"]) {
        return Some(LineKind::Transfer);
    }
    if starts(&["возврат", "refund"]) {
        return Some(LineKind::Refund);
    }
    if starts(&["расход", "exp", "outcome", "трат", "списан"]) || word == "-" {
        return Some(LineKind::Expense);
    }
    if starts(&["доход", "inc", "поступ", "зачисл", "приход"]) || word == "+" {
        return Some(LineKind::Income);
    }
    None
}

/// The currency a currency cell names: a symbol or a code.
pub fn currency_code(raw: &str) -> Option<CurrencyCode> {
    let text = text::trimmed_spaces(raw);
    if text.is_empty() {
        return None;
    }
    if let Some(reading) = migration_amounts::parse(&format!("0 {text}"))
        && let Some(currency) = reading.currency
    {
        return Some(currency);
    }
    migration_amounts::word(text)
}

/// The key of a category cell; «Parent / Child» in one cell splits when there is no subcategory
/// column.
pub fn category_key(raw: &str, raw_child: &str, kind: CategoryKind) -> Option<MigrationCategoryKey> {
    let mut parent = collapse(raw);
    let mut child = collapse(raw_child);
    if child.is_empty()
        && let Some(position) = parent.find(" / ")
    {
        child = collapse(&parent[position + 3..]);
        parent = collapse(&parent[..position]);
    }
    if parent.is_empty() {
        return None;
    }
    Some(MigrationCategoryKey { kind, parent, child: if child.is_empty() { None } else { Some(child) } })
}
