//! Port of CoreAccounting/Banks/BankMerge.swift.

use core_kit::Uuid;
use core_kit::model::{Bank, PaymentMethod};

use crate::accounts::account_merge::AccountMerge;
use crate::banks::bank_rules::BankRules;

/// What a merge does to who can see the money.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VisibilityEffect {
    None,
    SourceBecomesVisible,
    SourceBecomesHidden,
}

impl AccountMerge {
    /// The bank an account stands under for a merge: its bank, or the account itself.
    pub fn bank(account: &PaymentMethod) -> Uuid {
        account.bank_id.unwrap_or(account.id)
    }

    /// Whether `source` may be merged into `target`: two accounts of one bank.
    pub fn can_merge(source: &PaymentMethod, target: &PaymentMethod) -> bool {
        source.id != target.id && Self::bank(source) == Self::bank(target)
    }

    pub fn visibility_effect(source: &PaymentMethod, target: &PaymentMethod) -> VisibilityEffect {
        match (source.hidden, target.hidden) {
            (true, false) => VisibilityEffect::SourceBecomesVisible,
            (false, true) => VisibilityEffect::SourceBecomesHidden,
            _ => VisibilityEffect::None,
        }
    }
}

/// Why one bank cannot be merged into another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BankMergeIssue {
    NotFound,
    SameBank,
    Archived,
}

/// A merge of one bank into another, worked out before it is written.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BankMergePlan {
    pub merged: Bank,
    pub kept: Bank,
    pub moved_accounts: Vec<PaymentMethod>,
}

/// «Объединить с…» of a bank: a bank owns no money, so a merge moves none.
pub struct BankMerge;

impl BankMerge {
    pub fn offered(bank: &Bank, banks: &[Bank]) -> bool {
        !bank.archived && banks.iter().any(|b| b.id != bank.id && !b.archived)
    }

    pub fn targets(bank: &Bank, banks: &[Bank]) -> Vec<Bank> {
        BankRules::ordered(banks).into_iter().filter(|b| b.id != bank.id).collect()
    }

    pub fn plan(
        merged_id: Uuid,
        kept_id: Uuid,
        banks: &[Bank],
        accounts: &[PaymentMethod],
    ) -> Result<BankMergePlan, BankMergeIssue> {
        let (Some(merged), Some(kept)) =
            (banks.iter().find(|b| b.id == merged_id), banks.iter().find(|b| b.id == kept_id))
        else {
            return Err(BankMergeIssue::NotFound);
        };
        if merged.id == kept.id {
            return Err(BankMergeIssue::SameBank);
        }
        if merged.archived || kept.archived {
            return Err(BankMergeIssue::Archived);
        }
        let moved = BankRules::accounts(merged.id, accounts)
            .into_iter()
            .map(|a| PaymentMethod { bank_id: Some(kept.id), ..a })
            .collect();
        Ok(BankMergePlan { merged: merged.clone(), kept: kept.clone(), moved_accounts: moved })
    }
}
