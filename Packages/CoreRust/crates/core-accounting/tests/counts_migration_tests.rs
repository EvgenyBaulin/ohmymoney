//! Port of CoreAccountingTests/CountsMigrationTests.swift: whether each compared count of a sheet
//! written before the update records its difference, read from what the sheet left behind.
#![allow(non_snake_case)]

use std::collections::{HashMap, HashSet};

use core_accounting::accounts::counts_migration::{CountsMigration, MigratingCount, MigratingCountOperation as Op};
use core_kit::{AmountE4, Uuid};

fn row(sheet: Uuid, difference: Option<i64>, operation: Op) -> MigratingCount {
    MigratingCount {
        id: Uuid::new_v4(),
        reconciliation_id: sheet,
        difference_e4: difference.map(AmountE4::whole),
        operation,
    }
}

struct Rows {
    a: MigratingCount,
    b: MigratingCount,
    c: MigratingCount,
    d: MigratingCount,
    e: MigratingCount,
    f: MigratingCount,
    g: MigratingCount,
    h: MigratingCount,
    i: MigratingCount,
}

impl Rows {
    // The rows of the four sheets, one per line of the table of the rule.
    fn new() -> Self {
        let (r1, r2, r3, r4) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        Rows {
            a: row(r1, Some(-500), Op::Live),
            b: row(r1, Some(0), Op::None),
            c: row(r1, Some(300), Op::Binned),
            d: row(r2, Some(0), Op::None),
            e: row(r2, Some(0), Op::None),
            f: row(r3, Some(-200), Op::None),
            g: row(r3, Some(0), Op::None),
            h: row(r4, Some(10), Op::None),
            i: row(r4, Some(-1_000), Op::Live),
        }
    }

    fn all(&self) -> Vec<MigratingCount> {
        [&self.a, &self.b, &self.c, &self.d, &self.e, &self.f, &self.g, &self.h, &self.i].into_iter().copied().collect()
    }

    fn modes(&self) -> HashMap<Uuid, bool> {
        CountsMigration::records_difference(&self.all())
    }
}

#[test]
fn itsOwnLiveOperationRecords() {
    let r = Rows::new();
    assert!(r.modes()[&r.a.id]);
}

#[test]
fn aZeroRowOfASheetWithAnOperationRecords() {
    let r = Rows::new();
    assert!(r.modes()[&r.b.id]);
}

#[test]
fn itsOwnBinnedOperationKeeps() {
    let r = Rows::new();
    assert!(!(r.modes()[&r.c.id]));
}

#[test]
fn aSheetAllAtZeroRecords() {
    let r = Rows::new();
    let modes = r.modes();
    assert!(modes[&r.d.id]);
    assert!(modes[&r.e.id]);
}

#[test]
fn aDifferenceWithoutAnyOperationKeeps() {
    let r = Rows::new();
    assert!(!(r.modes()[&r.f.id]));
}

#[test]
fn aZeroRowOfASheetSavedWithoutRecordingKeeps() {
    let r = Rows::new();
    assert!(!(r.modes()[&r.g.id]));
}

/// A difference in dollars had no rate in 1.1 and so no operation; its sheet recorded.
#[test]
fn aDifferenceWithoutARateOfARecordingSheetRecords() {
    let r = Rows::new();
    assert!(r.modes()[&r.h.id]);
}

#[test]
fn theLiveRowOfThatSheetRecords() {
    let r = Rows::new();
    assert!(r.modes()[&r.i.id]);
}

#[test]
fn everyRowGetsAMode() {
    let r = Rows::new();
    let modes = r.modes();
    assert_eq!(modes.keys().copied().collect::<HashSet<_>>(), r.all().iter().map(|x| x.id).collect::<HashSet<_>>());
    assert_eq!(modes.values().filter(|v| **v).count(), 6);
    assert_eq!(modes.values().filter(|v| !**v).count(), 3);
}

/// A difference that does not read is not zero: it proves nothing of «nothing to decline».
#[test]
fn anUnreadableDifferenceCountsAsNotZero() {
    let sheet = Uuid::new_v4();
    let zero = row(sheet, Some(0), Op::None);
    let unreadable = row(sheet, None, Op::None);
    let modes = CountsMigration::records_difference(&[zero, unreadable]);
    assert!(!(modes[&zero.id]));
    assert!(!(modes[&unreadable.id]));
    // Alone at zero, the same sheet would have recorded.
    assert!(CountsMigration::records_difference(&[zero])[&zero.id]);
    // And an operation still proves the sheet recorded.
    let paid = row(sheet, Some(50), Op::Binned);
    assert!(CountsMigration::records_difference(&[unreadable, paid])[&unreadable.id]);
}

/// One sheet says nothing about another: the operation of R1 does not make R3 record.
#[test]
fn sheetsAreJudgedApart() {
    let r = Rows::new();
    let alone = CountsMigration::records_difference(&[r.f, r.g]);
    let together = CountsMigration::records_difference(&[r.a, r.f, r.g, r.d]);
    assert!(!alone[&r.f.id] && !alone[&r.g.id]);
    assert!(!together[&r.f.id] && !together[&r.g.id]);
    assert!(together[&r.a.id] && together[&r.d.id]);
    // The order the rows come in changes nothing.
    let mut reversed = r.all();
    reversed.reverse();
    assert_eq!(CountsMigration::records_difference(&reversed), r.modes());
}

#[test]
fn noRowsNoModes() {
    assert!(CountsMigration::records_difference(&[]).is_empty());
}
