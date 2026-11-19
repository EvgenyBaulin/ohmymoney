//! Port of CoreAccounting/Rules/RuleEngine.swift.

use std::collections::HashSet;

use core_kit::Uuid;
use core_kit::kit::name_key::NameKey;
use core_kit::model::{ForWhom, Quality, Rule, RuleAction, RuleCondition, RuleField, TransactionKind};

use crate::bulk_edit_rule::BulkSkipReason;
use crate::category_tree::CategoryTree;
use crate::rules::rule_subject::{PartFacts, RuleSubject};

/// «На кого» as a rule sets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuleForWhom {
    Group(ForWhom),
    Person(Uuid),
}

/// A value a rule set and the rule that set it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RuledValue<V> {
    pub value: V,
    pub rule_id: Uuid,
}

/// An action that lost to an earlier rule on a field with one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShadowedAction {
    pub rule_id: Uuid,
    pub field: RuleField,
    pub won_by: Uuid,
}

/// An action that cannot be taken for this operation, and why.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IgnoredAction {
    pub rule_id: Uuid,
    pub action: RuleAction,
    pub reason: BulkSkipReason,
}

/// What the rules of the list say about one operation (or one of its parts).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RuleVerdict {
    pub matched_rule_ids: Vec<Uuid>,
    pub category: Option<RuledValue<Uuid>>,
    pub quality: Option<RuledValue<Quality>>,
    pub for_whom: Option<RuledValue<RuleForWhom>>,
    pub place: Option<RuledValue<Uuid>>,
    pub tags: Vec<RuledValue<Uuid>>,
    pub shadowed: Vec<ShadowedAction>,
    pub ignored: Vec<IgnoredAction>,
}

impl RuleVerdict {
    pub fn is_empty(&self) -> bool {
        self.category.is_none()
            && self.quality.is_none()
            && self.for_whom.is_none()
            && self.place.is_none()
            && self.tags.is_empty()
    }
}

/// The rules of the owner's list, applied: conditions joined by «и», the list read in order,
/// tags adding up, the first rule winning a field with one value.
pub struct RuleEngine;

impl RuleEngine {
    pub fn matches(rule: &Rule, subject: &RuleSubject, part: Option<&PartFacts>) -> bool {
        if !rule.enabled || rule.conditions.is_empty() || rule.actions.is_empty() {
            return false;
        }
        rule.conditions.iter().all(|c| Self::holds(c, subject, part))
    }

    pub fn holds(condition: &RuleCondition, subject: &RuleSubject, part: Option<&PartFacts>) -> bool {
        match condition {
            RuleCondition::TextContains { text } => {
                let needle = NameKey::fold(text);
                if needle.is_empty() {
                    return false;
                }
                if subject.texts.iter().any(|t| t.contains(&needle)) {
                    return true;
                }
                match part {
                    Some(part) => part.text.contains(&needle),
                    None => subject.parts.iter().any(|p| p.text.contains(&needle)),
                }
            }
            RuleCondition::Place { id } => subject.place_id == Some(*id),
            RuleCondition::AmountAbove { amount_e4 } => subject.amount_rub_e4.is_some_and(|a| a > *amount_e4),
            RuleCondition::AmountBelow { amount_e4 } => subject.amount_rub_e4.is_some_and(|a| a < *amount_e4),
            RuleCondition::Account { id } => subject.account_id == Some(*id),
            RuleCondition::Card { id } => subject.card_id == Some(*id),
            RuleCondition::Kind { kind } => subject.kind == *kind,
            RuleCondition::Category { id } => match part {
                Some(part) => part.category_scope.contains(id),
                None => subject.parts.iter().any(|p| p.category_scope.contains(id)),
            },
            RuleCondition::Weekdays { weekdays } => subject.weekday.is_some_and(|d| weekdays.contains(&d)),
            RuleCondition::TimeBetween { from_minute, to_minute } => {
                let Some(minute) = subject.minute_of_day else { return false };
                if from_minute <= to_minute {
                    minute >= *from_minute && minute < *to_minute
                } else {
                    minute >= *from_minute || minute < *to_minute
                }
            }
        }
    }

    /// The parts a matching rule reaches: those its category conditions name, or all of them.
    pub fn reaches(rule: &Rule, part: &PartFacts) -> bool {
        let empty = RuleSubject::new(TransactionKind::Expense);
        rule.conditions.iter().all(|c| match c {
            RuleCondition::Category { .. } => Self::holds(c, &empty, Some(part)),
            _ => true,
        })
    }

