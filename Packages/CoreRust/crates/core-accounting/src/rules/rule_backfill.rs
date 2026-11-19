//! Port of CoreAccounting/Rules/RuleBackfill.swift.

use std::collections::{BTreeMap, HashMap, HashSet};

use core_kit::kit::day_rates::DayRates;
use core_kit::kit::name_key::NameKey;
use core_kit::model::{CategorySource, PartTag, Place, Rule, RuleAction, RuleCondition, RuleField, TransactionEntry};
use core_kit::{CalendarContext, Instant, Uuid};

use crate::bulk_edit_rule::{BulkEdit, BulkEditOutcome, BulkEditRule, BulkSkip, BulkSkipReason};
use crate::category_tree::CategoryTree;
use crate::quality_resolver::ManualQualityHistory;
use crate::rules::rule_engine::{RuleEngine, RuleForWhom, RuleOrder, RuleVerdict};
use crate::rules::rule_subject::RuleSubject;

/// One thing a rule would change, for the preview to list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RuleFieldChange {
    pub transaction_id: Uuid,
    pub part_id: Option<Uuid>,
    pub field: RuleField,
    pub rule_id: Uuid,
}

/// An operation the rules would change, before and after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleBackfillItem {
    pub before: TransactionEntry,
    pub after: TransactionEntry,
    pub added_tags: Vec<PartTag>,
    pub changes: Vec<RuleFieldChange>,
    pub matched_rule_ids: Vec<Uuid>,
    /// The owner edited the operation after writing it: the preview starts with it unticked.
    pub edited_by_hand: bool,
    pub kept: Vec<BulkSkipReason>,
}

impl RuleBackfillItem {
    pub fn id(&self) -> Uuid {
        self.before.id()
    }

    pub fn selected_by_default(&self) -> bool {
        !self.edited_by_hand
    }
}

/// What a rule has taught: one lesson per rule.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RuleLesson {
    pub rule_id: Uuid,
    pub category_id: Uuid,
    pub text: Option<String>,
}

/// What «Применить к прошлым» would do, worked out without writing anything.
#[derive(Debug, Clone)]
pub struct RuleBackfillPlan {
    pub items: Vec<RuleBackfillItem>,
    pub scanned: i64,
    pub matched: i64,
    pub unchanged: i64,
    pub skipped: Vec<BulkSkip>,
    pub conflicts: i64,
    rules_by_id: HashMap<Uuid, Rule>,
}

/// The write one «Применить» makes: one step for ⌘Z.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleBackfillCommit {
    pub writes: Vec<TransactionEntry>,
    pub tag_links_to_add: Vec<PartTag>,
    pub undo: RuleBackfillUndo,
    pub lessons: Vec<RuleLesson>,
}

/// Takes the whole step back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleBackfillUndo {
    pub entries: Vec<TransactionEntry>,
    pub tag_links_to_remove: Vec<PartTag>,
}

impl RuleBackfillPlan {
    pub fn default_selection(&self) -> HashSet<Uuid> {
        self.items.iter().filter(|i| i.selected_by_default()).map(|i| i.id()).collect()
    }

    /// What the owner ticked becomes the write: exactly the `after` of the preview.
    pub fn commit(&self, selection: Option<&HashSet<Uuid>>) -> RuleBackfillCommit {
        let default = self.default_selection();
        let chosen = selection.unwrap_or(&default);
        let picked: Vec<&RuleBackfillItem> = self.items.iter().filter(|i| chosen.contains(&i.id())).collect();
        let mut lessons: BTreeMap<Uuid, RuleLesson> = BTreeMap::new();
        for item in &picked {
            for change in item.changes.iter().filter(|c| c.field == RuleField::Category) {
                if lessons.contains_key(&change.rule_id) {
                    continue;
                }
                let Some(rule) = self.rules_by_id.get(&change.rule_id) else { continue };
                let Some(category_id) = rule.actions.iter().find_map(|a| match a {
                    RuleAction::SetCategory { id } => Some(*id),
                    _ => None,
                }) else {
                    continue;
                };
                let text = rule.conditions.iter().find_map(|c| match c {
                    RuleCondition::TextContains { text } => Some(text.clone()),
                    _ => None,
                });
                lessons.insert(change.rule_id, RuleLesson { rule_id: change.rule_id, category_id, text });
            }
        }
        let added: Vec<PartTag> = picked.iter().flat_map(|i| i.added_tags.iter().cloned()).collect();
        RuleBackfillCommit {
            writes: picked.iter().filter(|i| i.after != i.before).map(|i| i.after.clone()).collect(),
            tag_links_to_add: added.clone(),
            undo: RuleBackfillUndo {
                entries: picked.iter().map(|i| i.before.clone()).collect(),
                tag_links_to_remove: added,
            },
            lessons: lessons.into_values().collect(),
        }
    }
}

