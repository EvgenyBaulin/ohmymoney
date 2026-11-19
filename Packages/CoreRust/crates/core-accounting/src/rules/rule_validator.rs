//! Port of CoreAccounting/Rules/RuleValidator.swift.

use std::collections::HashSet;

use core_kit::kit::name_key::NameKey;
use core_kit::model::{CategoryKind, Rule, RuleAction, RuleCondition, RuleField, TransactionKind};
use core_kit::{AmountE4, Uuid};

use crate::category_tree::CategoryTree;
use crate::rules::rule_references::{RuleReferenceKind, action_references, condition_references};

/// Why a rule cannot be saved as it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuleProblem {
    NoConditions,
    NoActions,
    EmptyText,
    NegativeAmount,
    BadWeekdays,
    BadTime,
    UnknownCategory(Uuid),
    RetiredCategory(Uuid),
    SystemCategory(Uuid),
    MixedCategoryKinds,
    TwoActionsOnOneField(RuleField),
    UnknownTag(Uuid),
    CategoryNeverFits,
    ContradictoryAmounts,
    ContradictoryKinds,
}

/// The places, accounts, cards and people that are alive.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RuleLiveReferences {
    pub places: HashSet<Uuid>,
    pub accounts: HashSet<Uuid>,
    pub cards: HashSet<Uuid>,
    pub people: HashSet<Uuid>,
}

impl RuleLiveReferences {
    pub(crate) fn contains(&self, kind: RuleReferenceKind, id: Uuid) -> bool {
        match kind {
            RuleReferenceKind::Place => self.places.contains(&id),
            RuleReferenceKind::Account => self.accounts.contains(&id),
            RuleReferenceKind::Card => self.cards.contains(&id),
            RuleReferenceKind::Person => self.people.contains(&id),
            RuleReferenceKind::Category | RuleReferenceKind::Tag => true,
        }
    }
}

/// A record a rule names that is deleted or archived.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RuleDeadReference {
    pub kind: RuleReferenceKind,
    pub id: Uuid,
}

pub struct RuleValidator;

impl RuleValidator {
    /// What stops the rule being saved; empty when it is fine.
    pub fn problems(rule: &Rule, tree: &CategoryTree, tags: Option<&HashSet<Uuid>>) -> Vec<RuleProblem> {
        let mut found: Vec<RuleProblem> = Vec::new();
        let mut add = |p: RuleProblem| {
            if !found.contains(&p) {
                found.push(p);
            }
        };
        if rule.conditions.is_empty() {
            add(RuleProblem::NoConditions);
        }
        if rule.actions.is_empty() {
            add(RuleProblem::NoActions);
        }
        for condition in &rule.conditions {
            match condition {
                RuleCondition::TextContains { text } => {
                    if NameKey::fold(text).is_empty() {
                        add(RuleProblem::EmptyText);
                    }
                }
                RuleCondition::AmountAbove { amount_e4 } | RuleCondition::AmountBelow { amount_e4 } => {
                    if amount_e4.is_negative() {
                        add(RuleProblem::NegativeAmount);
                    }
                }
                RuleCondition::Weekdays { weekdays } => {
                    if weekdays.is_empty() || weekdays.iter().any(|d| !(1..=7).contains(d)) {
                        add(RuleProblem::BadWeekdays);
                    }
                }
                RuleCondition::TimeBetween { from_minute, to_minute } => {
                    if !(0..1440).contains(from_minute) || !(0..1440).contains(to_minute) || from_minute == to_minute {
                        add(RuleProblem::BadTime);
                    }
                }
                RuleCondition::Category { id } => {
                    if tree.get(*id).is_none() {
                        add(RuleProblem::UnknownCategory(*id));
                    }
                }
                RuleCondition::Place { .. }
                | RuleCondition::Account { .. }
                | RuleCondition::Card { .. }
                | RuleCondition::Kind { .. } => {}
            }
        }
        let lowest: Option<AmountE4> = rule
            .conditions
            .iter()
            .filter_map(|c| if let RuleCondition::AmountAbove { amount_e4 } = c { Some(*amount_e4) } else { None })
            .max();
        let highest: Option<AmountE4> = rule
            .conditions
            .iter()
            .filter_map(|c| if let RuleCondition::AmountBelow { amount_e4 } = c { Some(*amount_e4) } else { None })
            .min();
        if let (Some(lowest), Some(highest)) = (lowest, highest)
            && lowest >= highest
        {
            add(RuleProblem::ContradictoryAmounts);
        }
        let allowed_kinds: Vec<TransactionKind> = rule
            .conditions
            .iter()
            .filter_map(|c| if let RuleCondition::Kind { kind } = c { Some(*kind) } else { None })
            .collect();
        if allowed_kinds.iter().collect::<HashSet<_>>().len() > 1 {
            add(RuleProblem::ContradictoryKinds);
        }
        let mut seen_fields: HashSet<RuleField> = HashSet::new();
        // The kinds of the categories named, in the order first seen: `first` below is Swift's
        // `Set.first`, which only matters when there is one.
        let mut kinds: Vec<CategoryKind> = Vec::new();
        let insert_kind = |kinds: &mut Vec<CategoryKind>, k: CategoryKind| {
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        };
        for action in &rule.actions {
            if action.field() != RuleField::Tag && !seen_fields.insert(action.field()) {
                add(RuleProblem::TwoActionsOnOneField(action.field()));
            }
            match action {
                RuleAction::SetCategory { id } => {
                    let Some(category) = tree.get(*id) else {
                        add(RuleProblem::UnknownCategory(*id));
                        continue;
                    };
                    if category.archived || tree.parent(Some(*id)).is_some_and(|p| p.archived) {
                        add(RuleProblem::RetiredCategory(*id));
                    }
                    if tree.system_role(Some(*id)).is_some() {
                        add(RuleProblem::SystemCategory(*id));
                    }
                    insert_kind(&mut kinds, category.kind);
                }
                RuleAction::AddTag { id } if tags.is_some_and(|t| !t.contains(id)) => {
                    add(RuleProblem::UnknownTag(*id));
                }
                _ => {}
            }
        }
        for condition in &rule.conditions {
            if let RuleCondition::Category { id } = condition
                && let Some(category) = tree.get(*id)
            {
                insert_kind(&mut kinds, category.kind);
            }
        }
        if kinds.len() > 1 {
            add(RuleProblem::MixedCategoryKinds);
        }
        if let (Some(kind), true) = (allowed_kinds.first(), kinds.len() == 1)
            && kind.category_kind() != kinds[0]
        {
            add(RuleProblem::CategoryNeverFits);
        }
        found
    }

    /// What keeps a saved rule from firing: the records it names that are no longer alive.
    pub fn dead_references(rule: &Rule, live: &RuleLiveReferences) -> Vec<RuleDeadReference> {
        let mut found = Vec::new();
        let named = rule
            .conditions
            .iter()
            .flat_map(condition_references)
            .chain(rule.actions.iter().flat_map(action_references));
        for (kind, id) in named {
            if live.contains(kind, id) {
                continue;
            }
            let dead = RuleDeadReference { kind, id };
            if !found.contains(&dead) {
                found.push(dead);
            }
        }
        found
    }
}
