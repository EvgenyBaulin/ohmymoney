//! Port of CoreAccounting/Cards/CashbackRules.swift and CashbackRulesMigration.swift.

use std::collections::{HashMap, HashSet};

use core_kit::model::{CashbackPercent, CashbackRule, CashbackRuleKey, Category, CategoryKind, PaymentCard};
use core_kit::{MonthKey, Uuid};

use crate::cards::cashback::{CashbackHolder, holder_of};
use crate::category_tree::CategoryTree;
use crate::collation::compare_case_insensitive;

/// What is wrong with a set of cashback rules about to be saved.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CashbackRuleIssue {
    Duplicate(CashbackRuleKey),
    CategoryNotExpense(Uuid),
    CategoryIsGoal(Uuid),
    CategoryIsReconciliation(Uuid),
    CategoryIsLoan(Uuid),
}

/// Editing the cashback rules.
pub struct CashbackRules;

impl CashbackRules {
    /// The rule to write for «Запомнить»: a rule already kept for the same key gives its id.
    pub fn upserting(rule: &CashbackRule, existing: &[CashbackRule]) -> CashbackRule {
        match existing.iter().find(|r| r.key() == rule.key()) {
            Some(kept) => CashbackRule { id: kept.id, ..rule.clone() },
            None => rule.clone(),
        }
    }

    /// What a save of the rules sheet writes, by key.
    pub fn diff(old: &[CashbackRule], new: &[CashbackRule]) -> (Vec<CashbackRule>, Vec<Uuid>) {
        let mut old_by_key: HashMap<CashbackRuleKey, &CashbackRule> = HashMap::new();
        for rule in old {
            old_by_key.entry(rule.key()).or_insert(rule);
        }
        let old_ids: HashSet<Uuid> = old.iter().map(|r| r.id).collect();
        let mut upserts = Vec::new();
        let mut kept: HashSet<CashbackRuleKey> = HashSet::new();
        for rule in new {
            if !kept.insert(rule.key()) {
                continue;
            }
            if let Some(previous) = old_by_key.get(&rule.key()) {
                if previous.percent == rule.percent && previous.monthly_cap_e4 == rule.monthly_cap_e4 {
                    continue;
                }
                upserts.push(CashbackRule {
                    percent: rule.percent,
                    monthly_cap_e4: rule.monthly_cap_e4,
                    ..(*previous).clone()
                });
            } else {
                let mut added = rule.clone();
                if old_ids.contains(&added.id) {
                    added.id = Uuid::new_v4();
                }
                upserts.push(added);
            }
        }
        let deletions = old.iter().filter(|r| !kept.contains(&r.key())).map(|r| r.id).collect();
        (upserts, deletions)
    }

    pub fn issues(
        rules: &[CashbackRule],
        tree: &CategoryTree,
        reconcile_category_ids: &HashSet<Uuid>,
    ) -> Vec<CashbackRuleIssue> {
        let mut issues = Vec::new();
        let mut seen = HashSet::new();
        for rule in rules {
            if !seen.insert(rule.key()) {
                issues.push(CashbackRuleIssue::Duplicate(rule.key()));
            }
            let Some(category_id) = rule.category_id else { continue };
            if tree.get(category_id).is_some_and(|c| c.kind != CategoryKind::Expense) {
                issues.push(CashbackRuleIssue::CategoryNotExpense(category_id));
            } else if tree.is_goal_category(Some(category_id)) {
                issues.push(CashbackRuleIssue::CategoryIsGoal(category_id));
            } else if tree.is_loan_category(Some(category_id)) {
                issues.push(CashbackRuleIssue::CategoryIsLoan(category_id));
            } else if Self::is_reconciliation(category_id, tree, reconcile_category_ids) {
                issues.push(CashbackRuleIssue::CategoryIsReconciliation(category_id));
            }
        }
        issues
    }

    /// «Как в прошлом месяце»: the month rules of `holder` in `from`, copied into `to` with new ids.
    pub fn copied(from: MonthKey, to: MonthKey, holder: CashbackHolder, rules: &[CashbackRule]) -> Vec<CashbackRule> {
        let taken: HashSet<Option<Uuid>> =
            rules.iter().filter(|r| holder_of(r) == holder && r.month == Some(to)).map(|r| r.category_id).collect();
        rules
            .iter()
            .filter(|r| holder_of(r) == holder && r.month == Some(from) && !taken.contains(&r.category_id))
            .map(|r| CashbackRule {
                id: Uuid::new_v4(),
                account_id: r.account_id,
                card_id: r.card_id,
                category_id: r.category_id,
                month: Some(to),
                percent: r.percent,
                monthly_cap_e4: r.monthly_cap_e4,
            })
            .collect()
    }