struct Outcome {
    item: Option<RuleBackfillItem>,
    kept: Vec<BulkSkipReason>,
    conflicts: i64,
}

/// The rules run over history: the dry run, and the write it is the preview of.
pub struct RuleBackfill;

impl RuleBackfill {
    /// How long after writing an edit still counts as part of writing, in milliseconds.
    pub const HAND_EDIT_GRACE_MILLIS: i64 = 60_000;

    pub fn plan(
        rules: &[Rule],
        entries: &[TransactionEntry],
        tree: &CategoryTree,
        places: &HashMap<Uuid, Place>,
        existing_tags: &[PartTag],
        history: &ManualQualityHistory,
        calendar: &CalendarContext,
        now: Instant,
    ) -> RuleBackfillPlan {
        let mut rules_by_id = HashMap::new();
        for rule in rules {
            rules_by_id.entry(rule.id).or_insert_with(|| rule.clone());
        }
        let mut plan = RuleBackfillPlan {
            items: Vec::new(),
            scanned: 0,
            matched: 0,
            unchanged: 0,
            skipped: Vec::new(),
            conflicts: 0,
            rules_by_id,
        };
        // Folded once here, not once per operation: folding a name is idempotent.
        let live: Vec<Rule> = RuleOrder::sorted(rules)
            .into_iter()
            .filter(|r| r.enabled && !r.conditions.is_empty() && !r.actions.is_empty())
            .map(|r| Rule {
                conditions: r
                    .conditions
                    .iter()
                    .map(|c| match c {
                        RuleCondition::TextContains { text } => {
                            RuleCondition::TextContains { text: NameKey::fold(text) }
                        }
                        other => other.clone(),
                    })
                    .collect(),
                ..r
            })
            .collect();
        if live.is_empty() {
            plan.scanned = entries.len() as i64;
            return plan;
        }
        let linked: HashSet<PartTag> = existing_tags.iter().cloned().collect();
        for entry in entries.iter().filter(|e| !e.transaction.is_deleted()) {
            plan.scanned += 1;
            let subject = RuleSubject::from_entry(entry, places, tree, calendar);
            let whole = RuleEngine::evaluate(&subject, &live, Some(tree), None, true);
            if whole.matched_rule_ids.is_empty() {
                continue;
            }
            plan.matched += 1;
            let outcome = Self::apply(entry, &subject, &whole, &live, tree, history, &linked, calendar, now);
            plan.conflicts += outcome.conflicts;
            if outcome.item.as_ref().is_none_or(|i| i.after == i.before && i.added_tags.is_empty()) {
                plan.unchanged += 1;
                if let Some(reason) = outcome.kept.first() {
                    plan.skipped.push(BulkSkip::new(entry.id(), *reason));
                }
                continue;
            }
            let Some(mut item) = outcome.item else { continue };
            item.kept = outcome.kept;
            for reason in &item.kept {
                plan.skipped.push(BulkSkip { transaction_id: entry.id(), reason: *reason, is_partial: true });
            }
            plan.items.push(item);
        }
        plan
    }

