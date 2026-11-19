//! Port of CoreAccounting/Rules/RuleExchange.swift.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use core_kit::kit::name_key::NameKey;
use core_kit::model::{Category, CategoryKind, Place, Rule, RuleAction, RuleCondition, RuleOrigin, Tag, TagName};
use core_kit::{Instant, Uuid};

use crate::category_tree::CategoryTree;
use crate::rules::rule_engine::RuleOrder;
use crate::rules::rule_references::{
    RuleReferenceKind, action_mapping, action_references, condition_mapping, condition_references, rule_is_personal,
};
use crate::rules::rule_validator::{RuleProblem, RuleValidator};

/// A record of the owner's the file mentions, by name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeRef {
    pub id: Uuid,
    pub kind: RuleReferenceKind,
    pub name: String,
    /// For a subcategory, the name of its category.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_kind: Option<CategoryKind>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExchangeRule {
    pub name: String,
    pub conditions: Vec<RuleCondition>,
    pub actions: Vec<RuleAction>,
}

/// Why a file is not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuleBundleFileError {
    TooLarge,
    NotABundle,
    NewerFormat(i64),
    TooManyRules,
}

/// The exchange file: categories, tags and rules by name, and sections other features add.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleBundle {
    pub format_version: i64,
    pub title: String,
    pub refs: Vec<ExchangeRef>,
    pub rules: Vec<ExchangeRule>,
    pub sections: BTreeMap<String, String>,
}

impl Default for RuleBundle {
    fn default() -> Self {
        RuleBundle {
            format_version: Self::CURRENT_FORMAT_VERSION,
            title: String::new(),
            refs: Vec::new(),
            rules: Vec::new(),
            sections: BTreeMap::new(),
        }
    }
}

impl RuleBundle {
    pub const CURRENT_FORMAT_VERSION: i64 = 1;
    pub const FILE_EXTENSION: &'static str = "ohmymoneyrules";
    pub const MAX_BYTES: usize = 2 * 1024 * 1024;
    pub const MAX_RULES: usize = 2_000;
    pub const CASHBACK_SECTION: &'static str = "cashback";
    pub const STARTER_SETS_SECTION: &'static str = "starterSets";

    /// The file as the Swift side writes it: keys sorted, pretty, slashes escaped.
    pub fn encoded(&self) -> Option<Vec<u8>> {
        let value = serde_json::to_value(self).ok()?;
        let mut out = String::new();
        pretty(&value, 0, &mut out);
        Some(out.into_bytes())
    }

    pub fn decoded(data: &[u8]) -> Result<RuleBundle, RuleBundleFileError> {
        if data.len() > Self::MAX_BYTES {
            return Err(RuleBundleFileError::TooLarge);
        }
        let bundle: RuleBundle = serde_json::from_slice(data).map_err(|_| RuleBundleFileError::NotABundle)?;
        if bundle.format_version > Self::CURRENT_FORMAT_VERSION {
            return Err(RuleBundleFileError::NewerFormat(bundle.format_version));
        }
        if bundle.rules.len() > Self::MAX_RULES {
            return Err(RuleBundleFileError::TooManyRules);
        }
        Ok(bundle)
    }
}

/// `JSONEncoder` with `.sortedKeys` and `.prettyPrinted`: two spaces, « : », slashes escaped.
fn pretty(value: &Value, depth: usize, out: &mut String) {
    let pad = |depth: usize| "  ".repeat(depth);
    let scalar = |v: &Value| serde_json::to_string(v).unwrap_or_default().replace('/', "\\/");
    match value {
        Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{\n\n");
                out.push_str(&pad(depth));
                out.push('}');
                return;
            }
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push_str("{\n");
            for (index, key) in keys.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                out.push_str(&scalar(&Value::String((*key).clone())));
                out.push_str(" : ");
                pretty(&map[*key], depth + 1, out);
                out.push_str(if index + 1 < keys.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push('}');
        }
        Value::Array(items) => {
            if items.is_empty() {
                out.push_str("[\n\n");
                out.push_str(&pad(depth));
                out.push(']');
                return;
            }
            out.push_str("[\n");
            for (index, item) in items.iter().enumerate() {
                out.push_str(&pad(depth + 1));
                pretty(item, depth + 1, out);
                out.push_str(if index + 1 < items.len() { ",\n" } else { "\n" });
            }
            out.push_str(&pad(depth));
            out.push(']');
        }
        other => out.push_str(&scalar(other)),
    }
}

