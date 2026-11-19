//! Port of CoreAccounting/Rules/RuleReferences.swift.

use core_kit::model::{Rule, RuleAction, RuleCondition};
use core_kit::{Uuid, string_enum};

string_enum! {
    /// The kinds of record a rule can point at.
    pub enum RuleReferenceKind {
        Category = "category",
        Place = "place",
        Tag = "tag",
        Account = "account",
        Card = "card",
        Person = "person",
    }
}

/// The records a condition points at.
pub fn condition_references(condition: &RuleCondition) -> Vec<(RuleReferenceKind, Uuid)> {
    match condition {
        RuleCondition::Place { id } => vec![(RuleReferenceKind::Place, *id)],
        RuleCondition::Account { id } => vec![(RuleReferenceKind::Account, *id)],
        RuleCondition::Card { id } => vec![(RuleReferenceKind::Card, *id)],
        RuleCondition::Category { id } => vec![(RuleReferenceKind::Category, *id)],
        _ => Vec::new(),
    }
}

/// The same condition pointing at other records; `None` when `map` knows none for one of them.
pub fn condition_mapping(
    condition: &RuleCondition,
    map: &dyn Fn(RuleReferenceKind, Uuid) -> Option<Uuid>,
) -> Option<RuleCondition> {
    Some(match condition {
        RuleCondition::Place { id } => RuleCondition::Place { id: map(RuleReferenceKind::Place, *id)? },
        RuleCondition::Account { id } => RuleCondition::Account { id: map(RuleReferenceKind::Account, *id)? },
        RuleCondition::Card { id } => RuleCondition::Card { id: map(RuleReferenceKind::Card, *id)? },
        RuleCondition::Category { id } => RuleCondition::Category { id: map(RuleReferenceKind::Category, *id)? },
        other => other.clone(),
    })
}

pub fn action_references(action: &RuleAction) -> Vec<(RuleReferenceKind, Uuid)> {
    match action {
        RuleAction::SetCategory { id } => vec![(RuleReferenceKind::Category, *id)],
        RuleAction::SetForPerson { id } => vec![(RuleReferenceKind::Person, *id)],
        RuleAction::SetPlace { id } => vec![(RuleReferenceKind::Place, *id)],
        RuleAction::AddTag { id } => vec![(RuleReferenceKind::Tag, *id)],
        RuleAction::SetQuality { .. } | RuleAction::SetForWhom { .. } => Vec::new(),
    }
}

pub fn action_mapping(
    action: &RuleAction,
    map: &dyn Fn(RuleReferenceKind, Uuid) -> Option<Uuid>,
) -> Option<RuleAction> {
    Some(match action {
        RuleAction::SetCategory { id } => RuleAction::SetCategory { id: map(RuleReferenceKind::Category, *id)? },
        RuleAction::SetForPerson { id } => RuleAction::SetForPerson { id: map(RuleReferenceKind::Person, *id)? },
        RuleAction::SetPlace { id } => RuleAction::SetPlace { id: map(RuleReferenceKind::Place, *id)? },
        RuleAction::AddTag { id } => RuleAction::AddTag { id: map(RuleReferenceKind::Tag, *id)? },
        other => other.clone(),
    })
}

/// Whether the rule names an account, a card or a person of the owner.
pub fn rule_is_personal(rule: &Rule) -> bool {
    rule.conditions.iter().any(|c| c.is_personal()) || rule.actions.iter().any(|a| a.is_personal())
}
