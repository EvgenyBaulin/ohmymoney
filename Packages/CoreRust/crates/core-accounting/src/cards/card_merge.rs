//! Port of CoreAccounting/Cards/CardMerge.swift.

use std::collections::HashSet;

use core_kit::kit::name_key::NameKey;
use core_kit::kit::text;
use core_kit::model::{CashbackRule, PaymentCard, PaymentMethod};
use core_kit::{MonthKey, Uuid};

use crate::cards::card_rules::CardRules;

/// Why one card cannot be merged into another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CardMergeIssue {
    NotFound,
    SameCard,
    OtherAccount,
    Archived,
}

/// A merge of one card into another card of the same account.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CardMergePlan {
    pub merged: PaymentCard,
    pub kept: PaymentCard,
    pub moved_rules: Vec<CashbackRule>,
    pub dropped_rules: Vec<CashbackRule>,
}

/// «Объединить с…» of a card: only cards of one account merge.
pub struct CardMerge;

impl CardMerge {
    pub fn offered(card: &PaymentCard, cards: &[PaymentCard]) -> bool {
        !card.archived && cards.iter().any(|c| c.id != card.id && c.account_id == card.account_id && !c.archived)
    }

    pub fn targets(card: &PaymentCard, cards: &[PaymentCard]) -> Vec<PaymentCard> {
        CardRules::ordered(cards, card.account_id).into_iter().filter(|c| c.id != card.id).collect()
    }

    pub fn plan(
        merged_id: Uuid,
        kept_id: Uuid,
        cards: &[PaymentCard],
        rules: &[CashbackRule],
        accounts: &[PaymentMethod],
    ) -> Result<CardMergePlan, CardMergeIssue> {
        let (Some(merged), Some(target)) =
            (cards.iter().find(|c| c.id == merged_id), cards.iter().find(|c| c.id == kept_id))
        else {
            return Err(CardMergeIssue::NotFound);
        };
        if merged.id == target.id {
            return Err(CardMergeIssue::SameCard);
        }
        if merged.account_id != target.account_id {
            return Err(CardMergeIssue::OtherAccount);
        }
        if merged.archived || target.archived {
            return Err(CardMergeIssue::Archived);
        }
        let held: HashSet<(Option<MonthKey>, Option<Uuid>)> =
            rules.iter().filter(|r| r.card_id == Some(target.id)).map(|r| (r.month, r.category_id)).collect();
        let mut moved = Vec::new();
        let mut dropped = Vec::new();
        for rule in rules.iter().filter(|r| r.card_id == Some(merged.id)) {
            if held.contains(&(rule.month, rule.category_id)) {
                dropped.push(rule.clone());
            } else {
                moved.push(CashbackRule { card_id: Some(target.id), account_id: target.account_id, ..rule.clone() });
            }
        }
        let account = accounts.iter().find(|a| a.id == target.account_id);
        let mut seen: HashSet<String> = std::iter::once(&target.name)
            .chain(target.aliases.iter())
            .chain(account.into_iter().flat_map(|a| std::iter::once(&a.name).chain(a.aliases.iter())))
            .map(|s| NameKey::fold(s))
            .collect();
        let mut aliases = target.aliases.clone();
        for name in std::iter::once(&merged.name).chain(merged.aliases.iter()) {
            let trimmed = text::trimmed(name);
            let folded = NameKey::fold(trimmed);
            if folded.is_empty() || !seen.insert(folded) {
                continue;
            }
            aliases.push(trimmed.to_string());
        }
        let kept = PaymentCard { aliases, ..target.clone() };
        Ok(CardMergePlan { merged: merged.clone(), kept, moved_rules: moved, dropped_rules: dropped })
    }

    /// The account of a merge once it is made, when the merged card was its main one.
    pub fn account(account: &PaymentMethod, plan: &CardMergePlan) -> Option<PaymentMethod> {
        if account.id != plan.kept.account_id || account.main_card_id != Some(plan.merged.id) {
            return None;
        }
        Some(PaymentMethod { main_card_id: Some(plan.kept.id), ..account.clone() })
    }
}
