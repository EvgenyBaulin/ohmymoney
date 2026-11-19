//! Port of CoreAccounting/CategoryTree.swift.

use std::collections::HashMap;

use core_kit::Uuid;
use core_kit::model::{Category, CategoryIcon, CategoryKind, CategoryTone, IncomeTax, Quality, SystemRole};

/// A read-only index over the two-level category list.
///
/// Every rule that has to know what a category *means* — its quality, whether it belongs to the
/// app (a system role), which parent it hangs on — asks this type instead of walking the array
/// itself, so the answers stay identical in the app, in the reports and on every platform.
///
/// The model is two levels deep (category → subcategory), but the walks below are written as
/// bounded loops so a broken parent chain can never hang the caller.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CategoryTree {
    by_id: HashMap<Uuid, Category>,
    child_ids: HashMap<Uuid, Vec<Uuid>>,
}

impl CategoryTree {
    /// Depth guard: the model allows two levels, a little slack costs nothing.
    const MAX_DEPTH: usize = 8;

    pub fn new(categories: &[Category]) -> Self {
        let mut by_id: HashMap<Uuid, Category> = HashMap::new();
        let mut child_ids: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
        for category in categories {
            by_id.insert(category.id, category.clone());
            if let Some(parent_id) = category.parent_id {
                child_ids.entry(parent_id).or_default().push(category.id);
            }
        }
        for ids in child_ids.values_mut() {
            ids.sort_by(|left, right| match (by_id.get(left), by_id.get(right)) {
                (Some(first), Some(second)) => (first.sort, &first.name).cmp(&(second.sort, &second.name)),
                _ => std::cmp::Ordering::Equal,
            });
        }
        CategoryTree { by_id, child_ids }
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    pub fn count(&self) -> usize {
        self.by_id.len()
    }

    pub fn get(&self, id: Uuid) -> Option<&Category> {
        self.by_id.get(&id)
    }

    pub fn category(&self, id: Option<Uuid>) -> Option<&Category> {
        self.by_id.get(&id?)
    }

    pub fn parent(&self, id: Option<Uuid>) -> Option<&Category> {
        let parent_id = self.category(id)?.parent_id?;
        self.by_id.get(&parent_id)
    }

    pub fn children(&self, id: Uuid) -> Vec<&Category> {
        self.child_ids.get(&id).map(|ids| ids.iter().filter_map(|id| self.by_id.get(id)).collect()).unwrap_or_default()
    }

    /// The top-level category a part is filed under: the category itself, or its parent.
    pub fn root(&self, id: Option<Uuid>) -> Option<&Category> {
        let mut current = self.category(id)?;
        let mut depth = 0;
        while let Some(parent_id) = current.parent_id {
            let Some(next) = self.by_id.get(&parent_id) else { break };
            if depth >= Self::MAX_DEPTH {
                break;
            }
            current = next;
            depth += 1;
        }
        Some(current)
    }

    /// The mark to draw for a category: its own symbol and colour, or its parent's when it has
    /// none of its own. A value this build does not know draws as none, and does not fall
    /// through to the parent: the owner did choose something there.
    pub fn appearance(&self, id: Option<Uuid>) -> (Option<String>, Option<CategoryTone>) {
        let Some(category) = self.category(id) else { return (None, None) };
        let parent = self.parent(Some(category.id));
        let icon = category.icon.clone().or_else(|| parent.and_then(|p| p.icon.clone()));
        let color = category.color.clone().or_else(|| parent.and_then(|p| p.color.clone()));
        (CategoryIcon::known(icon.as_deref()), CategoryTone::from_key(color.as_deref()))
    }

    /// Quality of the subcategory, or of its parent when the subcategory leaves it empty.
    pub fn effective_quality(&self, id: Option<Uuid>) -> Option<Quality> {
        let category = self.category(id)?;
        if let Some(quality) = category.quality {
            return Some(quality);
        }
        self.parent(Some(category.id))?.quality
    }

    /// Whether spending in the category cannot be stopped: its own mark, else its parent's,
    /// else no. Only an expense category is ever essential, and never one of the app.
    pub fn is_essential(&self, id: Option<Uuid>) -> bool {
        let Some(category) = self.category(id) else { return false };
        if category.kind != CategoryKind::Expense || self.system_role(Some(category.id)).is_some() {
            return false;
        }
        if let Some(own) = category.essential {
            return own;
        }
        self.parent(Some(category.id)).and_then(|p| p.essential).unwrap_or(false)
    }

    /// The tax an income in the category owes: its own, else its parent's, else none. A rate
    /// of zero is a subcategory said to owe none under a taxed category: no tax.
    pub fn tax(&self, id: Option<Uuid>) -> Option<IncomeTax> {
        let category = self.category(id)?;
        if category.kind != CategoryKind::Income {
            return None;
        }
        let tax = category.tax.clone().or_else(|| self.parent(Some(category.id)).and_then(|p| p.tax.clone()))?;
        if tax.rate > rust_decimal::Decimal::ZERO { Some(tax) } else { None }
    }

    /// `true` when the subcategory has no quality of its own and follows its parent.
    pub fn inherits_quality(&self, id: Option<Uuid>) -> bool {
        self.category(id).is_some_and(|c| c.parent_id.is_some() && c.quality.is_none())
    }

    /// The system role of the category or of the category it hangs on.
    pub fn system_role(&self, id: Option<Uuid>) -> Option<SystemRole> {
        let category = self.category(id)?;
        if let Some(role) = category.system_role {
            return Some(role);
        }
        self.root(Some(category.id))?.system_role
    }

    pub fn is_under(&self, id: Option<Uuid>, role: SystemRole) -> bool {
        self.system_role(id) == Some(role)
    }

    /// A goal contribution lives in the system Goals category or in one of its subcategories.
    pub fn is_goal_category(&self, id: Option<Uuid>) -> bool {
        self.is_under(id, SystemRole::Goals)
    }

    pub fn is_loan_category(&self, id: Option<Uuid>) -> bool {
        self.is_under(id, SystemRole::Loans)
    }

    /// Limits are forbidden on system categories and on everything under them. An unknown
    /// category accepts no limit either.
    pub fn accepts_limit(&self, id: Option<Uuid>) -> bool {
        let Some(category) = self.category(id) else { return false };
        category.accepts_limit() && self.system_role(Some(category.id)).is_none()
    }

    /// The top-level category with the given system role and kind, if the list carries one;
    /// without a kind, and on a broken list, expenses first, then by sort order and id.
    pub fn system_category(&self, role: SystemRole, kind: Option<CategoryKind>) -> Option<&Category> {
        let index = |k: CategoryKind| CategoryKind::ALL.iter().position(|c| *c == k).unwrap_or(0);
        self.by_id
            .values()
            .filter(|c| c.system_role == Some(role) && c.parent_id.is_none() && kind.is_none_or(|k| c.kind == k))
            .min_by(|left, right| {
                (index(left.kind), left.sort, left.id).cmp(&(index(right.kind), right.sort, right.id))
            })
    }
}
