//! The move from another application, planned: which lines are new, which the account already
//! has, which wait for a rate; and what writing the ticked ones makes.

use std::collections::{BTreeMap, BTreeSet};

use core_kit::model::{CategoryKind, Quality, TransactionEntry};
use core_kit::{CurrencyCode, DateOnly, Instant, Uuid};

use super::migration_rows::{MigrationCategoryKey, MigrationParse};
use crate::statements::statement_duplicates::{self, StatementExisting, StatementImportRecord, StatementManualEntry};
use crate::statements::statement_entry_builder::{
    self, EntryRequest, MIGRATION_SOURCE, StatementEntryChoice, StatementRubles,
};
use crate::statements::statement_model::ImportedOperation;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Disposition {
    New,
    Duplicate,
    LikelyDuplicate,
    WaitingForRate,
    NearestRate,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MigrationPreview {
    pub dispositions: Vec<Disposition>,
}

impl MigrationPreview {
    pub fn count(&self, disposition: Disposition) -> usize {
        self.dispositions.iter().filter(|d| **d == disposition).count()
    }

    /// The lines ticked at first: the new ones and those at the nearest known rate.
    pub fn default_ticks(&self) -> BTreeSet<usize> {
        (0..self.dispositions.len())
            .filter(|i| matches!(self.dispositions[*i], Disposition::New | Disposition::NearestRate))
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationWrite {
    pub entries: Vec<TransactionEntry>,
    pub imports: Vec<StatementImportRecord>,
}

/// The lookups a preview needs from the database.
pub struct PreviewLookups<'a> {
    pub account: &'a dyn Fn(&str) -> Option<Uuid>,
    pub existing: &'a dyn Fn(Uuid) -> Vec<StatementExisting>,
    pub manual: &'a dyn Fn(Uuid) -> Vec<StatementManualEntry>,
    pub has_rate: &'a dyn Fn(&ImportedOperation) -> bool,
    pub rate_is_provisional: &'a dyn Fn(&ImportedOperation) -> bool,
}

pub fn preview(parse: &MigrationParse, lookups: &PreviewLookups<'_>) -> MigrationPreview {
    let mut dispositions = vec![Disposition::New; parse.operations.len()];
    let mut by_account: BTreeMap<Uuid, Vec<usize>> = BTreeMap::new();
    for (index, line) in parse.operations.iter().enumerate() {
        if let Some(id) = (lookups.account)(&line.operation.account_ref) {
            by_account.entry(id).or_default().push(index);
        }
    }
    for (id, indices) in &by_account {
        let incoming: Vec<ImportedOperation> = indices.iter().map(|i| parse.operations[*i].operation.clone()).collect();
        let diff = statement_duplicates::diff(&incoming, &id.uuid_string(), &(lookups.existing)(*id));
        for position in diff
            .duplicate_indices
            .iter()
            .copied()
            .chain(diff.status_upgrades.iter().map(|u| u.incoming_index))
            .chain(diff.held_replacements.iter().map(|u| u.incoming_index))
        {
            dispositions[indices[position]] = Disposition::Duplicate;
        }
        let fresh: Vec<(usize, ImportedOperation)> =
            diff.new_indices.iter().map(|i| (*i, incoming[*i].clone())).collect();
        for found in statement_duplicates::match_manual(&fresh, &(lookups.manual)(*id)) {
            dispositions[indices[found.incoming_index]] = Disposition::LikelyDuplicate;
        }
    }
    for (index, line) in parse.operations.iter().enumerate() {
        if dispositions[index] != Disposition::New {
            continue;
        }
        if !(lookups.has_rate)(&line.operation) {
            dispositions[index] = Disposition::WaitingForRate;
        } else if (lookups.rate_is_provisional)(&line.operation) {
            dispositions[index] = Disposition::NearestRate;
        }
    }
    MigrationPreview { dispositions }
}

/// The lookups and choices a write needs.
pub struct WriteLookups<'a> {
    pub account: &'a dyn Fn(&str) -> Option<Uuid>,
    pub category: &'a dyn Fn(Option<&MigrationCategoryKey>, CategoryKind) -> Option<Uuid>,
    pub quality: &'a dyn Fn(Option<Uuid>) -> Option<Quality>,
    pub rubles: &'a dyn Fn(&ImportedOperation) -> Option<StatementRubles>,
    pub holds: &'a dyn Fn(Uuid, &CurrencyCode) -> bool,
    pub new_id: &'a dyn Fn() -> Uuid,
}

/// The operations of the ticked lines, and an import row per account they went to (each account's
/// lines can be undone as one import).
pub fn write(
    parse: &MigrationParse,
    ticks: &BTreeSet<usize>,
    file_name: &str,
    zone_id: &str,
    now: Instant,
    lookups: &WriteLookups<'_>,
) -> MigrationWrite {
    let mut entries = Vec::new();
    let mut import_ids: BTreeMap<Uuid, Uuid> = BTreeMap::new();
    let mut counts: BTreeMap<Uuid, i64> = BTreeMap::new();
    let mut days: BTreeMap<Uuid, (DateOnly, DateOnly)> = BTreeMap::new();
    for &index in ticks {
        let Some(line) = parse.operations.get(index) else { continue };
        let operation = &line.operation;
        let (Some(account_id), Some(money)) = ((lookups.account)(&operation.account_ref), (lookups.rubles)(operation))
        else {
            continue;
        };
        let import_id = *import_ids.entry(account_id).or_insert_with(|| (lookups.new_id)());
        let kind = statement_entry_builder::kind_of(operation);
        let category_id = (lookups.category)(
            line.category.as_ref(),
            if kind == core_kit::model::TransactionKind::Income { CategoryKind::Income } else { CategoryKind::Expense },
        );
        let mut choice = StatementEntryChoice::new(category_id);
        choice.quality = if kind.has_quality() { (lookups.quality)(category_id) } else { None };
        let account_key = account_id.uuid_string();
        let mut entry = statement_entry_builder::entry(EntryRequest {
            operation,
            account_id,
            account_key: &account_key,
            import_id: Some(import_id),
            zone_id,
            rubles: &money,
            choice: &choice,
            id: (lookups.new_id)(),
            now,
        });
        // Typed by hand in the other application: a later bank statement completes it as it
        // completes a hand-typed operation.
        entry.transaction.source = Some(MIGRATION_SOURCE.to_string());
        // A line in a currency the account does not hold says what the account moved: its rubles,
        // when the account holds rubles. One that holds neither cannot be written.
        if !(lookups.holds)(account_id, &operation.currency) && entry.transaction.account_currency.is_none() {
            if !(lookups.holds)(account_id, &CurrencyCode::new("RUB")) {
                continue;
            }
            entry.transaction.account_currency = Some(CurrencyCode::new("RUB"));
            entry.transaction.account_amount_e4 = Some(money.amount);
        }
        // The other application's own name for the line, and its comment on the part.
        entry.transaction.note =
            if operation.description.is_empty() { None } else { Some(operation.description.clone()) };
        if let Some(comment) = &operation.comment
            && !entry.parts.is_empty()
        {
            entry.parts[0].note = Some(comment.clone());
        }
        entries.push(entry);
        *counts.entry(account_id).or_insert(0) += 1;
        let day = operation.moment.day;
        let span = days.get(&account_id).copied().unwrap_or((day, day));
        days.insert(account_id, (span.0.min(day), span.1.max(day)));
    }
    let profile_id = parse
        .operations
        .first()
        .map(|o| o.operation.profile_id.clone())
        .unwrap_or_else(|| "migration.spreadsheet".to_string());
    let mut accounts: Vec<(&Uuid, &Uuid)> = import_ids.iter().collect();
    accounts.sort_by_key(|a| a.0.uuid_string());
    let imports = accounts
        .into_iter()
        .map(|(account_id, import_id)| {
            let count = counts.get(account_id).copied().unwrap_or(0);
            StatementImportRecord {
                id: import_id.uuid_string(),
                account_id: account_id.uuid_string(),
                profile_id: profile_id.clone(),
                file_name: file_name.to_string(),
                imported_at: now,
                period_from: days.get(account_id).map(|d| d.0),
                period_to: days.get(account_id).map(|d| d.1),
                row_count: count,
                new_count: count,
                duplicate_count: 0,
                declined_count: 0,
                unparsed_count: 0,
            }
        })
        .collect();
    MigrationWrite { entries, imports }
}
