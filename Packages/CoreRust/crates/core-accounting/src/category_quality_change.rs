//! Port of CoreAccounting/CategoryQualityChange.swift.

use std::collections::HashMap;

use core_kit::Uuid;
use core_kit::model::{Quality, TransactionEntry};

use crate::category_tree::CategoryTree;
use crate::quality_resolver::QualityResolver;

/// The new quality of a category, carried over to the operations already filed under it. A part
/// follows only when it took its quality from that category; my own ratings, the ratings my
/// history gave and goal contributions stay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CategoryQualityChange {
    pub category_id: Uuid,
}

impl CategoryQualityChange {
    pub fn new(category_id: Uuid) -> Self {
        CategoryQualityChange { category_id }
    }

    /// What the category rates its parts as now: its own quality, its parent's, else neutral.
    pub fn quality(&self, tree: &CategoryTree) -> Quality {
        tree.effective_quality(Some(self.category_id)).unwrap_or(Quality::Neutral)
    }

    /// The operation with every part that follows the category rated anew, or `None` when none
    /// of its parts changes.
    pub fn applied(&self, entry: &TransactionEntry, tree: &CategoryTree) -> Option<TransactionEntry> {
        if entry.transaction.is_deleted() || !entry.transaction.kind.has_quality() {
            return None;
        }
        let updates = QualityResolver::updates_for_category_quality_change(
            &entry.parts,
            self.category_id,
            self.quality(tree),
            tree,
        );
        if updates.is_empty() {
            return None;
        }
        let mut by_part = HashMap::new();
        for update in updates {
            by_part.entry(update.part_id).or_insert(update);
        }
        let mut changed = entry.clone();
        for part in changed.parts.iter_mut() {
            let Some(update) = by_part.get(&part.id) else { continue };
            part.quality = Some(update.quality);
            part.quality_source = Some(update.source);
        }
        Some(changed)
    }

    /// The operations the change would rewrite, in the order given.
    pub fn affected<'a>(
        &self,
        entries: impl IntoIterator<Item = &'a TransactionEntry>,
        tree: &CategoryTree,
    ) -> Vec<Uuid> {
        entries.into_iter().filter_map(|e| self.applied(e, tree).map(|e| e.id())).collect()
    }
}
