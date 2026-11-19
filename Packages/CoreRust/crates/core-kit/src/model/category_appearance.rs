//! Port of CoreKit/Model/CategoryAppearance.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// The mark a category wears in the list of operations: a symbol and a colour, both optional.
/// Stored as plain text (`categories.icon`, `categories.color`) so that a value written by a
/// newer build, which this one does not know, is kept as it is and merely drawn as no mark.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryAppearance {
    /// A name of `CategoryIcon`, `nil` for none of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// A key of `CategoryTone`, `nil` for none of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

impl Default for CategoryAppearance {
    fn default() -> Self {
        CategoryAppearance { icon: None, color: None }
    }
}

/// The SF Symbols a category may be marked with, by name.
pub struct CategoryIcon;

impl CategoryIcon {
    pub const ALL: [&'static str; 38] = [
        "cart",
        "fork.knife",
        "cup.and.saucer",
        "takeoutbag.and.cup.and.straw",
        "bus",
        "car",
        "fuelpump",
        "parkingsign",
        "house",
        "bolt",
        "wifi",
        "iphone",
        "cloud",
        "heart",
        "cross.case",
        "pills",
        "figure.run",
        "scissors",
        "tshirt",
        "laptopcomputer",
        "gamecontroller",
        "film",
        "wineglass",
        "gift",
        "airplane",
        "graduationcap",
        "books.vertical",
        "pawprint",
        "figure.2.and.child.holdinghands",
        "creditcard",
        "building.columns",
        "banknote",
        "briefcase",
        "percent",
        "target",
        "wrench.and.screwdriver",
        "shield",
        "ellipsis.circle",
    ];

    pub fn known(name: Option<&str>) -> Option<String> {
        let name = name?;
        Self::ALL.contains(&name).then(|| name.to_string())
    }
}

string_enum! {
    /// The colours a category can take, by the app's own stable keys. Each key is a slot the theme
    /// fills with an ink and a tint of its own, so the mark follows the theme and the contrast
    /// theme without the database holding a colour; which theme colour a slot is lives in the
    /// interface, not here.
    pub enum CategoryTone {
        Accent = "accent",
        Tone1 = "tone1",
        Tone2 = "tone2",
        Tone3 = "tone3",
        Tone4 = "tone4",
        Tone5 = "tone5",
        Neutral = "neutral",
    }
}

impl CategoryAppearance {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.icon.is_none() && self.color.is_none()
    }
}

impl CategoryTone {
    pub fn from_key(key: Option<&str>) -> Option<Self> {
        Self::from_raw_value(key?)
    }

    pub fn key(self) -> &'static str {
        self.raw_value()
    }

    pub fn name_key(self) -> String {
        format!("categories.tone.{}", self.raw_value())
    }
}
