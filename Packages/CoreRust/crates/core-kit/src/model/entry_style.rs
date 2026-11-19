//! Port of CoreKit/Model/EntryStyle.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// How a new operation is filled in, chosen in Settings → «Ввод». The raw value is what the
    /// setting `entry.style` and the archive keep: a case is never renamed.
    pub enum EntryStyle {
        /// The floating line at the bottom of the window with the ↓ panel above it: the line is read
        /// for the amount, the category and the place, and the app suggests what it knows.
        Line = "line",
        /// The form of every field, docked at the right of the window and always there: no line and
        /// no hints — the category, the people and the account are chosen by the owner, field by
        /// field.
        Form = "form",
    }
}

impl EntryStyle {
    pub const STANDARD: EntryStyle = EntryStyle::Line;

    pub fn from_stored(stored: Option<&str>) -> Self {
        stored.and_then(Self::from_raw_value).unwrap_or(Self::STANDARD)
    }

    pub fn assists(self) -> bool {
        self == Self::Line
    }
}
