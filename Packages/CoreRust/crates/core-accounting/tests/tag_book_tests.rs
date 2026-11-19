//! Port of CoreAccountingTests/Rules/TagBookTests.swift: tags, names and the dictionary.
#![allow(non_snake_case)]

use std::collections::HashSet;

use core_accounting::tags::tag_book::{RenameOutcome, TagBook};
use core_kit::model::{PartTag, Rule, RuleAction, RuleCondition, Tag, TagName, TransactionKind};
use core_kit::{Instant, Uuid};

fn tag(name: &str, archived: bool) -> Tag {
    Tag { id: Uuid::new_v4(), name: name.into(), archived, created_at: Instant::EPOCH }
}

fn link(part_id: Uuid, tag_id: Uuid) -> PartTag {
    PartTag { part_id, tag_id }
}

fn rule(actions: Vec<RuleAction>) -> Rule {
    Rule::new(vec![RuleCondition::Kind { kind: TransactionKind::Expense }], actions, Instant::EPOCH)
}

#[test]
fn aTagIsAWordWithALetter() {
    assert_eq!(TagName::normalized("#отпуск").as_deref(), Some("отпуск"));
    assert_eq!(TagName::normalized("  #Турция-2026 ").as_deref(), Some("Турция-2026"));
    assert_eq!(TagName::normalized("день_рождения").as_deref(), Some("день_рождения"));
    assert_eq!(TagName::normalized("#"), None);
    assert_eq!(TagName::normalized("#1"), None, "a number is not a tag");
    assert_eq!(TagName::normalized("#два слова"), None);
    assert_eq!(TagName::normalized("#a#b"), None);
    assert_eq!(TagName::normalized(&format!("#{}", "а".repeat(41))), None);
    assert!(TagName::normalized(&format!("#{}", "а".repeat(40))).is_some());
}

#[test]
fn caseAndYoAreNotDifferences() {
    assert_eq!(TagName::key("Отпуск"), TagName::key("отпуск"));
    assert_eq!(TagName::key("Ёлка"), TagName::key("елка"));
}

#[test]
fn resolvingFindsCreatesAndDedupes() {
    let existing = tag("Отпуск", true);
    let book = TagBook::new(vec![existing.clone()], vec![]);
    let mut counter = 0;
    let names: Vec<String> = ["#отпуск", "#Турция", "#турция", "#7"].iter().map(|s| s.to_string()).collect();
    let (after, ids) = book.resolving(&names, Instant::EPOCH, &mut || {
        counter += 1;
        Uuid::new_v4()
    });
    assert_eq!(ids.len(), 2);
    assert_eq!(ids[0], existing.id);
    assert_eq!(after.tags.len(), 2);
    assert_eq!(after.tag(existing.id).map(|t| t.archived), Some(false), "typing an archived tag brings it back");
    assert_eq!(counter, 1);
}

#[test]
fn attachingSkipsWhatIsThere() {
    let (part, one, two) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let book = TagBook::new(vec![], vec![link(part, one)]);
    assert_eq!(book.attaching(&[one, two, two], part), vec![link(part, two)]);
}

#[test]
fn renamingRefusesANameThatIsAnotherTags() {
    let a = tag("турция", false);
    let b = tag("Турция2026", false);
    let book = TagBook::new(vec![a.clone(), b.clone()], vec![]);
    match book.renaming(b.id, "#Турция") {
        RenameOutcome::Collides(other) => assert_eq!(other.id, a.id),
        _ => panic!("expected a collision"),
    }
    assert_eq!(book.renaming(b.id, "#1"), RenameOutcome::InvalidName);
    assert_eq!(book.renaming(Uuid::new_v4(), "x"), RenameOutcome::UnknownTag);
    let renamed = book.renaming(b.id, "Поездка");
    assert_eq!(renamed.edit().and_then(|e| e.after.tag(b.id)).map(|t| t.name.as_str()), Some("Поездка"));
    let again = book.renaming(a.id, "Турция");
    assert_eq!(again.edit().and_then(|e| e.after.tag(a.id)).map(|t| t.name.as_str()), Some("Турция"));
}