    /// What the rules say about the operation, or — with `part` — about that part of it.
    pub fn evaluate(
        subject: &RuleSubject,
        rules: &[Rule],
        tree: Option<&CategoryTree>,
        part: Option<&PartFacts>,
        presorted: bool,
    ) -> RuleVerdict {
        let mut verdict = RuleVerdict::default();
        let mut tag_seen: HashSet<Uuid> = HashSet::new();
        let ordered = if presorted { rules.to_vec() } else { RuleOrder::sorted(rules) };
        for rule in ordered.iter().filter(|r| Self::matches(r, subject, part)) {
            verdict.matched_rule_ids.push(rule.id);
            for action in &rule.actions {
                if let Some(tree) = tree
                    && let Some(reason) = Self::refusal(action, subject.kind, tree)
                {
                    verdict.ignored.push(IgnoredAction { rule_id: rule.id, action: action.clone(), reason });
                    continue;
                }
                match action {
                    RuleAction::SetCategory { id } => {
                        Self::set(&mut verdict.category, *id, rule.id, RuleField::Category, &mut verdict.shadowed)
                    }
                    RuleAction::SetQuality { quality } => {
                        Self::set(&mut verdict.quality, *quality, rule.id, RuleField::Quality, &mut verdict.shadowed)
                    }
                    RuleAction::SetForWhom { for_whom } => Self::set(
                        &mut verdict.for_whom,
                        RuleForWhom::Group(*for_whom),
                        rule.id,
                        RuleField::ForWhom,
                        &mut verdict.shadowed,
                    ),
                    RuleAction::SetForPerson { id } => Self::set(
                        &mut verdict.for_whom,
                        RuleForWhom::Person(*id),
                        rule.id,
                        RuleField::ForWhom,
                        &mut verdict.shadowed,
                    ),
                    RuleAction::SetPlace { id } => {
                        Self::set(&mut verdict.place, *id, rule.id, RuleField::Place, &mut verdict.shadowed)
                    }
                    RuleAction::AddTag { id } => {
                        if tag_seen.insert(*id) {
                            verdict.tags.push(RuledValue { value: *id, rule_id: rule.id });
                        }
                    }
                }
            }
        }
        verdict
    }

    fn set<V: PartialEq>(
        slot: &mut Option<RuledValue<V>>,
        value: V,
        rule_id: Uuid,
        field: RuleField,
        shadowed: &mut Vec<ShadowedAction>,
    ) {
        match slot {
            Some(current) => {
                if current.value != value {
                    shadowed.push(ShadowedAction { rule_id, field, won_by: current.rule_id });
                }
            }
            None => *slot = Some(RuledValue { value, rule_id }),
        }
    }

    /// Why an action cannot be taken for an operation of this kind.
    pub(crate) fn refusal(action: &RuleAction, kind: TransactionKind, tree: &CategoryTree) -> Option<BulkSkipReason> {
        match action {
            RuleAction::SetCategory { id } => {
                let Some(target) =
                    tree.get(*id).filter(|t| !t.archived && !tree.parent(Some(*id)).is_some_and(|p| p.archived))
                else {
                    return Some(BulkSkipReason::RetiredCategory);
                };
                if tree.system_role(Some(*id)).is_some() {
                    return Some(BulkSkipReason::SystemCategory);
                }
                if target.kind == kind.category_kind() { None } else { Some(BulkSkipReason::OtherKind) }
            }
            RuleAction::SetQuality { .. } => {
                if kind.has_quality() {
                    None
                } else {
                    Some(BulkSkipReason::NoQuality)
                }
            }
            RuleAction::SetForWhom { .. } | RuleAction::SetForPerson { .. } => match kind {
                TransactionKind::Income => Some(BulkSkipReason::FieldNotForKind),
                TransactionKind::Reimbursement => Some(BulkSkipReason::MoneyReturned),
                TransactionKind::Expense | TransactionKind::Refund => None,
            },
            RuleAction::SetPlace { .. } => match kind {
                TransactionKind::Income => Some(BulkSkipReason::IncomeHasNoPlace),
                TransactionKind::Reimbursement => Some(BulkSkipReason::FieldNotForKind),
                TransactionKind::Expense | TransactionKind::Refund => None,
            },
            RuleAction::AddTag { .. } => None,
        }
    }
}

/// The order of precedence of the list: `position`, then the older rule, then the id.
pub struct RuleOrder;

impl RuleOrder {
    pub fn sorted(rules: &[Rule]) -> Vec<Rule> {
        let mut list = rules.to_vec();
        list.sort_by(|l, r| l.position.cmp(&r.position).then(l.created_at.cmp(&r.created_at)).then(l.id.cmp(&r.id)));
        list
    }

    /// The list with positions 0, 1, 2 … in the order of precedence.
    pub fn renumbered(rules: &[Rule]) -> Vec<Rule> {
        Self::sorted(rules).into_iter().enumerate().map(|(i, r)| Rule { position: i as i64, ..r }).collect()
    }

    /// `id` moved to `index` (0 = first); the others keep their order.
    pub fn moved(id: Uuid, index: i64, rules: &[Rule]) -> Vec<Rule> {
        let mut list = Self::sorted(rules);
        let Some(from) = list.iter().position(|r| r.id == id) else { return Self::renumbered(rules) };
        let rule = list.remove(from);
        let at = index.clamp(0, list.len() as i64) as usize;
        list.insert(at, rule);
        list.into_iter().enumerate().map(|(i, r)| Rule { position: i as i64, ..r }).collect()
    }
}

/// Who wins when the same field is filled from several sources: the owner, a rule, the history,
/// the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SuggestionSource {
    Owner = 0,
    Rule = 1,
    History = 2,
    Model = 3,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Suggestion<V> {
    pub value: V,
    pub source: SuggestionSource,
    pub rule_id: Option<Uuid>,
}

pub struct SuggestionPriority;

impl SuggestionPriority {
    /// The suggestion of the strongest source; among equals, the first listed.
    pub fn pick<V: Clone>(candidates: &[Suggestion<V>]) -> Option<Suggestion<V>> {
        let mut best: Option<&Suggestion<V>> = None;
        for candidate in candidates {
            match best {
                None => best = Some(candidate),
                Some(current) if candidate.source < current.source => best = Some(candidate),
                Some(_) => {}
            }
        }
        best.cloned()
    }
}
