//! A receipt divided among categories: parts by category, what is left of the total, and the
//! remainder given to one category when the owner says so.

use std::collections::HashMap;

use core_kit::{AmountE4, Uuid};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReceiptSplitLine {
    pub category_id: Uuid,
    pub amount_e4: AmountE4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReceiptSplitProblem {
    NonPositiveLine,
    ExceedsTotal,
    NotAllAssigned,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReceiptSplit {
    pub total: AmountE4,
    pub lines: Vec<ReceiptSplitLine>,
}

impl ReceiptSplit {
    pub fn new(total: AmountE4, lines: Vec<ReceiptSplitLine>) -> Self {
        ReceiptSplit { total, lines }
    }

    pub fn remainder(&self) -> AmountE4 {
        self.total - AmountE4::sum(self.lines.iter().map(|l| l.amount_e4))
    }

    /// The lines of one category added together, in the order the categories first appear;
    /// lines of zero dropped.
    pub fn merged(&self) -> Vec<ReceiptSplitLine> {
        let mut order: Vec<Uuid> = Vec::new();
        let mut sums: HashMap<Uuid, AmountE4> = HashMap::new();
        for line in self.lines.iter().filter(|l| !l.amount_e4.is_zero()) {
            if !sums.contains_key(&line.category_id) {
                order.push(line.category_id);
            }
            *sums.entry(line.category_id).or_insert(AmountE4::ZERO) += line.amount_e4;
        }
        order.into_iter().map(|id| ReceiptSplitLine { category_id: id, amount_e4: sums[&id] }).collect()
    }

    /// The parts to write: every line non-negative, together no more than the total, and what
    /// is left given to `remainder_category` (or refused without one).
    pub fn parts(&self, remainder_category: Option<Uuid>) -> Result<Vec<ReceiptSplitLine>, ReceiptSplitProblem> {
        if self.lines.iter().any(|l| l.amount_e4.is_negative()) {
            return Err(ReceiptSplitProblem::NonPositiveLine);
        }
        let mut split = self.clone();
        let left = self.remainder();
        if left.is_negative() {
            return Err(ReceiptSplitProblem::ExceedsTotal);
        }
        if !left.is_zero() {
            let category_id = remainder_category.ok_or(ReceiptSplitProblem::NotAllAssigned)?;
            split.lines.push(ReceiptSplitLine { category_id, amount_e4: left });
        }
        Ok(split.merged())
    }

    /// The total in equal shares among the categories, the indivisible units to the first ones.
    pub fn evenly(total: AmountE4, categories: &[Uuid]) -> ReceiptSplit {
        if categories.is_empty() {
            return ReceiptSplit::new(total, Vec::new());
        }
        let shares = total.split(categories.len() as i64);
        let lines = categories
            .iter()
            .zip(shares)
            .map(|(id, amount)| ReceiptSplitLine { category_id: *id, amount_e4: amount })
            .collect();
        ReceiptSplit::new(total, lines)
    }
}
