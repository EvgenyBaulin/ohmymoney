//! Finding a statement line again: the key that names it, what is stored of a loaded line, and the
//! comparison of a new file with what the account already has — duplicates, held lines that became
//! posted, and hand-typed operations a bank line completes.

use std::collections::{BTreeMap, BTreeSet};

use core_kit::kit::name_key::NameKey;
use core_kit::{AmountE4, CurrencyCode, DateOnly, Decimal, Instant};
use serde::{Deserialize, Serialize};

use super::statement_model::{ImportedOperation, StatementMoment, StatementStatus};
use super::statement_text::{collapse, fnv1a};

/// The key that finds the same statement line again: account, day, minute, amount, currency,
/// wording and document number, hashed so no bank text is stored in it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct StatementDedupKey {
    pub value: String,
}

impl StatementDedupKey {
    pub const CURRENT_VERSION: &'static str = "v1";

    pub fn new(value: &str) -> Self {
        StatementDedupKey { value: value.to_string() }
    }

    pub fn of(account: &str, operation: &ImportedOperation) -> Self {
        let minute = operation.moment.minute_of_day.map(|m| m.to_string()).unwrap_or_else(|| "-".to_string());
        let parts = [
            collapse(account),
            operation.moment.day.iso(),
            minute,
            operation.amount.raw.to_string(),
            operation.currency.code.clone(),
            NameKey::fold(&collapse(&operation.description)),
            NameKey::fold(operation.document_id.as_deref().unwrap_or("")),
        ];
        StatementDedupKey { value: format!("{}:{}", Self::CURRENT_VERSION, fnv1a(&parts.join("\u{1F}"))) }
    }
}

impl std::fmt::Display for StatementDedupKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.value)
    }
}

core_kit::string_enum! {
    /// Where a stored operation came from.
    pub enum StatementSource {
        Manual = "manual",
        Statement = "statement",
        Screenshot = "screenshot",
    }
}

/// What is stored of an operation that came from a statement.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementOperationRecord {
    #[serde(rename = "operationID")]
    pub operation_id: String,
    pub source: StatementSource,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "importID")]
    pub import_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posted_on: Option<DateOnly>,
    pub status: StatementStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dedup_key: Option<StatementDedupKey>,
}

/// One loaded statement, for the list of imports and for undoing one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementImportRecord {
    pub id: String,
    #[serde(rename = "accountID")]
    pub account_id: String,
    #[serde(rename = "profileID")]
    pub profile_id: String,
    pub file_name: String,
    pub imported_at: Instant,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_from: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_to: Option<DateOnly>,
    pub row_count: i64,
    pub new_count: i64,
    pub duplicate_count: i64,
    pub declined_count: i64,
    pub unparsed_count: i64,
}

/// A stored line of the account, as the comparison sees it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatementExisting {
    pub id: String,
    pub key: StatementDedupKey,
    pub status: StatementStatus,
    pub day: DateOnly,
    pub amount: AmountE4,
    pub place_key: String,
}

/// What a new file brings, by the positions of its lines.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct StatementImportDiff {
    pub new_indices: Vec<usize>,
    pub duplicate_indices: Vec<usize>,
    pub status_upgrades: Vec<StatementStatusUpgrade>,
    pub held_replacements: Vec<StatementStatusUpgrade>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatementStatusUpgrade {
    pub incoming_index: usize,
    pub existing_id: String,
}

pub const HELD_MATCH_WINDOW_DAYS: i64 = 5;
pub const STALE_HELD_DAYS: i64 = 14;

fn pending_rank(status: StatementStatus) -> u8 {
    if status == StatementStatus::Pending { 0 } else { 1 }
}

