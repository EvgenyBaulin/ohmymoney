//! Port of CoreKit/Model/Tags.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// A free label on a part of an operation: «#отпуск», «#подарки». Not an event: an event is a
/// period with a budget, a tag is a word and nothing else, and one part may carry several.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub id: Uuid,
    /// As first typed, without the «#»: «Отпуск». Two names with the same `TagName.key` are one
    /// tag.
    pub name: String,
    pub archived: bool,
    pub created_at: Instant,
}

impl Default for Tag {
    fn default() -> Self {
        Tag { id: Uuid::new_v4(), name: Default::default(), archived: false, created_at: Instant::now() }
    }
}

/// One row of the link between a part and a tag. Tags live on parts, so a split receipt can
/// carry «#день-рождения-маши» on the gift alone.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartTag {
    pub part_id: Uuid,
    pub tag_id: Uuid,
}

impl Default for PartTag {
    fn default() -> Self {
        PartTag { part_id: Default::default(), tag_id: Default::default() }
    }
}

/// The name of a tag: letters, digits, `-` and `_`, at least one letter, a `#` in front dropped.
pub struct TagName;

impl TagName {
    pub const MAX_LENGTH: usize = 40;

    pub fn normalized(raw: &str) -> Option<String> {
        let mut value = text::trimmed(raw);
        if let Some(rest) = value.strip_prefix('#') {
            value = rest;
        }
        let characters = text::characters(value);
        if value.is_empty()
            || characters.len() > Self::MAX_LENGTH
            || !characters.iter().any(|c| c.chars().next().is_some_and(char::is_alphabetic))
            || !characters.iter().all(|c| Self::is_tag_character(c))
        {
            return None;
        }
        Some(value.to_string())
    }

    pub fn key(name: &str) -> String {
        crate::kit::name_key::NameKey::fold(name)
    }

    /// A letter, a number, `-` or `_` (Swift's `Character.isLetter` and `isNumber`: the first
    /// scalar of the character decides).
    pub fn is_tag_character(character: &str) -> bool {
        match character.chars().next() {
            Some(c) => c.is_alphabetic() || c.is_numeric() || character == "-" || character == "_",
            None => false,
        }
    }
}

/// Where tags are kept.
pub struct TagStorage;

impl TagStorage {
    pub const TAGS_TABLE: &'static str = "tags";
    pub const PART_TAGS_TABLE: &'static str = "part_tags";
    pub const TAGS_CSV: &'static str = "tags.csv";
    pub const PART_TAGS_CSV: &'static str = "part_tags.csv";
}