/// A record by name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NamedRecord {
    pub id: Uuid,
    pub name: String,
}

/// Everything a rule can point at in one database.
#[derive(Debug, Clone, Default)]
pub struct ExchangeDirectory {
    pub categories: Vec<Category>,
    pub places: Vec<Place>,
    pub tags: Vec<Tag>,
    pub accounts: Vec<NamedRecord>,
    pub cards: Vec<NamedRecord>,
    pub people: Vec<NamedRecord>,
}

/// A rule in the list shown before the file is written, with its checkbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExchangeCandidate {
    pub rule: Rule,
    pub is_personal: bool,
}

impl ExchangeCandidate {
    pub fn selected_by_default(&self) -> bool {
        !self.is_personal
    }

    pub fn id(&self) -> Uuid {
        self.rule.id
    }
}

/// Why a rule the file brings cannot be taken.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RejectedReason {
    Missing { kind: RuleReferenceKind, name: String },
    Invalid(Vec<RuleProblem>),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RejectedRule {
    pub name: String,
    pub reason: RejectedReason,
}

/// What opening an exchange file would add.
#[derive(Debug, Clone, Default)]
pub struct RuleImportPreview {
    pub categories_to_add: Vec<Category>,
    pub categories_matched: Vec<String>,
    pub tags_to_add: Vec<Tag>,
    pub tags_matched: Vec<String>,
    pub rules_to_add: Vec<Rule>,
    pub rules_already_there: Vec<String>,
    pub rules_rejected: Vec<RejectedRule>,
    pub sections: BTreeMap<String, String>,
}

impl RuleImportPreview {
    pub fn is_empty(&self) -> bool {
        self.categories_to_add.is_empty()
            && self.tags_to_add.is_empty()
            && self.rules_to_add.is_empty()
            && self.sections.is_empty()
    }
}

pub struct RuleExchange;

impl RuleExchange {
    pub fn candidates(rules: &[Rule]) -> Vec<ExchangeCandidate> {
        RuleOrder::sorted(rules)
            .into_iter()
            .map(|r| {
                let is_personal = rule_is_personal(&r);
                ExchangeCandidate { rule: r, is_personal }
            })
            .collect()
    }

    /// The file for the rules chosen.
    pub fn export(
        rules: &[Rule],
        extra_categories: &[Uuid],
        directory: &ExchangeDirectory,
        title: &str,
        sections: BTreeMap<String, String>,
    ) -> RuleBundle {
        let tree = CategoryTree::new(&directory.categories);
        let mut refs: Vec<ExchangeRef> = Vec::new();
        let mut seen: HashSet<Uuid> = HashSet::new();
        fn add(
            kind: RuleReferenceKind,
            id: Uuid,
            tree: &CategoryTree,
            directory: &ExchangeDirectory,
            refs: &mut Vec<ExchangeRef>,
            seen: &mut HashSet<Uuid>,
        ) {
            if !seen.insert(id) {
                return;
            }
            let plain =
                |name: &str| ExchangeRef { id, kind, name: name.to_string(), parent: None, category_kind: None };
            match kind {
                RuleReferenceKind::Category => {
                    let Some(category) = tree.get(id) else { return };
                    if let Some(parent) = tree.parent(Some(id)) {
                        add(RuleReferenceKind::Category, parent.id, tree, directory, refs, seen);
                    }
                    refs.push(ExchangeRef {
                        id,
                        kind,
                        name: category.name.clone(),
                        parent: tree.parent(Some(id)).map(|p| p.name.clone()),
                        category_kind: Some(category.kind),
                    });
                }
                RuleReferenceKind::Place => {
                    if let Some(place) = directory.places.iter().find(|p| p.id == id) {
                        refs.push(plain(&place.name));
                    }
                }
                RuleReferenceKind::Tag => {
                    if let Some(tag) = directory.tags.iter().find(|t| t.id == id) {
                        refs.push(plain(&tag.name));
                    }
                }
                RuleReferenceKind::Account => {
                    if let Some(r) = directory.accounts.iter().find(|r| r.id == id) {
                        refs.push(plain(&r.name));
                    }
                }
                RuleReferenceKind::Card => {
                    if let Some(r) = directory.cards.iter().find(|r| r.id == id) {
                        refs.push(plain(&r.name));
                    }
                }
                RuleReferenceKind::Person => {
                    if let Some(r) = directory.people.iter().find(|r| r.id == id) {
                        refs.push(plain(&r.name));
                    }
                }
            }
        }
        for id in extra_categories {
            add(RuleReferenceKind::Category, *id, &tree, directory, &mut refs, &mut seen);
        }
        let ordered = RuleOrder::sorted(rules);
        for rule in &ordered {
            for (kind, id) in rule.conditions.iter().flat_map(condition_references) {
                add(kind, id, &tree, directory, &mut refs, &mut seen);
            }
            for (kind, id) in rule.actions.iter().flat_map(action_references) {
                add(kind, id, &tree, directory, &mut refs, &mut seen);
            }
        }
        RuleBundle {
            title: title.to_string(),
            refs,
            rules: ordered
                .iter()
                .map(|r| ExchangeRule {
                    name: r.name.clone(),
                    conditions: r.conditions.clone(),
                    actions: r.actions.clone(),
                })
                .collect(),
            sections,
            ..Default::default()
        }
    }