/// Compares the lines of a new file with what the account already has.
pub fn diff(incoming: &[ImportedOperation], account: &str, existing: &[StatementExisting]) -> StatementImportDiff {
    let mut result = StatementImportDiff::default();
    let mut existing_by_key: BTreeMap<StatementDedupKey, Vec<&StatementExisting>> = BTreeMap::new();
    for item in existing {
        existing_by_key.entry(item.key.clone()).or_default().push(item);
    }
    // Held stored lines first, so they pair with posted incoming lines.
    for stored in existing_by_key.values_mut() {
        stored.sort_by_key(|e| pending_rank(e.status));
    }
    let mut used_existing: BTreeSet<String> = BTreeSet::new();
    let mut pending_new: Vec<usize> = Vec::new();

    let mut incoming_by_key: BTreeMap<StatementDedupKey, Vec<usize>> = BTreeMap::new();
    let mut key_order: Vec<StatementDedupKey> = Vec::new();
    for (index, operation) in incoming.iter().enumerate() {
        let key = StatementDedupKey::of(account, operation);
        if !incoming_by_key.contains_key(&key) {
            key_order.push(key.clone());
        }
        incoming_by_key.entry(key).or_default().push(index);
    }
    for key in &key_order {
        let mut ordered = incoming_by_key.get(key).cloned().unwrap_or_default();
        // Posted incoming lines pair with held stored lines first.
        ordered.sort_by_key(|i| (if incoming[*i].status == StatementStatus::Posted { 0 } else { 1 }, *i));
        let stored = existing_by_key.get(key).cloned().unwrap_or_default();
        for (position, index) in ordered.into_iter().enumerate() {
            if let Some(found) = stored.get(position) {
                used_existing.insert(found.id.clone());
                if found.status == StatementStatus::Pending && incoming[index].status == StatementStatus::Posted {
                    result
                        .status_upgrades
                        .push(StatementStatusUpgrade { incoming_index: index, existing_id: found.id.clone() });
                } else {
                    result.duplicate_indices.push(index);
                }
            } else {
                pending_new.push(index);
            }
        }
    }

    // Held stored lines no line paired with may be the earlier self of a posted line under another
    // day or wording: same amount and place, a few days apart.
    let mut open_held: Vec<&StatementExisting> =
        existing.iter().filter(|e| e.status == StatementStatus::Pending && !used_existing.contains(&e.id)).collect();
    pending_new.sort();
    for index in pending_new {
        let operation = &incoming[index];
        if operation.status != StatementStatus::Posted {
            result.new_indices.push(index);
            continue;
        }
        let place = operation.place_key();
        let distance = |held: &StatementExisting| StatementMoment::days(held.day, operation.moment.day).abs();
        let best = open_held
            .iter()
            .enumerate()
            .filter(|(_, held)| {
                held.amount == operation.amount && held.place_key == place && distance(held) <= HELD_MATCH_WINDOW_DAYS
            })
            .min_by_key(|(_, held)| distance(held))
            .map(|(offset, held)| (offset, held.id.clone()));
        match best {
            Some((offset, id)) => {
                result.held_replacements.push(StatementStatusUpgrade { incoming_index: index, existing_id: id });
                open_held.remove(offset);
            }
            None => result.new_indices.push(index),
        }
    }
    result.new_indices.sort();
    result.duplicate_indices.sort();
    result
}

/// Held stored lines the bank never posted: two weeks after their day, with no line of the new
/// file settling them.
pub fn stale_held(
    existing: &[StatementExisting],
    today: DateOnly,
    after_diff: &StatementImportDiff,
) -> Vec<StatementExisting> {
    let settled: BTreeSet<&str> = after_diff
        .status_upgrades
        .iter()
        .chain(after_diff.held_replacements.iter())
        .map(|u| u.existing_id.as_str())
        .collect();
    existing
        .iter()
        .filter(|e| {
            e.status == StatementStatus::Pending
                && !settled.contains(e.id.as_str())
                && StatementMoment::days(e.day, today) >= STALE_HELD_DAYS
        })
        .cloned()
        .collect()
}

/// An operation the owner typed by hand, as a bank line may complete it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatementManualEntry {
    pub id: String,
    pub day: DateOnly,
    pub amount: AmountE4,
    pub currency: CurrencyCode,
}

impl StatementManualEntry {
    pub fn new(id: &str, day: DateOnly, amount: AmountE4) -> Self {
        StatementManualEntry { id: id.to_string(), day, amount, currency: CurrencyCode::new("RUB") }
    }
}

