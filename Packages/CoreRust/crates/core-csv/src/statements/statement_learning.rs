//! The statement learns from the owner's own word: when a bank line completes an operation he typed,
//! the bank's text remembers what he filled in (category, place, note, for whom), and the next line
//! with that text arrives filled the same way.

use std::collections::{BTreeMap, BTreeSet};

use core_kit::Uuid;
use core_kit::learning::bank_text_memory::{BankTextFill, BankTextMemory, BankTextScope};
use core_kit::model::{Category, CategorySource, TransactionEntry, TransactionKind};

use super::statement_entry_builder::{StatementEntryChoice, kind_of};
use super::statement_import_preview::{StatementPreview, StatementRowDisposition};
use super::statement_model::ImportedOperation;

/// The setting of the category unsorted statement lines go to.
pub const UNSORTED_CATEGORY_KEY: &str = "import.unsortedCategory";

/// The text a line is remembered by: the merchant, else the person, else the phone, else the
/// description.
pub fn text_of(operation: &ImportedOperation) -> String {
    operation
        .merchant
        .clone()
        .or_else(|| operation.counterparty.name.clone())
        .or_else(|| operation.counterparty.phone.clone())
        .unwrap_or_else(|| operation.description.clone())
}

/// Remembers what the owner filled in the operation a line completed.
pub fn learn(
    memory: &mut BankTextMemory,
    line: &ImportedOperation,
    matched: &TransactionEntry,
    scope: &BankTextScope,
) -> bool {
    memory.learn(scope, kind_of(line), &text_of(line), &BankTextFill::from_entry(matched), Some(matched.id()))
}

/// Learns from every ticked line that merged into a typed operation (picked by the owner when the
/// app asked).
pub fn teach(
    memory: &mut BankTextMemory,
    preview: &StatementPreview,
    ticks: &BTreeSet<usize>,
    picks: &BTreeMap<usize, String>,
    scope: &BankTextScope,
    entry: &dyn Fn(&str) -> Option<TransactionEntry>,
) -> bool {
    let mut changed = false;
    for row in &preview.rows {
        if !ticks.contains(&row.index) {
            continue;
        }
        let matched = match &row.disposition {
            StatementRowDisposition::ManualMerge { entry_id } => Some(entry_id.clone()),
            StatementRowDisposition::ManualAsk { .. } => picks.get(&row.index).cloned(),
            _ => None,
        };
        let Some(owner) = matched.and_then(|id| entry(&id)) else { continue };
        changed = learn(memory, &row.operation, &owner, scope) || changed;
    }
    changed
}

/// What the memory fills a line with.
pub fn fill(memory: &BankTextMemory, line: &ImportedOperation, scope: &BankTextScope) -> Option<BankTextFill> {
    memory.fill(scope, kind_of(line), &text_of(line))
}

/// A remembered fill with what no longer fits taken out: a category that is gone, archived, of the
/// other kind or under a system category; a place or a person that is gone; «for whom» on anything
/// but spending.
pub fn checked(
    fill: &BankTextFill,
    kind: TransactionKind,
    categories: &[Category],
    places: &BTreeSet<Uuid>,
    people: &BTreeSet<Uuid>,
) -> BankTextFill {
    let mut result = fill.clone();
    if let Some(id) = fill.category_id {
        let mut by_id: BTreeMap<Uuid, &Category> = BTreeMap::new();
        for category in categories {
            by_id.entry(category.id).or_insert(category);
        }
        let category = by_id.get(&id).copied();
        // The system role of the category or of any category it hangs on.
        let mut is_system = false;
        let mut walk = category;
        let mut steps = 0;
        while let Some(current) = walk {
            if steps >= 16 {
                break;
            }
            if current.system_role.is_some() {
                is_system = true;
            }
            walk = current.parent_id.and_then(|p| by_id.get(&p).copied());
            steps += 1;
        }
        let wrong = match category {
            None => true,
            Some(c) => c.archived || c.kind != kind.category_kind() || is_system,
        };
        if wrong {
            result.category_id = None;
        }
    }
    if let Some(id) = fill.place_id
        && !places.contains(&id)
    {
        result.place_id = None;
    }
    if let Some(id) = fill.for_person_id
        && !people.contains(&id)
    {
        result.for_person_id = None;
        result.for_whom = None;
    }
    // «For whom» belongs to spending; an income or a refund keeps the bank's.
    if kind != TransactionKind::Expense {
        result.for_whom = None;
        result.for_person_id = None;
    }
    result
}

/// The choice of a line with the memory's fill over it, where a rule of the owner did not set the
/// category or the place.
pub fn choice(
    base: &StatementEntryChoice,
    rule_set_category: bool,
    rule_set_place: bool,
    fill: &BankTextFill,
) -> StatementEntryChoice {
    let mut choice = base.clone();
    if !rule_set_category && let Some(category) = fill.category_id {
        choice.category_id = Some(category);
        choice.category_source = CategorySource::Imported;
    }
    if !rule_set_place && let Some(place) = fill.place_id {
        choice.place_id = Some(place);
    }
    if let Some(note) = &fill.note {
        choice.note = Some(note.clone());
    }
    if let Some(for_whom) = fill.for_whom {
        choice.for_whom = Some(for_whom);
        choice.for_person_id = fill.for_person_id;
    }
    choice
}
