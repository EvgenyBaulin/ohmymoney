//! Port of CoreAccounting/Tags/TagBook.swift.

use std::collections::{HashMap, HashSet};

use core_kit::model::{PartTag, Rule, RuleAction, Tag, TagName};
use core_kit::{Instant, Uuid};

/// The tags and their links to parts, and the changes the tag dictionary allows.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct TagBook {
    pub tags: Vec<Tag>,
    pub links: Vec<PartTag>,
}

/// What renaming a tag comes to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RenameOutcome {
    Renamed(TagEdit),
    /// The name is another tag's already: the choice is to merge the two.
    Collides(Tag),
    InvalidName,
    UnknownTag,
}

impl RenameOutcome {
    pub fn edit(&self) -> Option<&TagEdit> {
        match self {
            RenameOutcome::Renamed(edit) => Some(edit),
            _ => None,
        }
    }
}

impl TagBook {
    pub fn new(tags: Vec<Tag>, links: Vec<PartTag>) -> Self {
        TagBook { tags, links }
    }

    pub fn tag(&self, id: Uuid) -> Option<&Tag> {
        self.tags.iter().find(|t| t.id == id)
    }

    /// The tag whose name is `name` by the rule of names.
    pub fn tag_named(&self, name: &str) -> Option<&Tag> {
        let key = TagName::key(&TagName::normalized(name).unwrap_or_else(|| name.to_string()));
        self.tags.iter().find(|t| TagName::key(&t.name) == key)
    }

    pub fn tag_ids(&self, part_id: Uuid) -> Vec<Uuid> {
        self.links.iter().filter(|l| l.part_id == part_id).map(|l| l.tag_id).collect()
    }

    pub fn part_ids(&self, tag_id: Uuid) -> HashSet<Uuid> {
        self.links.iter().filter(|l| l.tag_id == tag_id).map(|l| l.part_id).collect()
    }

    /// The tags for names typed in a line: one that exists is used (an archived one comes back),
    /// one that does not is created.
    pub fn resolving(&self, names: &[String], now: Instant, make_id: &mut dyn FnMut() -> Uuid) -> (TagBook, Vec<Uuid>) {
        let mut book = self.clone();
        let mut ids: Vec<Uuid> = Vec::new();
        for raw in names {
            let Some(name) = TagName::normalized(raw) else { continue };
            if let Some(index) = book.tags.iter().position(|t| TagName::key(&t.name) == TagName::key(&name)) {
                book.tags[index].archived = false;
                if !ids.contains(&book.tags[index].id) {
                    ids.push(book.tags[index].id);
                }
            } else {
                let tag = Tag { id: make_id(), name, created_at: now, ..Default::default() };
                ids.push(tag.id);
                book.tags.push(tag);
            }
        }
        (book, ids)
    }

    /// The links that put `ids` on `part_id`, leaving out those already there.
    pub fn attaching(&self, ids: &[Uuid], part_id: Uuid) -> Vec<PartTag> {
        let mut seen: HashSet<Uuid> = self.tag_ids(part_id).into_iter().collect();
        ids.iter().filter(|id| seen.insert(**id)).map(|id| PartTag { part_id, tag_id: *id }).collect()
    }

    pub fn renaming(&self, id: Uuid, new_name: &str) -> RenameOutcome {
        let Some(index) = self.tags.iter().position(|t| t.id == id) else { return RenameOutcome::UnknownTag };
        let Some(name) = TagName::normalized(new_name) else { return RenameOutcome::InvalidName };
        if let Some(other) = self.tags.iter().find(|t| t.id != id && TagName::key(&t.name) == TagName::key(&name)) {
            return RenameOutcome::Collides(other.clone());
        }
        let mut after = self.clone();
        after.tags[index].name = name;
        RenameOutcome::Renamed(TagEdit { before: self.clone(), after })
    }