    /// What opening `bundle` would add to a database that has `directory` and `existing` rules.
    pub fn preview(
        bundle: &RuleBundle,
        directory: &ExchangeDirectory,
        existing: &[Rule],
        now: Instant,
        make_id: &mut dyn FnMut() -> Uuid,
    ) -> RuleImportPreview {
        let mut preview = RuleImportPreview { sections: bundle.sections.clone(), ..Default::default() };
        let mut map: HashMap<Uuid, Uuid> = HashMap::new();
        let mut categories = directory.categories.clone();
        let mut tags = directory.tags.clone();
        let mut refs_by_id: HashMap<Uuid, &ExchangeRef> = HashMap::new();
        for r in &bundle.refs {
            refs_by_id.entry(r.id).or_insert(r);
        }
        let fold = |s: &str| NameKey::fold(s);
        let category_refs: Vec<&ExchangeRef> =
            bundle.refs.iter().filter(|r| r.kind == RuleReferenceKind::Category).collect();
        for r in category_refs.iter().filter(|r| r.parent.is_none()) {
            let kind = r.category_kind.unwrap_or(CategoryKind::Expense);
            if let Some(local) =
                categories.iter().find(|c| c.parent_id.is_none() && c.kind == kind && fold(&c.name) == fold(&r.name))
            {
                map.insert(r.id, local.id);
                preview.categories_matched.push(r.name.clone());
            } else {
                let sort = categories
                    .iter()
                    .filter(|c| c.parent_id.is_none() && c.kind == kind)
                    .map(|c| c.sort)
                    .max()
                    .unwrap_or(-1)
                    + 1;
                let category = Category { id: make_id(), kind, name: r.name.clone(), sort, ..Default::default() };
                map.insert(r.id, category.id);
                categories.push(category.clone());
                preview.categories_to_add.push(category);
            }
        }
        for r in category_refs.iter().filter(|r| r.parent.is_some()) {
            let Some(parent_name) = r.parent.as_deref() else { continue };
            let Some(parent_ref) =
                category_refs.iter().find(|p| p.parent.is_none() && fold(&p.name) == fold(parent_name))
            else {
                continue;
            };
            let Some(parent_id) = map.get(&parent_ref.id).copied() else { continue };
            if let Some(local) =
                categories.iter().find(|c| c.parent_id == Some(parent_id) && fold(&c.name) == fold(&r.name))
            {
                map.insert(r.id, local.id);
                preview.categories_matched.push(format!("{parent_name} / {}", r.name));
            } else {
                let kind = categories
                    .iter()
                    .find(|c| c.id == parent_id)
                    .map(|c| c.kind)
                    .or(r.category_kind)
                    .unwrap_or(CategoryKind::Expense);
                let sort =
                    categories.iter().filter(|c| c.parent_id == Some(parent_id)).map(|c| c.sort).max().unwrap_or(-1)
                        + 1;
                let category = Category {
                    id: make_id(),
                    parent_id: Some(parent_id),
                    kind,
                    name: r.name.clone(),
                    sort,
                    ..Default::default()
                };
                map.insert(r.id, category.id);
                categories.push(category.clone());
                preview.categories_to_add.push(category);
            }
        }
        for r in bundle.refs.iter().filter(|r| r.kind == RuleReferenceKind::Tag) {
            let Some(name) = TagName::normalized(&r.name) else { continue };
            if let Some(local) = tags.iter().find(|t| TagName::key(&t.name) == TagName::key(&name)) {
                map.insert(r.id, local.id);
                preview.tags_matched.push(local.name.clone());
            } else {
                let tag = Tag { id: make_id(), name, created_at: now, ..Default::default() };
                map.insert(r.id, tag.id);
                tags.push(tag.clone());
                preview.tags_to_add.push(tag);
            }
        }
        for r in &bundle.refs {
            let names: Vec<(Uuid, &str)> = match r.kind {
                RuleReferenceKind::Place => directory.places.iter().map(|p| (p.id, p.name.as_str())).collect(),
                RuleReferenceKind::Account => directory.accounts.iter().map(|p| (p.id, p.name.as_str())).collect(),
                RuleReferenceKind::Card => directory.cards.iter().map(|p| (p.id, p.name.as_str())).collect(),
                RuleReferenceKind::Person => directory.people.iter().map(|p| (p.id, p.name.as_str())).collect(),
                RuleReferenceKind::Category | RuleReferenceKind::Tag => continue,
            };
            if let Some(local) = names.iter().find(|(_, n)| fold(n) == fold(&r.name)) {
                map.insert(r.id, local.0);
            }
        }

        let tree = CategoryTree::new(&categories);
        let live_tags: HashSet<Uuid> = tags.iter().map(|t| t.id).collect();
        let mut fingerprints: HashSet<String> = existing.iter().map(Self::fingerprint).collect();
        let mut position = existing.iter().map(|r| r.position).max().unwrap_or(-1) + 1;
        for exchanged in &bundle.rules {
            let missing: std::cell::RefCell<Option<(RuleReferenceKind, String)>> = std::cell::RefCell::new(None);
            let resolve = |kind: RuleReferenceKind, id: Uuid| -> Option<Uuid> {
                if let Some(local) = map.get(&id) {
                    return Some(*local);
                }
                let mut slot = missing.borrow_mut();
                if slot.is_none() {
                    *slot = Some((kind, refs_by_id.get(&id).map(|r| r.name.clone()).unwrap_or_default()));
                }
                None
            };
            let conditions: Vec<RuleCondition> =
                exchanged.conditions.iter().filter_map(|c| condition_mapping(c, &resolve)).collect();
            let actions: Vec<RuleAction> =
                exchanged.actions.iter().filter_map(|a| action_mapping(a, &resolve)).collect();
            if let Some((kind, name)) = missing.borrow().clone()
                && (conditions.len() != exchanged.conditions.len() || actions.len() != exchanged.actions.len())
            {
                preview.rules_rejected.push(RejectedRule {
                    name: exchanged.name.clone(),
                    reason: RejectedReason::Missing { kind, name },
                });
                continue;
            }
            let rule = Rule {
                name: exchanged.name.clone(),
                position,
                origin: RuleOrigin::Exchange,
                conditions,
                actions,
                created_at: now,
                updated_at: now,
                ..Default::default()
            };
            let problems = RuleValidator::problems(&rule, &tree, Some(&live_tags));
            if !problems.is_empty() {
                preview
                    .rules_rejected
                    .push(RejectedRule { name: exchanged.name.clone(), reason: RejectedReason::Invalid(problems) });
                continue;
            }
            if !fingerprints.insert(Self::fingerprint(&rule)) {
                preview.rules_already_there.push(exchanged.name.clone());
                continue;
            }
            preview.rules_to_add.push(Rule { id: make_id(), ..rule });
            position += 1;
        }
        preview
    }

    /// What makes two rules the same rule: their conditions and actions, in any order.
    pub fn fingerprint(rule: &Rule) -> String {
        fn lines<T: Serialize>(items: &[T]) -> String {
            let mut list: Vec<String> = items.iter().filter_map(core_kit::kit::swift_json::sorted_text).collect();
            list.sort();
            list.join("|")
        }
        format!("{}=>{}", lines(&rule.conditions), lines(&rule.actions))
    }
}
