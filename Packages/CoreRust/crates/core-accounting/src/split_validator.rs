//! Port of CoreAccounting/SplitValidator.swift.

use std::fmt;

use core_kit::model::{PartDraft, TransactionDraft};
use core_kit::{AmountE4, Uuid};

use crate::category_tree::CategoryTree;

/// What stops a split operation from being saved. The cases carry ids, never amounts or notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitProblem {
    NoParts,
    /// The parts do not add up to the total.
    Unbalanced,
    EmptyPart(Uuid),
    CategoryMissing(Uuid),
    /// A part paid for somebody else has to name the person who owes me.
    DebtorMissing(Uuid),
    /// A part filed under Goals has to name the goal it contributes to.
    GoalMissing(Uuid),
    /// A part naming a goal has to be filed under the subcategory of that goal.
    GoalCategoryMismatch(Uuid),
}

impl fmt::Display for SplitProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            SplitProblem::NoParts => "An operation needs at least one part.",
            SplitProblem::Unbalanced => "The parts have to add up to the total of the operation.",
            SplitProblem::EmptyPart(_) => "Every part needs an amount above zero.",
            SplitProblem::CategoryMissing(_) => "Every part needs a category.",
            SplitProblem::DebtorMissing(_) => "A part paid for somebody else needs the person who owes it back.",
            SplitProblem::GoalMissing(_) => "A contribution to a goal needs the goal.",
            SplitProblem::GoalCategoryMismatch(_) => {
                "A contribution to a goal belongs in the subcategory of that goal."
            }
        })
    }
}

impl std::error::Error for SplitProblem {}

/// The state of a split as the ↓ panel shows it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SplitValidation {
    /// Amount not distributed between the parts yet.
    pub unallocated: AmountE4,
    pub problems: Vec<SplitProblem>,
}

impl SplitValidation {
    pub fn is_balanced(&self) -> bool {
        self.unallocated.is_zero()
    }

    pub fn can_save(&self) -> bool {
        self.problems.is_empty()
    }
}

/// Splitting one operation into parts: the parts have to add up to the total.
pub struct SplitValidator;

impl SplitValidator {
    /// Checks a draft. Without categories the Goals rules are skipped.
    pub fn validate(draft: &TransactionDraft, categories: &CategoryTree) -> SplitValidation {
        let mut problems = Vec::new();
        if draft.parts.is_empty() {
            problems.push(SplitProblem::NoParts);
        } else if !draft.unallocated().is_zero() {
            problems.push(SplitProblem::Unbalanced);
        }
        for part in &draft.parts {
            if part.amount.raw <= 0 {
                problems.push(SplitProblem::EmptyPart(part.id));
            }
            if part.category_id.is_none() && part.goal_id.is_none() {
                problems.push(SplitProblem::CategoryMissing(part.id));
            }
            if part.reimbursable && part.debtor_person_id.is_none() {
                problems.push(SplitProblem::DebtorMissing(part.id));
            }
            problems.extend(Self::goal_problems(part, categories));
        }
        SplitValidation { unallocated: draft.unallocated(), problems }
    }

    /// The first problem, for the call sites that only want to save or fail.
    pub fn check(draft: &TransactionDraft, categories: &CategoryTree) -> Result<(), SplitProblem> {
        match Self::validate(draft, categories).problems.first() {
            Some(problem) => Err(*problem),
            None => Ok(()),
        }
    }

    fn goal_problems(part: &PartDraft, categories: &CategoryTree) -> Vec<SplitProblem> {
        if categories.is_empty() {
            return Vec::new();
        }
        let is_goal_category = categories.is_goal_category(part.category_id);
        if is_goal_category && part.goal_id.is_none() {
            return vec![SplitProblem::GoalMissing(part.id)];
        }
        if part.goal_id.is_some() && part.category_id.is_some() && !is_goal_category {
            return vec![SplitProblem::GoalCategoryMismatch(part.id)];
        }
        Vec::new()
    }

    /// Equal shares that add up exactly to the original.
    pub fn equal_shares(amount: AmountE4, count: i64) -> Vec<AmountE4> {
        amount.split(count)
    }

    /// Rewrites the parts of a draft as equal shares of its total.
    pub fn split_equally(draft: &TransactionDraft, count: i64) -> TransactionDraft {
        if count <= 0 {
            return draft.clone();
        }
        let shares = Self::equal_shares(draft.amount, count);
        let mut result = draft.clone();
        result.parts = shares
            .into_iter()
            .enumerate()
            .map(|(index, share)| {
                let mut part = draft.parts.get(index).cloned().unwrap_or_default();
                part.amount = share;
                part.amount_expression = None;
                part
            })
            .collect();
        result
    }

    /// The remainder the ↓ panel shows next to the parts.
    pub fn unallocated(draft: &TransactionDraft) -> AmountE4 {
        draft.unallocated()
    }
}
