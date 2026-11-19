//! Port of EntryKindTilesTests.swift.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_kit::model::{EntryKindTile, EntryKindTiles, TransactionKind};

fn kind(kind: TransactionKind) -> EntryKindTile {
    EntryKindTile::Kind(kind)
}

#[test]
fn fiveTilesPutTheMostUsedAloneOnTop() {
    let rows = EntryKindTiles::rows(&EntryKindTiles::ALL, kind(TransactionKind::Expense));
    assert_eq!(
        rows,
        vec![
            vec![kind(TransactionKind::Expense)],
            vec![kind(TransactionKind::Income), kind(TransactionKind::Reimbursement)],
            vec![kind(TransactionKind::Refund), EntryKindTile::Transfer],
        ]
    );
}

#[test]
fn theMostUsedIsTheOneThatStretches() {
    let rows = EntryKindTiles::rows(&EntryKindTiles::ALL, kind(TransactionKind::Income));
    assert_eq!(rows.first(), Some(&vec![kind(TransactionKind::Income)]));
    assert!(rows.iter().skip(1).all(|row| row.len() == 2));
    let shown: BTreeSet<String> = rows.iter().flatten().map(|t| format!("{t:?}")).collect();
    let all: BTreeSet<String> = EntryKindTiles::ALL.iter().map(|t| format!("{t:?}")).collect();
    assert_eq!(shown, all, "every tile is in sight");
}

#[test]
fn anEvenNumberIsPairsInTheUsualOrder() {
    let four = &EntryKindTiles::ALL[..4];
    let rows = EntryKindTiles::rows(four, kind(TransactionKind::Refund));
    assert_eq!(
        rows,
        vec![
            vec![kind(TransactionKind::Expense), kind(TransactionKind::Income)],
            vec![kind(TransactionKind::Reimbursement), kind(TransactionKind::Refund)],
        ]
    );
}

#[test]
fn aMostUsedThatIsNotShownLetsTheFirstStretch() {
    let three = [kind(TransactionKind::Expense), kind(TransactionKind::Income), kind(TransactionKind::Refund)];
    assert_eq!(
        EntryKindTiles::rows(&three, EntryKindTile::Transfer).first(),
        Some(&vec![kind(TransactionKind::Expense)])
    );
}

#[test]
fn theMostUsedKindIsCountedAndExpenseWinsATie() {
    assert_eq!(EntryKindTiles::most_used(&[]), kind(TransactionKind::Expense));
    assert_eq!(
        EntryKindTiles::most_used(&[TransactionKind::Income, TransactionKind::Income, TransactionKind::Expense]),
        kind(TransactionKind::Income)
    );
    assert_eq!(
        EntryKindTiles::most_used(&[TransactionKind::Income, TransactionKind::Expense]),
        kind(TransactionKind::Expense)
    );
}
