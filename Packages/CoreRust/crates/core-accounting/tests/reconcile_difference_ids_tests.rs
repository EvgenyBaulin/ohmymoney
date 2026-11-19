//! Port of CoreAccountingTests/ReconcileDifferenceIdsTests.swift: the ids of a count's difference
//! operation.
#![allow(non_snake_case)]

use std::collections::HashSet;

use core_accounting::accounts::reconcile_difference_ids::ReconcileDifferenceIds;
use core_accounting::cards::cards_migration::CardsMigration;
use core_kit::Uuid;

#[test]
fn theVectors() {
    let count = Uuid::parse("11111111-2222-3333-4444-555555555555").unwrap();
    assert_eq!(
        ReconcileDifferenceIds::operation(count).to_string().to_uppercase(),
        "6374727E-4C41-5A5F-2120-3C33333A2574"
    );
    assert_eq!(ReconcileDifferenceIds::part(count).to_string().to_uppercase(), "6374727E-4C41-5A5F-2120-3C3333252721");
    assert_eq!(ReconcileDifferenceIds::OPERATION_MASK, b"reconcilediffop!");
    assert_eq!(ReconcileDifferenceIds::PART_MASK, b"reconcilediffprt");
}

#[test]
fn theSameCountAlwaysGivesTheSameIds() {
    let count = Uuid::new_v4();
    assert_eq!(ReconcileDifferenceIds::operation(count), ReconcileDifferenceIds::operation(count));
    assert_eq!(ReconcileDifferenceIds::part(count), ReconcileDifferenceIds::part(count));
}

#[test]
fn fiveHundredRandomCounts() {
    let mut operations = HashSet::new();
    let mut parts = HashSet::new();
    for _ in 0..500 {
        let count = Uuid::new_v4();
        let operation = ReconcileDifferenceIds::operation(count);
        let part = ReconcileDifferenceIds::part(count);
        assert_ne!(operation, count);
        assert_ne!(part, count);
        assert_ne!(operation, part);
        assert_ne!(operation, CardsMigration::card_id(count));
        assert_ne!(part, CardsMigration::card_id(count));
        assert_eq!(ReconcileDifferenceIds::operation(operation), count);
        assert_eq!(ReconcileDifferenceIds::part(part), count);
        operations.insert(operation);
        parts.insert(part);
    }
    assert_eq!(operations.len(), 500);
    assert_eq!(parts.len(), 500);
    assert!(operations.is_disjoint(&parts));
}