    /// «Объединить с…»: the links of `source` move to `target`, `source` goes.
    pub fn merging(&self, source: Uuid, target: Uuid) -> Option<TagEdit> {
        if source == target || self.tag(source).is_none() || self.tag(target).is_none() {
            return None;
        }
        let mut after = self.clone();
        after.tags.retain(|t| t.id != source);
        let mut present: HashSet<PartTag> = self.links.iter().filter(|l| l.tag_id == target).cloned().collect();
        let mut moved = Vec::new();
        for link in self.links.iter().filter(|l| l.tag_id == source) {
            let link = PartTag { part_id: link.part_id, tag_id: target };
            if present.insert(link.clone()) {
                moved.push(link);
            }
        }
        after.links = self.links.iter().filter(|l| l.tag_id != source).cloned().chain(moved).collect();
        Some(TagEdit { before: self.clone(), after })
    }

    /// Deleting takes the tag off every part.
    pub fn deleting(&self, id: Uuid) -> Option<TagEdit> {
        self.tag(id)?;
        let mut after = self.clone();
        after.tags.retain(|t| t.id != id);
        after.links.retain(|l| l.tag_id != id);
        Some(TagEdit { before: self.clone(), after })
    }

    /// Archiving hides the tag from the lists of choices; the links stay.
    pub fn archiving(&self, id: Uuid, archived: bool) -> Option<TagEdit> {
        let index = self.tags.iter().position(|t| t.id == id)?;
        let mut after = self.clone();
        after.tags[index].archived = archived;
        Some(TagEdit { before: self.clone(), after })
    }

    /// A part gone for good takes its links with it.
    pub fn dropping_parts(&self, part_ids: &HashSet<Uuid>) -> TagBook {
        TagBook {
            tags: self.tags.clone(),
            links: self.links.iter().filter(|l| !part_ids.contains(&l.part_id)).cloned().collect(),
        }
    }
}

/// A change of the tag dictionary as one step: the two states and what differs.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TagEdit {
    pub before: TagBook,
    pub after: TagBook,
}

impl TagEdit {
    pub fn removed_tags(&self) -> Vec<Tag> {
        let kept: HashSet<Uuid> = self.after.tags.iter().map(|t| t.id).collect();
        self.before.tags.iter().filter(|t| !kept.contains(&t.id)).cloned().collect()
    }

    pub fn changed_tags(&self) -> Vec<Tag> {
        let mut old: HashMap<Uuid, &Tag> = HashMap::new();
        for t in &self.before.tags {
            old.entry(t.id).or_insert(t);
        }
        self.after.tags.iter().filter(|t| old.get(&t.id) != Some(t)).cloned().collect()
    }

    pub fn added_links(&self) -> Vec<PartTag> {
        let old: HashSet<&PartTag> = self.before.links.iter().collect();
        self.after.links.iter().filter(|l| !old.contains(l)).cloned().collect()
    }

    pub fn removed_links(&self) -> Vec<PartTag> {
        let kept: HashSet<&PartTag> = self.after.links.iter().collect();
        self.before.links.iter().filter(|l| !kept.contains(l)).cloned().collect()
    }

    pub fn undone(&self) -> &TagBook {
        &self.before
    }

    /// The rules after the change: an action that names the tag follows a merge or goes with a
    /// deleted tag. The second list holds the rules left with no action at all.
    pub fn rewriting(&self, rules: &[Rule], merged: Option<(Uuid, Uuid)>) -> (Vec<Rule>, Vec<Uuid>) {
        let gone: HashSet<Uuid> = self.removed_tags().iter().map(|t| t.id).collect();
        let mut changed = Vec::new();
        let mut emptied = Vec::new();
        for rule in rules {
            let mut actions: Vec<RuleAction> = Vec::new();
            for action in &rule.actions {
                let RuleAction::AddTag { id } = action else {
                    actions.push(action.clone());
                    continue;
                };
                if !gone.contains(id) {
                    actions.push(action.clone());
                    continue;
                }
                if let Some((source, target)) = merged
                    && source == *id
                {
                    let target = RuleAction::AddTag { id: target };
                    if !actions.contains(&target) {
                        actions.push(target);
                    }
                }
            }
            if actions == rule.actions {
                continue;
            }
            if actions.is_empty() {
                emptied.push(rule.id);
            } else {
                changed.push(Rule { actions, ..rule.clone() });
            }
        }
        (changed, emptied)
    }
}
