//! Port of EntryFieldOrderTests.swift.
#![allow(non_snake_case)]

use std::collections::BTreeSet;

use core_kit::model::{EntryField, EntryFieldOrder};

use EntryField::*;

fn indexes(values: &[usize]) -> BTreeSet<usize> {
    values.iter().copied().collect()
}

fn set(fields: &[EntryField]) -> BTreeSet<&'static str> {
    fields.iter().map(|f| f.raw_value()).collect()
}

#[test]
fn standardIsTheOrderOfOneOne() {
    let expected = vec![
        Amount,
        Category,
        Quality,
        ForWhom,
        Place,
        Event,
        Account,
        Cashback,
        Goal,
        Debt,
        Note,
        Date,
        IncomeMonth,
        Currency,
    ];
    assert_eq!(EntryFieldOrder::standard(), expected);
    assert_eq!(EntryField::ALL.to_vec(), expected);
    assert_eq!(
        EntryField::ALL.iter().map(|f| f.raw_value()).collect::<Vec<_>>(),
        [
            "amount",
            "category",
            "quality",
            "forWhom",
            "place",
            "event",
            "account",
            "cashback",
            "goal",
            "debt",
            "note",
            "date",
            "incomeMonth",
            "currency",
        ]
    );
}

#[test]
fn encodeDecodeRoundTrip() {
    let mut reversed = EntryFieldOrder::standard();
    reversed.reverse();
    assert_eq!(EntryFieldOrder::decode(Some(&EntryFieldOrder::encode(&reversed))), reversed);
    let standard = EntryFieldOrder::standard();
    assert_eq!(EntryFieldOrder::decode(Some(&EntryFieldOrder::encode(&standard))), standard);
    assert_eq!(
        EntryFieldOrder::encode(&standard),
        "amount,category,quality,forWhom,place,event,account,cashback,goal,debt,note,date,incomeMonth,currency"
    );
}

#[test]
fn unknownAndRepeatedTokensAreDropped() {
    let order = EntryFieldOrder::decode(Some("note,bogus,amount,note,,category, amount"));
    assert_eq!(order[..1], [Note]);
    assert_eq!(order.len(), EntryField::ALL.len());
    assert_eq!(set(&order), set(EntryField::ALL));
    let position = |field| order.iter().position(|f| *f == field).unwrap();
    assert_eq!(position(Note), 0);
    assert!(position(Amount) < position(Category));
}

#[test]
fn missingFieldsLandAfterTheirStandardNeighbour() {
    assert_eq!(
        EntryFieldOrder::decode(Some("note,amount,foo,category,amount")),
        vec![
            Note,
            Date,
            IncomeMonth,
            Currency,
            Amount,
            Category,
            Quality,
            ForWhom,
            Place,
            Event,
            Account,
            Cashback,
            Goal,
            Debt
        ]
    );
    // A field with no standard neighbour before it present goes first.
    assert_eq!(
        EntryFieldOrder::sanitized(&[Currency, Category]),
        vec![
            Amount,
            Currency,
            Category,
            Quality,
            ForWhom,
            Place,
            Event,
            Account,
            Cashback,
            Goal,
            Debt,
            Note,
            Date,
            IncomeMonth
        ]
    );
}

#[test]
fn emptyOrGarbageIsStandard() {
    for stored in [None, Some(""), Some("foo,bar"), Some(",,,"), Some("AMOUNT,Category")] {
        assert_eq!(EntryFieldOrder::decode(stored), EntryFieldOrder::standard(), "{stored:?}");
    }
}

#[test]
fn movingFollowsOnMove() {
    let standard = EntryFieldOrder::standard();
    let note_first = EntryFieldOrder::moving(&standard, &indexes(&[10]), 0);
    assert_eq!(note_first.first(), Some(&Note));
    assert_eq!(note_first[1..].to_vec(), standard.iter().copied().filter(|f| *f != Note).collect::<Vec<_>>());

    let amount_last = EntryFieldOrder::moving(&standard, &indexes(&[0]), 14);
    assert_eq!(amount_last.last(), Some(&Amount));
    assert_eq!(amount_last[..amount_last.len() - 1], standard[1..]);

    assert_eq!(EntryFieldOrder::moving(&standard, &indexes(&[3]), 3), standard);
    assert_eq!(EntryFieldOrder::moving(&standard, &indexes(&[3]), 4), standard);

    let two = EntryFieldOrder::moving(&standard, &indexes(&[0, 1]), 3);
    assert_eq!(two[..3], [Quality, Amount, Category]);

    // An index out of the list moves nothing and loses nothing.
    assert_eq!(EntryFieldOrder::moving(&standard, &indexes(&[40]), 0), standard);
    assert_eq!(set(&EntryFieldOrder::moving(&standard, &indexes(&[2]), 99)).len(), 14);
}

#[test]
fn isStandardAfterReset() {
    assert!(EntryFieldOrder::is_standard(&EntryFieldOrder::standard()));
    let moved = EntryFieldOrder::moving(&EntryFieldOrder::standard(), &indexes(&[10]), 0);
    assert!(!EntryFieldOrder::is_standard(&moved));
    assert!(EntryFieldOrder::is_standard(&EntryFieldOrder::decode(None)));
    assert!(!EntryFieldOrder::is_standard(&[Amount]));
}

#[test]
fn theEditorHasTheDesignsOrderUntilTheOwnerChoosesOne() {
    assert_eq!(EntryFieldOrder::EDITOR.last(), Some(&Note));
    assert_eq!(set(&EntryFieldOrder::EDITOR), set(EntryField::ALL));
    assert_eq!(EntryFieldOrder::EDITOR.len(), EntryField::ALL.len());
    assert_eq!(EntryFieldOrder::for_editor(&EntryFieldOrder::standard()), EntryFieldOrder::EDITOR.to_vec());
    let chosen = EntryFieldOrder::moving(&EntryFieldOrder::standard(), &indexes(&[3]), 0);
    assert_eq!(EntryFieldOrder::for_editor(&chosen), chosen);
}
