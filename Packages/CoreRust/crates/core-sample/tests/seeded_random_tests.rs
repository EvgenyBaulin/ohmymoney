//! Port of CoreSampleTests/SeededRandomTests.swift: SeededRandom is a deterministic,
//! cross-platform source of randomness.
#![allow(non_snake_case)]

use core_kit::AmountE4;
use core_sample::SeededRandom;

#[test]
fn sameSeedProducesTheSameSequence() {
    let mut a = SeededRandom::new(42);
    let mut b = SeededRandom::new(42);
    let first: Vec<u64> = (0..50).map(|_| a.next()).collect();
    let second: Vec<u64> = (0..50).map(|_| b.next()).collect();
    assert_eq!(first, second);
}

#[test]
fn differentSeedsProduceDifferentSequences() {
    let mut a = SeededRandom::new(1);
    let mut b = SeededRandom::new(2);
    let first: Vec<u64> = (0..20).map(|_| a.next()).collect();
    let second: Vec<u64> = (0..20).map(|_| b.next()).collect();
    assert_ne!(first, second);
}

#[test]
fn intStaysWithinTheClosedRange() {
    let mut rng = SeededRandom::new(7);
    for _ in 0..500 {
        assert!((3..=9).contains(&rng.int(3, 9)));
    }
}

#[test]
fn intStaysWithinTheHalfOpenRange() {
    let mut rng = SeededRandom::new(8);
    for _ in 0..500 {
        assert!((0..5).contains(&rng.int_below(0, 5)));
    }
}

#[test]
fn choiceOnlyReturnsProvidedElements() {
    let mut rng = SeededRandom::new(9);
    let items = ["a", "b", "c"];
    for _ in 0..200 {
        assert!(items.contains(&rng.choice(&items)));
    }
}

#[test]
fn weightedChoiceNeverPicksAZeroWeightItem() {
    let mut rng = SeededRandom::new(10);
    let items = [("never", 0), ("always", 1)];
    for _ in 0..200 {
        assert_eq!(rng.weighted_choice(&items), "always");
    }
}

#[test]
fn amountStaysWithinTheSpread() {
    let mut rng = SeededRandom::new(11);
    let center = AmountE4::whole(100);
    let spread = AmountE4::whole(20);
    for _ in 0..500 {
        let value = rng.amount(center, spread);
        assert!(value.raw >= center.raw - spread.raw);
        assert!(value.raw <= center.raw + spread.raw);
    }
}

#[test]
fn chanceRespectsTheZeroAndOneEdges() {
    let mut rng = SeededRandom::new(12);
    for _ in 0..50 {
        assert!(!rng.chance(0, 10));
        assert!(rng.chance(10, 10));
    }
}

#[test]
fn uuidsAreReproducibleAndDiffer() {
    let mut a = SeededRandom::new(55);
    let mut b = SeededRandom::new(55);
    assert_eq!(a.next_uuid(), b.next_uuid());
    let mut rng = SeededRandom::new(56);
    let first = rng.next_uuid();
    let second = rng.next_uuid();
    assert_ne!(first, second);
}
