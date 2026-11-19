//! Port of CoreAccounting/QualityResolver.swift.

use std::collections::HashMap;
use std::fmt;

use core_kit::Uuid;
use core_kit::kit::text;
use core_kit::model::{PartDraft, Quality, QualitySource, Transaction, TransactionEntry, TransactionPart};

use crate::category_tree::CategoryTree;

/// The quality of a part together with the rule that produced it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QualityDecision {
    pub quality: Quality,
    pub source: QualitySource,
    /// Goal contributions are fixed at `good`: the UI must not offer another value.
    pub is_locked: bool,
}

impl QualityDecision {
    pub fn new(quality: Quality, source: QualitySource) -> Self {
        QualityDecision { quality, source, is_locked: false }
    }
}

/// One part that a category quality change would rewrite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QualityUpdate {
    pub part_id: Uuid,
    pub previous: Option<Quality>,
    pub quality: Quality,
    pub source: QualitySource,
}

/// The qualities I set by hand, keyed by the description of the operation. Descriptions are
/// compared after trimming, folding inner runs of whitespace and lowercasing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ManualQualityHistory {
    latest: HashMap<String, Quality>,
}

impl ManualQualityHistory {
    pub fn new(latest: &[(String, Quality)]) -> Self {
        let mut normalized = HashMap::new();
        for (description, quality) in latest {
            if let Some(key) = Self::normalized(Some(description)) {
                normalized.insert(key, *quality);
            }
        }
        ManualQualityHistory { latest: normalized }
    }

    /// Rebuilds the history from stored operations: the rating made last wins. The operation's
    /// last write stands for the moment of the rating; its date, its creation and its id decide
    /// between operations written at the same moment.
    pub fn from_entries(entries: &[TransactionEntry]) -> Self {
        let mut ordered: Vec<&TransactionEntry> = entries.iter().collect();
        ordered.sort_by(|l, r| {
            let (l, r) = (&l.transaction, &r.transaction);
            (l.updated_at, l.occurred_at, l.created_at, l.id).cmp(&(r.updated_at, r.occurred_at, r.created_at, r.id))
        });
        let mut latest = HashMap::new();
        for entry in ordered.into_iter().filter(|e| !e.transaction.is_deleted()) {
            for part in &entry.parts {
                let (Some(QualitySource::Manual), Some(quality)) = (part.quality_source, part.quality) else {
                    continue;
                };
                let Some(key) = Self::normalized(Self::description(part, &entry.transaction)) else { continue };
                latest.insert(key, quality);
            }
        }
        ManualQualityHistory { latest }
    }

    pub fn is_empty(&self) -> bool {
        self.latest.is_empty()
    }

    pub fn quality(&self, description: Option<&str>) -> Option<Quality> {
        self.latest.get(&Self::normalized(description)?).copied()
    }

    pub fn record(&mut self, quality: Quality, description: Option<&str>) {
        if let Some(key) = Self::normalized(description) {
            self.latest.insert(key, quality);
        }
    }

    /// The note of the part when it has one, otherwise the note of the operation.
    pub fn description<'a>(part: &'a TransactionPart, transaction: &'a Transaction) -> Option<&'a str> {
        part.note.as_deref().or(transaction.note.as_deref())
    }

    pub fn normalized(description: Option<&str>) -> Option<String> {
        let description = description?;
        let mut result = String::new();
        let mut pending_space = false;
        for character in text::characters(description) {
            if text::is_whitespace_character(character) {
                pending_space = !result.is_empty();
                continue;
            }
            if pending_space {
                result.push(' ');
                pending_space = false;
            }
            result.push_str(&character.to_lowercase());
        }
        if result.is_empty() { None } else { Some(result) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityError {
    /// A contribution to a goal is always good and cannot be marked otherwise.
    GoalContributionIsAlwaysGood,
}

impl fmt::Display for QualityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("A goal contribution is always good and cannot be rated by hand.")
    }
}

impl std::error::Error for QualityError {}

/// How a part gets its quality: a contribution to a goal is always `good` (locked); a
/// description I already rated by hand keeps my last rating; otherwise the quality of the
/// subcategory, or of its parent. A rating set by hand is never overwritten.
pub struct QualityResolver;

impl QualityResolver {
    pub fn resolve(
        goal_id: Option<Uuid>,
        category_id: Option<Uuid>,
        description: Option<&str>,
        categories: &CategoryTree,
        history: &ManualQualityHistory,
    ) -> QualityDecision {
        if Self::is_goal_contribution(goal_id, category_id, categories) {
            return QualityDecision { quality: Quality::Good, source: QualitySource::System, is_locked: true };
        }
        if let Some(remembered) = history.quality(description) {
            return QualityDecision::new(remembered, QualitySource::History);
        }
        let inherited = categories.effective_quality(category_id).unwrap_or(Quality::Neutral);
        QualityDecision::new(inherited, QualitySource::Category)
    }

