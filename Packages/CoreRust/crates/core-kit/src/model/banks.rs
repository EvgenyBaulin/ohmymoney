//! Port of CoreKit/Model/Banks.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// A bank (`banks`): the top of «bank → account → card». It owns nothing that moves: the money,
/// the balances, the operations and the counts stay on its accounts, as the cards stay on theirs.
/// A bank is what the owner names first, and what a list of choices shows when the bank has one
/// account and one card (`AccountLabels`).
///
/// A bank's name is its own, among the live banks; an account keeps the name it has, which stays
/// unique among accounts, so nothing the entry line reads changes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bank {
    pub id: Uuid,
    pub name: String,
    /// The place in the lists, ahead of the name; 0 everywhere means alphabetical.
    pub sort: i64,
    pub archived: bool,
}

impl Default for Bank {
    fn default() -> Self {
        Bank { id: Uuid::new_v4(), name: Default::default(), sort: 0, archived: false }
    }
}
