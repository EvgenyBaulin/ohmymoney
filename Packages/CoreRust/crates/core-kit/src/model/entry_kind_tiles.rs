//! Port of CoreKit/Model/EntryKindTiles.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// A tile of the kinds of entry: an operation of a kind, or a transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryKindTile {
    Kind(TransactionKind),
    Transfer,
}

/// How the tiles of the kinds of entry are laid out.
pub struct EntryKindTiles;

impl EntryKindTiles {
    pub const ALL: [EntryKindTile; 5] = [
        EntryKindTile::Kind(TransactionKind::Expense),
        EntryKindTile::Kind(TransactionKind::Income),
        EntryKindTile::Kind(TransactionKind::Reimbursement),
        EntryKindTile::Kind(TransactionKind::Refund),
        EntryKindTile::Transfer,
    ];

    /// Rows of two; an odd tile out stands alone on the first row, the most used one if shown.
    pub fn rows(tiles: &[EntryKindTile], most_used: EntryKindTile) -> Vec<Vec<EntryKindTile>> {
        if tiles.is_empty() {
            return Vec::new();
        }
        let mut rest: Vec<EntryKindTile> = tiles.to_vec();
        let mut rows = Vec::new();
        if tiles.len() % 2 == 1 {
            let alone = if tiles.contains(&most_used) { most_used } else { tiles[0] };
            rest.retain(|tile| *tile != alone);
            rows.push(vec![alone]);
        }
        for pair in rest.chunks(2) {
            rows.push(pair.to_vec());
        }
        rows
    }

    /// The kind written most often; of equal counts the one earlier in the order of the tiles.
    pub fn most_used(kinds: &[TransactionKind]) -> EntryKindTile {
        let order = [
            TransactionKind::Expense,
            TransactionKind::Income,
            TransactionKind::Reimbursement,
            TransactionKind::Refund,
        ];
        let count = |kind: TransactionKind| kinds.iter().filter(|k| **k == kind).count();
        let mut best = order[0];
        for kind in order.into_iter().skip(1) {
            if count(kind) > count(best) {
                best = kind;
            }
        }
        EntryKindTile::Kind(best)
    }
}