    /// The categories a rule may name, parents first, each followed by its children.
    pub fn category_choices(
        tree: &CategoryTree,
        categories: &[Category],
        reconcile_category_ids: &HashSet<Uuid>,
    ) -> Vec<Category> {
        let allowed = |c: &Category| {
            c.kind == CategoryKind::Expense
                && !c.archived
                && !tree.is_goal_category(Some(c.id))
                && !tree.is_loan_category(Some(c.id))
                && !Self::is_reconciliation(c.id, tree, reconcile_category_ids)
        };
        let order = |l: &&Category, r: &&Category| {
            l.sort
                .cmp(&r.sort)
                .then_with(|| {
                    if l.name == r.name {
                        std::cmp::Ordering::Equal
                    } else {
                        compare_case_insensitive(&l.name, &r.name)
                    }
                })
                .then_with(|| l.id.cmp(&r.id))
        };
        let mut parents: Vec<&Category> = categories.iter().filter(|c| c.parent_id.is_none() && allowed(c)).collect();
        parents.sort_by(order);
        let mut result = Vec::new();
        for parent in parents {
            result.push(parent.clone());
            let mut children: Vec<&Category> =
                categories.iter().filter(|c| c.parent_id == Some(parent.id) && allowed(c)).collect();
            children.sort_by(order);
            result.extend(children.into_iter().cloned());
        }
        result
    }

    fn is_reconciliation(category_id: Uuid, tree: &CategoryTree, ids: &HashSet<Uuid>) -> bool {
        ids.contains(&category_id) || tree.parent(Some(category_id)).is_some_and(|p| ids.contains(&p.id))
    }
}

/// The rows the update to account-owned rules moves and drops, by id.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct CashbackRulesMigrationPlan {
    pub moved_up: Vec<Uuid>,
    pub dropped: Vec<Uuid>,
    pub dropped_on_loans: i64,
}

impl CashbackRulesMigrationPlan {
    pub fn is_empty(&self) -> bool {
        self.moved_up.is_empty() && self.dropped.is_empty()
    }
}

/// What the update to the rules that belong to the account does with the rules the cards held.
pub struct CashbackRulesMigration;

impl CashbackRulesMigration {
    pub fn plan(
        rules: &[CashbackRule],
        cards: &[PaymentCard],
        loan_category_ids: &HashSet<Uuid>,
    ) -> CashbackRulesMigrationPlan {
        let mut plan = CashbackRulesMigrationPlan::default();
        let mut kept: Vec<&CashbackRule> = Vec::new();
        for rule in rules {
            if rule.category_id.is_some_and(|c| loan_category_ids.contains(&c)) {
                plan.dropped.push(rule.id);
                plan.dropped_on_loans += 1;
            } else {
                kept.push(rule);
            }
        }
        let live: Vec<&PaymentCard> = cards.iter().filter(|c| !c.archived).collect();
        let mut accounts: Vec<Uuid> = Vec::new();
        for card in &live {
            if !accounts.contains(&card.account_id) {
                accounts.push(card.account_id);
            }
        }
        for account in accounts {
            if kept.iter().any(|r| r.account_id == account && r.card_id.is_none()) {
                continue;
            }
            let ruled: Vec<Vec<&CashbackRule>> = live
                .iter()
                .filter(|c| c.account_id == account)
                .map(|c| kept.iter().copied().filter(|r| r.card_id == Some(c.id)).collect::<Vec<_>>())
                .filter(|held| !held.is_empty())
                .collect();
            let Some(first) = ruled.first() else { continue };
            if ruled.len() == 1 {
                plan.moved_up.extend(first.iter().map(|r| r.id));
            } else if ruled[1..].iter().all(|r| Self::same_rules(r, first)) {
                plan.moved_up.extend(first.iter().map(|r| r.id));
                plan.dropped.extend(ruled[1..].iter().flat_map(|rs| rs.iter().map(|r| r.id)));
            }
        }
        plan
    }

    fn same_rules(left: &[&CashbackRule], right: &[&CashbackRule]) -> bool {
        let percents = |rules: &[&CashbackRule]| {
            let mut map: HashMap<(Option<MonthKey>, Option<Uuid>), CashbackPercent> = HashMap::new();
            for r in rules {
                map.entry((r.month, r.category_id)).or_insert(r.percent);
            }
            map
        };
        percents(left) == percents(right)
    }
}