    fn apply(
        entry: &TransactionEntry,
        subject: &RuleSubject,
        whole: &RuleVerdict,
        rules: &[Rule],
        tree: &CategoryTree,
        history: &ManualQualityHistory,
        linked: &HashSet<PartTag>,
        calendar: &CalendarContext,
        now: Instant,
    ) -> Outcome {
        let rates = DayRates::empty();
        let empty_history = ManualQualityHistory::default();
        let mut after = entry.clone();
        let mut changes: Vec<RuleFieldChange> = Vec::new();
        let mut added_tags: Vec<PartTag> = Vec::new();
        let mut kept: Vec<BulkSkipReason> = Vec::new();
        let note = |kept: &mut Vec<BulkSkipReason>, reason: BulkSkipReason| {
            if !kept.contains(&reason) {
                kept.push(reason);
            }
        };

        if let Some(place) = whole.place {
            match BulkEditRule::apply(
                &BulkEdit::Place(Some(place.value)),
                &after,
                tree,
                &empty_history,
                &[],
                &rates,
                calendar,
            ) {
                BulkEditOutcome::Changed(changed, _) => {
                    after = changed;
                    changes.push(RuleFieldChange {
                        transaction_id: entry.id(),
                        part_id: None,
                        field: RuleField::Place,
                        rule_id: place.rule_id,
                    });
                }
                BulkEditOutcome::Skipped(reason) => note(&mut kept, reason),
                BulkEditOutcome::Unchanged => {}
            }
        }

        for index in 0..after.parts.len().min(subject.parts.len()) {
            let facts = &subject.parts[index];
            let verdict = RuleEngine::evaluate(subject, rules, Some(tree), Some(facts), true);
            let mut edits: Vec<(BulkEdit, RuleField, Uuid)> = Vec::new();
            if let Some(category) = verdict.category
                && Some(category.value) != after.parts[index].category_id
            {
                edits.push((BulkEdit::Category(category.value), RuleField::Category, category.rule_id));
            }
            if let Some(quality) = verdict.quality {
                edits.push((BulkEdit::Quality(quality.value), RuleField::Quality, quality.rule_id));
            }
            if let Some(for_whom) = verdict.for_whom {
                match for_whom.value {
                    RuleForWhom::Group(group) => {
                        edits.push((BulkEdit::ForWhom(group), RuleField::ForWhom, for_whom.rule_id))
                    }
                    RuleForWhom::Person(id) => {
                        edits.push((BulkEdit::ForPerson(id), RuleField::ForWhom, for_whom.rule_id))
                    }
                }
            }
            let mut single =
                TransactionEntry { transaction: after.transaction.clone(), parts: vec![after.parts[index].clone()] };
            for (edit, field, rule_id) in edits {
                match BulkEditRule::apply(&edit, &single, tree, history, &[], &rates, calendar) {
                    BulkEditOutcome::Changed(mut changed, _) => {
                        if field == RuleField::Category && changed.parts[0].category_id != single.parts[0].category_id {
                            changed.parts[0].category_source = CategorySource::Template;
                        }
                        single = changed;
                        changes.push(RuleFieldChange {
                            transaction_id: entry.id(),
                            part_id: Some(single.parts[0].id),
                            field,
                            rule_id,
                        });
                    }
                    BulkEditOutcome::Skipped(reason) => note(&mut kept, reason),
                    BulkEditOutcome::Unchanged => {}
                }
            }
            after.parts[index] = single.parts[0].clone();
            for tag in &verdict.tags {
                let link = PartTag { part_id: after.parts[index].id, tag_id: tag.value };
                if linked.contains(&link) || added_tags.contains(&link) {
                    continue;
                }
                changes.push(RuleFieldChange {
                    transaction_id: entry.id(),
                    part_id: Some(link.part_id),
                    field: RuleField::Tag,
                    rule_id: tag.rule_id,
                });
                added_tags.push(link);
            }
        }

        if after != *entry {
            after.transaction.updated_at = now;
        }
        let edited_by_hand =
            entry.transaction.updated_at.millis - entry.transaction.created_at.millis > Self::HAND_EDIT_GRACE_MILLIS;
        Outcome {
            item: Some(RuleBackfillItem {
                before: entry.clone(),
                after,
                added_tags,
                changes,
                matched_rule_ids: whole.matched_rule_ids.clone(),
                edited_by_hand,
                kept: Vec::new(),
            }),
            kept,
            conflicts: whole.shadowed.len() as i64,
        }
    }
}
