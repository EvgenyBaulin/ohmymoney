//! What the preview of a statement shows before anything is written: each line with what it will
//! do to the books, and — for several statements at once — the transfers between own accounts.

use std::collections::{BTreeMap, BTreeSet};

use core_kit::{AmountE4, DateOnly};

use super::statement_duplicates::{self, Certainty, StatementExisting, StatementManualEntry};
use super::statement_model::*;
use super::statement_transfers::{self, StatementIdentity, StatementLeg, StatementTransferPair, Strength};

/// What a line of a new statement does to the books.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum StatementRowDisposition {
    New,
    Duplicate,
    StatusUpgrade { existing_id: String },
    HeldReplacement { existing_id: String },
    ManualMerge { entry_id: String },
    ManualAsk { candidate_ids: Vec<String> },
}

impl StatementRowDisposition {
    pub fn changes_books(&self) -> bool {
        !matches!(self, StatementRowDisposition::Duplicate)
    }

    pub fn is_change(&self) -> bool {
        matches!(
            self,
            StatementRowDisposition::StatusUpgrade { .. }
                | StatementRowDisposition::HeldReplacement { .. }
                | StatementRowDisposition::ManualMerge { .. }
                | StatementRowDisposition::ManualAsk { .. }
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatementPreviewRow {
    pub index: usize,
    pub operation: ImportedOperation,
    pub disposition: StatementRowDisposition,
    pub is_own_transfer: bool,
}

impl StatementPreviewRow {
    pub fn id(&self) -> usize {
        self.index
    }

    /// New lines and changes the app is sure of start ticked; duplicates and questions do not.
    pub fn starts_ticked(&self) -> bool {
        matches!(
            self.disposition,
            StatementRowDisposition::New
                | StatementRowDisposition::StatusUpgrade { .. }
                | StatementRowDisposition::HeldReplacement { .. }
                | StatementRowDisposition::ManualMerge { .. }
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatementPreview {
    pub profile_id: String,
    pub header: StatementHeader,
    pub rows: Vec<StatementPreviewRow>,
    pub declined: Vec<ImportedOperation>,
    pub unparsed: Vec<StatementUnparsedLine>,
    pub checks: Vec<StatementCheck>,
    pub used_legacy_encoding: bool,
    pub stale_held: Vec<StatementExisting>,
}

impl StatementPreview {
    pub fn blocking_failures(&self) -> Vec<StatementCheck> {
        self.checks.iter().filter(|c| c.blocking && !c.passed).cloned().collect()
    }

    pub fn is_importable(&self) -> bool {
        !self
            .blocking_failures()
            .iter()
            .any(|c| c.kind != StatementCheckKind::FooterTotals || self.profile_id == "raiffeisen-pdf-v1")
    }

    pub fn new_count(&self) -> usize {
        self.rows.iter().filter(|r| r.disposition == StatementRowDisposition::New).count()
    }

    pub fn duplicate_count(&self) -> usize {
        self.rows.iter().filter(|r| r.disposition == StatementRowDisposition::Duplicate).count()
    }

    pub fn changed_count(&self) -> usize {
        self.rows.iter().filter(|r| r.disposition.is_change()).count()
    }

    pub fn unparsed_count(&self) -> usize {
        self.unparsed.len()
    }

    pub fn declined_count(&self) -> usize {
        self.declined.len()
    }

    pub fn unparsed_sum(&self) -> AmountE4 {
        AmountE4::sum(self.unparsed.iter().filter_map(|l| l.amount))
    }

    /// The period the statement names, else the days of its lines.
    pub fn period(&self) -> Option<(DateOnly, DateOnly)> {
        if let (Some(from), Some(to)) = (self.header.period_from, self.header.period_to) {
            return Some((from, to));
        }
        let first = self.rows.iter().map(|r| r.operation.moment.day).min()?;
        let last = self.rows.iter().map(|r| r.operation.moment.day).max()?;
        Some((first, last))
    }
}

/// The preview of one statement against what its account already has.
pub fn build_preview(
    parse: &StatementParseResult,
    account_key: &str,
    existing: &[StatementExisting],
    manual: &[StatementManualEntry],
    identity: &StatementIdentity,
    today: DateOnly,
) -> StatementPreview {
    let operations = &parse.operations;
    let diff = statement_duplicates::diff(operations, account_key, existing);
    let mut dispositions: BTreeMap<usize, StatementRowDisposition> = BTreeMap::new();
    for index in &diff.duplicate_indices {
        dispositions.insert(*index, StatementRowDisposition::Duplicate);
    }
    for upgrade in &diff.status_upgrades {
        dispositions.insert(
            upgrade.incoming_index,
            StatementRowDisposition::StatusUpgrade { existing_id: upgrade.existing_id.clone() },
        );
    }
    for replacement in &diff.held_replacements {
        dispositions.insert(
            replacement.incoming_index,
            StatementRowDisposition::HeldReplacement { existing_id: replacement.existing_id.clone() },
        );
    }
    let fresh: Vec<(usize, ImportedOperation)> =
        diff.new_indices.iter().map(|i| (*i, operations[*i].clone())).collect();
    for found in statement_duplicates::match_manual(&fresh, manual) {
        let disposition = if found.certainty == Certainty::Merge && found.candidate_ids.len() == 1 {
            StatementRowDisposition::ManualMerge { entry_id: found.candidate_ids[0].clone() }
        } else {
            StatementRowDisposition::ManualAsk { candidate_ids: found.candidate_ids.clone() }
        };
        dispositions.insert(found.incoming_index, disposition);
    }
    for index in &diff.new_indices {
        dispositions.entry(*index).or_insert(StatementRowDisposition::New);
    }
    let rows = operations
        .iter()
        .enumerate()
        .map(|(index, operation)| StatementPreviewRow {
            index,
            operation: operation.clone(),
            disposition: dispositions.get(&index).cloned().unwrap_or(StatementRowDisposition::New),
            is_own_transfer: is_own_transfer(operation, identity),
        })
        .collect();
    StatementPreview {
        profile_id: parse.profile_id.clone(),
        header: parse.header.clone(),
        rows,
        declined: parse.declined.clone(),
        unparsed: parse.unparsed.clone(),
        checks: parse.checks.clone(),
        used_legacy_encoding: parse.used_legacy_encoding,
        stale_held: statement_duplicates::stale_held(existing, today, &diff),
    }
}

/// A transfer between own contracts always is one; a transfer to or from a person is one when the
/// person is the owner.
pub fn is_own_transfer(operation: &ImportedOperation, identity: &StatementIdentity) -> bool {
    use StatementOperationKind::*;
    match operation.kind {
        OwnContractTransferOut | OwnContractTransferIn => true,
        SbpTransferOut | SbpTransferIn | PersonTransferOut | PersonTransferIn | CardTransferOut | UnnamedTransferIn => {
            identity.owns(&operation.counterparty)
        }
        _ => false,
    }
}

/// A line of one file of a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StatementRowRef {
    pub file: usize,
    pub row: usize,
}

#[derive(Debug, Clone)]
pub struct StatementSessionFile {
    pub key: usize,
    pub account_key: String,
    pub bank_name: Option<String>,
    pub own_references: BTreeSet<String>,
    pub preview: StatementPreview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StatementPairedLines {
    pub outgoing: StatementRowRef,
    pub incoming: StatementRowRef,
    pub strength: Strength,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatementOwnAccountAsk {
    pub bank_name: Option<String>,
    pub lines: Vec<StatementRowRef>,
    pub total: AmountE4,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct StatementSessionTransfers {
    pub pairs: Vec<StatementPairedLines>,
    pub soft_pairs: Vec<StatementPairedLines>,
    pub ambiguous: Vec<Vec<StatementRowRef>>,
    pub without_statement: Vec<StatementOwnAccountAsk>,
    pub on_the_way: Vec<StatementRowRef>,
    pub overdue: Vec<StatementRowRef>,
}

impl StatementSessionTransfers {
    pub fn paired_lines(&self) -> BTreeSet<StatementRowRef> {
        self.pairs.iter().chain(self.soft_pairs.iter()).flat_map(|p| [p.outgoing, p.incoming]).collect()
    }
}

/// The transfers between own accounts among the new lines of several statements.
pub fn pair_transfers(
    files: &[StatementSessionFile],
    identity: &StatementIdentity,
    today: DateOnly,
) -> StatementSessionTransfers {
    let mut legs: Vec<StatementLeg> = Vec::new();
    let mut refs: BTreeMap<usize, StatementRowRef> = BTreeMap::new();
    for file in files {
        for row in &file.preview.rows {
            if row.disposition != StatementRowDisposition::New || !row.is_own_transfer {
                continue;
            }
            let id = legs.len();
            legs.push(StatementLeg {
                id,
                account_key: file.account_key.clone(),
                bank_name: file.bank_name.clone(),
                own_references: file.own_references.clone(),
                operation: row.operation.clone(),
            });
            refs.insert(id, StatementRowRef { file: file.key, row: row.index });
        }
    }
    let result = statement_transfers::pair(&legs);
    let lines = |pair: &StatementTransferPair| -> Option<StatementPairedLines> {
        Some(StatementPairedLines {
            outgoing: *refs.get(&pair.outgoing)?,
            incoming: *refs.get(&pair.incoming)?,
            strength: pair.strength,
        })
    };
    let mut transfers = StatementSessionTransfers {
        pairs: result.pairs.iter().filter_map(lines).collect(),
        soft_pairs: result.soft_pairs.iter().filter_map(lines).collect(),
        ambiguous: result
            .ambiguous
            .iter()
            .map(|group| group.iter().filter_map(|id| refs.get(id).copied()).collect())
            .collect(),
        ..StatementSessionTransfers::default()
    };
    let paired: BTreeSet<usize> =
        result.pairs.iter().chain(result.soft_pairs.iter()).flat_map(|p| [p.outgoing, p.incoming]).collect();
    transfers.without_statement = statement_transfers::to_accounts_without_statement(&legs, &paired, identity)
        .into_iter()
        .map(|question| StatementOwnAccountAsk {
            bank_name: question.bank_name,
            lines: question.leg_ids.iter().filter_map(|id| refs.get(id).copied()).collect(),
            total: question.total,
        })
        .collect();
    let unpaired_out: Vec<StatementLeg> = legs
        .iter()
        .filter(|l| {
            !paired.contains(&l.id)
                && l.operation.amount.is_negative()
                && l.operation.status != StatementStatus::Declined
        })
        .cloned()
        .collect();
    let transit = statement_transfers::in_transit(&unpaired_out, today);
    transfers.on_the_way = transit.on_the_way.iter().filter_map(|id| refs.get(id).copied()).collect();
    transfers.overdue = transit.overdue.iter().filter_map(|id| refs.get(id).copied()).collect();
    transfers
}