    /// The same rules for a stored part. A part I already rated by hand keeps its rating.
    pub fn resolve_part(
        part: &TransactionPart,
        transaction: &Transaction,
        categories: &CategoryTree,
        history: &ManualQualityHistory,
    ) -> QualityDecision {
        if let (Some(QualitySource::Manual), Some(quality)) = (part.quality_source, part.quality)
            && !Self::is_goal_contribution(part.goal_id, part.category_id, categories)
        {
            return QualityDecision::new(quality, QualitySource::Manual);
        }
        Self::resolve(
            part.goal_id,
            part.category_id,
            ManualQualityHistory::description(part, transaction),
            categories,
            history,
        )
    }

    /// The same rules for a draft, used while the ↓ panel is still open.
    pub fn resolve_draft(
        draft: &PartDraft,
        description: Option<&str>,
        categories: &CategoryTree,
        history: &ManualQualityHistory,
    ) -> QualityDecision {
        if let (Some(QualitySource::Manual), Some(quality)) = (draft.quality_source, draft.quality)
            && !Self::is_goal_contribution(draft.goal_id, draft.category_id, categories)
        {
            return QualityDecision::new(quality, QualitySource::Manual);
        }
        Self::resolve(draft.goal_id, draft.category_id, draft.note.as_deref().or(description), categories, history)
    }

    pub fn is_goal_contribution(goal_id: Option<Uuid>, category_id: Option<Uuid>, categories: &CategoryTree) -> bool {
        goal_id.is_some() || categories.is_goal_category(category_id)
    }

    /// Can I choose the quality of this part myself?
    pub fn can_rate_by_hand(goal_id: Option<Uuid>, category_id: Option<Uuid>, categories: &CategoryTree) -> bool {
        !Self::is_goal_contribution(goal_id, category_id, categories)
    }

    /// The decision my own rating produces, or an error for a goal contribution.
    pub fn rate_by_hand(
        quality: Quality,
        goal_id: Option<Uuid>,
        category_id: Option<Uuid>,
        categories: &CategoryTree,
    ) -> Result<QualityDecision, QualityError> {
        if !Self::can_rate_by_hand(goal_id, category_id, categories) {
            return Err(QualityError::GoalContributionIsAlwaysGood);
        }
        Ok(QualityDecision::new(quality, QualitySource::Manual))
    }

    /// Which parts change when the quality of a category changes: only those that took their
    /// quality from that category, not rated by hand, not from history, not goals, and not
    /// already carrying the new quality. Subcategories follow their parent only while they
    /// have no quality of their own.
    pub fn updates_for_category_quality_change(
        parts: &[TransactionPart],
        category_id: Uuid,
        new_quality: Quality,
        categories: &CategoryTree,
    ) -> Vec<QualityUpdate> {
        parts
            .iter()
            .filter_map(|part| {
                let part_category_id = part.category_id?;
                if !matches!(part.quality_source, Some(QualitySource::Category) | None) {
                    return None;
                }
                if Self::is_goal_contribution(part.goal_id, Some(part_category_id), categories) {
                    return None;
                }
                if !Self::follows(part_category_id, category_id, categories) {
                    return None;
                }
                if part.quality == Some(new_quality) {
                    return None;
                }
                Some(QualityUpdate {
                    part_id: part.id,
                    previous: part.quality,
                    quality: new_quality,
                    source: QualitySource::Category,
                })
            })
            .collect()
    }

    fn follows(category_id: Uuid, changed: Uuid, categories: &CategoryTree) -> bool {
        if category_id == changed {
            return true;
        }
        match categories.get(category_id) {
            Some(category) if category.parent_id == Some(changed) => category.quality.is_none(),
            _ => false,
        }
    }
}

/// The qualities the starting categories are created with. The names are the canonical English
/// ones.
pub struct QualityDefaults;

impl QualityDefaults {
    /// Goals is fixed at `good` and cannot be changed at all.
    pub const GOOD: &'static [&'static str] = &["goals", "education", "health"];
    /// Subcategories that start as `bad`, keyed by the name of their parent.
    pub const BAD: &'static [(&'static str, &'static [&'static str])] = &[("car", &["fines"]), ("other", &["fees"])];

    /// A top-level category always has a quality — `neutral` unless listed; a subcategory has
    /// one only when it is listed as bad.
    pub fn quality(name: &str, parent: Option<&str>) -> Option<Quality> {
        let key = name.to_lowercase();
        let Some(parent) = parent else {
            return Some(if Self::GOOD.contains(&key.as_str()) { Quality::Good } else { Quality::Neutral });
        };
        let parent = parent.to_lowercase();
        let bad = Self::BAD.iter().find(|(p, _)| *p == parent).is_some_and(|(_, names)| names.contains(&key.as_str()));
        if bad { Some(Quality::Bad) } else { None }
    }
}
