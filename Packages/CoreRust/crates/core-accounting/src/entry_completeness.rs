//! Port of CoreAccounting/EntryCompleteness.swift.

use std::collections::HashSet;

use core_kit::model::{Category, CategorySource, SystemRole, TransactionDraft};
use core_kit::{Uuid, string_enum};

use crate::category_tree::CategoryTree;
use crate::kind_fields::{KindFields, OperationField};
use crate::quality_resolver::QualityResolver;

string_enum! {
    /// A field the entry line could not fill, which the ↓ panel asks for before a new operation
    /// is saved.
    pub enum EntryGap {
        /// No category, or one of the other kind.
        Category = "category",
        /// A category with subcategories that the model filled in, without saying which of them.
        Subcategory = "subcategory",
    }
}

/// Whether a new operation lacks a field the entry line should have told.
pub struct EntryCompleteness;

impl EntryCompleteness {
    /// The field a new operation still lacks, or `None`; the first rule that applies wins (money
    /// back, a split, a payment on a debt, a goal, a refund taken back — none; no category or one
    /// of the other kind — `Category`; a top-level category with live children filled by the
    /// model — `Subcategory`).
    pub fn gap(draft: &TransactionDraft, tree: &CategoryTree) -> Option<EntryGap> {
        if !KindFields::fields(draft.kind).contains(&OperationField::Category) {
            return None;
        }
        if draft.parts.len() != 1 {
            return None;
        }
        let part = &draft.parts[0];
        if draft.debt_id.is_some() {
            return None;
        }
        if QualityResolver::is_goal_contribution(part.goal_id, part.category_id, tree) {
            return None;
        }
        if part.refund_of_part_id.is_some() {
            return None;
        }
        let Some(category_id) = part.category_id else { return Some(EntryGap::Category) };
        let category = tree.get(category_id)?;
        if category.kind != draft.kind.category_kind() {
            return Some(EntryGap::Category);
        }
        if category.parent_id.is_some() || tree.system_role(Some(category.id)).is_some() {
            return None;
        }
        let live_children =
            tree.children(category.id).into_iter().filter(|c| !c.archived && c.kind == category.kind).count();
        if live_children == 0 {
            return None;
        }
        if part.category_source == CategorySource::Model { Some(EntryGap::Subcategory) } else { None }
    }

    /// What ↓ and ↑ walk while the stop for a category stands: nothing chosen first, then what the
    /// chips suggested, then the other categories of the menu, and last the categories of the app
    /// in the order of `SystemRole`. A category is walked once.
    pub fn stop_choices(suggested: &[Uuid], menu: &[Category], tree: &CategoryTree) -> Vec<Option<Uuid>> {
        let mut seen = HashSet::new();
        let mut choices: Vec<Option<Uuid>> = vec![None];
        let mut walk = |id: Uuid| {
            if seen.insert(id) {
                choices.push(Some(id));
            }
        };
        suggested.iter().copied().for_each(&mut walk);
        menu.iter().filter(|c| tree.system_role(Some(c.id)).is_none()).for_each(|c| walk(c.id));
        for role in SystemRole::ALL {
            menu.iter().filter(|c| tree.system_role(Some(c.id)) == Some(*role)).for_each(|c| walk(c.id));
        }
        choices
    }
}