#[test]
fn mergingMovesLinksAndKeepsOneLinkPerPart() {
    let a = tag("турция", false);
    let b = tag("Турция2026", false);
    let (p1, p2, p3) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let book =
        TagBook::new(vec![a.clone(), b.clone()], vec![link(p1, a.id), link(p1, b.id), link(p2, b.id), link(p3, a.id)]);
    let edit = book.merging(b.id, a.id).unwrap();
    assert_eq!(edit.after.tags.iter().map(|t| t.id).collect::<Vec<_>>(), vec![a.id]);
    assert_eq!(edit.after.part_ids(a.id), HashSet::from([p1, p2, p3]));
    assert_eq!(edit.after.links.len(), 3);
    assert_eq!(edit.removed_tags().iter().map(|t| t.id).collect::<Vec<_>>(), vec![b.id]);
    assert_eq!(edit.added_links(), vec![link(p2, a.id)]);
    assert_eq!(edit.undone(), &book, "one undo");
    assert!(book.merging(a.id, a.id).is_none());
    assert!(book.merging(Uuid::new_v4(), a.id).is_none());
}

#[test]
fn deletingTakesTheTagOffEveryPart() {
    let a = tag("турция", false);
    let b = tag("работа", false);
    let part = Uuid::new_v4();
    let book = TagBook::new(vec![a.clone(), b.clone()], vec![link(part, a.id), link(part, b.id)]);
    let edit = book.deleting(a.id).unwrap();
    assert_eq!(edit.after.tag_ids(part), vec![b.id]);
    assert_eq!(edit.removed_links(), vec![link(part, a.id)]);
    assert_eq!(edit.undone(), &book);
}

#[test]
fn archivingKeepsTheLinks() {
    let a = tag("турция", false);
    let part = Uuid::new_v4();
    let book = TagBook::new(vec![a.clone()], vec![link(part, a.id)]);
    let edit = book.archiving(a.id, true).unwrap();
    assert_eq!(edit.after.tag(a.id).map(|t| t.archived), Some(true));
    assert_eq!(edit.after.links, book.links);
    assert_eq!(edit.changed_tags().iter().map(|t| t.id).collect::<Vec<_>>(), vec![a.id]);
}

#[test]
fn rulesFollowAMergeAndLoseADeletedTag() {
    let a = tag("турция", false);
    let b = tag("Турция2026", false);
    let book = TagBook::new(vec![a.clone(), b.clone()], vec![]);
    let cat = Uuid::new_v4();
    let follows = rule(vec![RuleAction::AddTag { id: b.id }, RuleAction::SetCategory { id: cat }]);
    let only_tag = rule(vec![RuleAction::AddTag { id: b.id }]);
    let both = rule(vec![RuleAction::AddTag { id: a.id }, RuleAction::AddTag { id: b.id }]);
    let merge = book.merging(b.id, a.id).unwrap();
    let (changed, emptied) = merge.rewriting(&[follows.clone(), only_tag.clone(), both.clone()], Some((b.id, a.id)));
    assert!(emptied.is_empty());
    assert_eq!(
        changed.iter().find(|r| r.id == follows.id).map(|r| r.actions.clone()),
        Some(vec![RuleAction::AddTag { id: a.id }, RuleAction::SetCategory { id: cat }])
    );
    assert_eq!(
        changed.iter().find(|r| r.id == both.id).map(|r| r.actions.clone()),
        Some(vec![RuleAction::AddTag { id: a.id }]),
        "no duplicate"
    );
    let deletion = book.deleting(b.id).unwrap();
    let (changed, emptied) = deletion.rewriting(&[follows, only_tag.clone()], None);
    assert_eq!(emptied, vec![only_tag.id]);
    assert_eq!(changed.first().map(|r| r.actions.clone()), Some(vec![RuleAction::SetCategory { id: cat }]));
}
