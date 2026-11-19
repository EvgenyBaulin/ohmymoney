//! Amount changes in statement merges.
#![allow(non_snake_case)]

use core_csv::statements::statement_duplicates::{StatementAmountChange, StatementManualEntry};
use core_csv::statements::statement_model::{ImportedOperation, StatementMoment};
use core_kit::{AmountE4, DateOnly};

fn day() -> DateOnly {
    DateOnly::new(2026, 11, 5)
}

fn bank(whole: i64) -> ImportedOperation {
    ImportedOperation {
        profile_id: "sample".into(),
        source_index: 0,
        moment: StatementMoment::day(day()),
        amount: AmountE4::whole(whole),
        description: "Synthetic purchase".into(),
        ..ImportedOperation::default()
    }
}

#[test]
fn changedAmountsAreAvailableForThePreview() {
    let manual = StatementManualEntry::new("sample", day(), AmountE4::whole(-12_000));
    let change = StatementAmountChange::new(&manual, &bank(-12_040)).unwrap();
    assert_eq!(change.before, AmountE4::whole(12_000));
    assert_eq!(change.after, AmountE4::whole(12_040));
}

#[test]
fn equalAmountsNeedNoChangeLabel() {
    let manual = StatementManualEntry::new("sample", day(), AmountE4::whole(-250));
    assert_eq!(StatementAmountChange::new(&manual, &bank(-250)), None);
}
