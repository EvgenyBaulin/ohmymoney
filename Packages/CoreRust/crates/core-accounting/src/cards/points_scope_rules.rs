//! Port of CoreAccounting/Cards/PointsScopeRules.swift.

use std::collections::{HashMap, HashSet};

use core_kit::Uuid;
use core_kit::model::{PaymentMethod, PointsScope, TransactionDraft, TransactionEntry, TransactionKind};

use crate::category_tree::CategoryTree;

/// What is wrong with a purchase paid with points that count only somewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointsScopeIssue {
    OtherPlace,
    OtherCategory { parts: i64 },
}

/// Points of a shop or an app tied to one place or one category: earned and spent only there; a
/// subcategory counts as its category; both — the purchase has to match both.
pub struct PointsScopeRules;

impl PointsScopeRules {
    pub fn covers(
        scope: Option<&PointsScope>,
        category_id: Option<Uuid>,
        place_id: Option<Uuid>,
        tree: &CategoryTree,
    ) -> bool {
        let Some(scope) = scope.filter(|s| !s.is_empty()) else { return true };
        if let Some(place) = scope.place_id
            && Some(place) != place_id
        {
            return false;
        }
        if let Some(category) = scope.category_id
            && !Self::is_within(category_id, category, tree)
        {
            return false;
        }
        true
    }

    /// Whether `category_id` is `ancestor` or hangs under it, the walk bounded.
    pub fn is_within(category_id: Option<Uuid>, ancestor: Uuid, tree: &CategoryTree) -> bool {
        let Some(mut current) = category_id else { return false };
        let mut seen = HashSet::new();
        while seen.insert(current) {
            if current == ancestor {
                return true;
            }
            let Some(parent) = tree.category(Some(current)).and_then(|c| c.parent_id) else { return false };
            current = parent;
        }
        false
    }

    /// The scope the cashback of `holder_account` is earned under.
    pub fn earning_scope(holder_account: Option<Uuid>, accounts: &HashMap<Uuid, PaymentMethod>) -> Option<PointsScope> {
        let account = accounts.get(&holder_account?)?;
        if let Some(points) = account.cashback_points_account_id.filter(|p| *p != account.id) {
            return accounts.get(&points).and_then(|a| a.points_scope.clone()).and_then(PointsScope::non_empty);
        }
        account.points_scope.clone().and_then(PointsScope::non_empty)
    }

    /// What is wrong with paying `categories` at `place_id` from `account`.
    pub fn spending_issues(
        kind: TransactionKind,
        categories: &[Option<Uuid>],
        place_id: Option<Uuid>,
        account: Option<&PaymentMethod>,
        tree: &CategoryTree,
    ) -> Vec<PointsScopeIssue> {
        if kind != TransactionKind::Expense {
            return Vec::new();
        }
        let Some(scope) = account.and_then(|a| a.points_scope.clone()).and_then(PointsScope::non_empty) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        if let Some(place) = scope.place_id
            && Some(place) != place_id
        {
            found.push(PointsScopeIssue::OtherPlace);
        }
        if let Some(category) = scope.category_id {
            let outside =
                categories.iter().filter(|c| c.is_some_and(|c| !Self::is_within(Some(c), category, tree))).count();
            if outside > 0 {
                found.push(PointsScopeIssue::OtherCategory { parts: outside as i64 });
            }
        }
        found
    }

    pub fn spending_issues_entry(
        entry: &TransactionEntry,
        account: Option<&PaymentMethod>,
        tree: &CategoryTree,
    ) -> Vec<PointsScopeIssue> {
        let categories: Vec<Option<Uuid>> = entry.parts.iter().map(|p| p.category_id).collect();
        Self::spending_issues(entry.transaction.kind, &categories, entry.transaction.place_id, account, tree)
    }

    pub fn spending_issues_draft(
        draft: &TransactionDraft,
        account: Option<&PaymentMethod>,
        tree: &CategoryTree,
    ) -> Vec<PointsScopeIssue> {
        let categories: Vec<Option<Uuid>> = draft.parts.iter().map(|p| p.category_id).collect();
        Self::spending_issues(draft.kind, &categories, draft.place_id, account, tree)
    }

    pub fn spendable(
        accounts: &[PaymentMethod],
        category_id: Option<Uuid>,
        place_id: Option<Uuid>,
        tree: &CategoryTree,
    ) -> Vec<PaymentMethod> {
        accounts
            .iter()
            .filter(|a| Self::covers(a.points_scope.as_ref(), category_id, place_id, tree))
            .cloned()
            .collect()
    }
}