/// The sum a merge changes, so the preview can say so: before (typed) and after (the bank's).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StatementAmountChange {
    pub before: AmountE4,
    pub after: AmountE4,
}

impl StatementAmountChange {
    pub fn new(manual: &StatementManualEntry, bank: &ImportedOperation) -> Option<Self> {
        if manual.currency != bank.currency || manual.amount.magnitude() == bank.amount.magnitude() {
            return None;
        }
        Some(StatementAmountChange { before: manual.amount.magnitude(), after: bank.amount.magnitude() })
    }
}

core_kit::string_enum! {
    pub enum Certainty {
        Merge = "merge",
        Ask = "ask",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatementManualMatch {
    pub incoming_index: usize,
    pub candidate_ids: Vec<String>,
    pub certainty: Certainty,
}

pub const DAY_WINDOW: i64 = 2;

/// 1 %: a merge without a question.
pub fn merge_tolerance() -> Decimal {
    Decimal::new(1, 2)
}

/// 50 roubles: a merge without a question never moves more.
pub const MERGE_LIMIT: AmountE4 = AmountE4::whole(50);

/// 20 %: beyond it no question is asked at all.
pub fn ask_tolerance() -> Decimal {
    Decimal::new(20, 2)
}

/// Pairs new bank lines with hand-typed operations of the same sign, currency and nearly the same
/// sum a day or two apart: the closest pair merges without a question when it is within 1 % and
/// 50 roubles; otherwise, or when two typed operations fit as well, the owner is asked.
pub fn match_manual(
    new_operations: &[(usize, ImportedOperation)],
    manual: &[StatementManualEntry],
) -> Vec<StatementManualMatch> {
    struct Pair<'a> {
        index: usize,
        entry: &'a StatementManualEntry,
        relative: Decimal,
        delta: i64,
        days: i64,
    }
    let mut pairs: Vec<Pair<'_>> = Vec::new();
    for (index, operation) in new_operations {
        if operation.status == StatementStatus::Declined {
            continue;
        }
        let bank = operation.amount;
        for entry in manual {
            let days = StatementMoment::days(entry.day, operation.moment.day).abs();
            if entry.currency != operation.currency
                || entry.amount.is_negative() != bank.is_negative()
                || days > DAY_WINDOW
            {
                continue;
            }
            let base = bank.magnitude().raw.max(entry.amount.magnitude().raw);
            if base <= 0 {
                continue;
            }
            let delta = bank.raw.saturating_sub(entry.amount.raw).saturating_abs();
            let relative = Decimal::from(delta) / Decimal::from(base);
            if relative > ask_tolerance() {
                continue;
            }
            pairs.push(Pair { index: *index, entry, relative, delta, days });
        }
    }
    let mut by_index: BTreeMap<usize, Vec<Pair<'_>>> = BTreeMap::new();
    for pair in pairs {
        by_index.entry(pair.index).or_default().push(pair);
    }
    let mut claimed: BTreeSet<String> = BTreeSet::new();
    let mut matches = Vec::new();
    for (index, mut ranked) in by_index {
        ranked.sort_by(|a, b| (a.relative, a.days, &a.entry.id).cmp(&(b.relative, b.days, &b.entry.id)));
        let free: Vec<&Pair<'_>> = ranked.iter().filter(|p| !claimed.contains(&p.entry.id)).collect();
        let Some(best) = free.first() else { continue };
        let nearest: Vec<&&Pair<'_>> =
            free.iter().filter(|p| p.relative == best.relative && p.days == best.days).collect();
        let certainty = if best.relative <= merge_tolerance() && best.delta <= MERGE_LIMIT.raw {
            Certainty::Merge
        } else {
            Certainty::Ask
        };
        if nearest.len() == 1 {
            claimed.insert(best.entry.id.clone());
            matches.push(StatementManualMatch {
                incoming_index: index,
                candidate_ids: vec![best.entry.id.clone()],
                certainty,
            });
        } else {
            matches.push(StatementManualMatch {
                incoming_index: index,
                candidate_ids: nearest.iter().map(|p| p.entry.id.clone()).collect(),
                certainty: Certainty::Ask,
            });
        }
    }
    matches
}
