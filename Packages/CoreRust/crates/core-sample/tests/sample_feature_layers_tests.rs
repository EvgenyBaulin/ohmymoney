//! Port of CoreSampleTests/SampleFeatureLayersTests.swift: the layers after the accounts — cards
//! and cashback, planning, references, a later count —, their own sequence of draws, pinned, and
//! the history and the accounts under them left exactly as they drew.
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeSet, HashSet};

use common::{FEATURE_SEED, every_feature, history, moscow, through_the_counts};
use core_accounting::cards::cards_migration::CardsMigration;
use core_kit::model::PaymentMethodKind;
use core_kit::{DateOnly, Uuid};
use core_sample::{SampleDataGenerator, SampleDataSet};

/// The layers through the later count; the ones after it pin their own draws.
#[test]
fn theLayersDrawTheSameSequence() {
    let accounts = history(FEATURE_SEED, "en").with_accounts(FEATURE_SEED, &moscow(), "en", None);
    let set = through_the_counts("en", false);
    assert_eq!(set.entries.len() - accounts.entries.len(), 9, "the number of added operations");
    assert_eq!(
        common::layers_digest(&set, &accounts),
        "514ead3a369a14c2db621607d44a0eec8eab9ae3a7681c6670d8d90443a7740b",
        "the layers after the accounts drew a different sequence"
    );
}

/// Every layer draws from streams of its own: the history keeps the digest the generator pins,
/// and the accounts under the layers keep theirs.
#[test]
fn theHistoryAndTheAccountsKeepTheirDraws() {
    let history = history(FEATURE_SEED, "en");
    let accounts = history.with_accounts(FEATURE_SEED, &moscow(), "en", None);
    let set = every_feature("en", None, false);

    let history_ids: HashSet<Uuid> = history.entries.iter().map(|e| e.transaction.id).collect();
    let mut kept = history.clone();
    kept.entries = set.entries.iter().filter(|e| history_ids.contains(&e.transaction.id)).cloned().collect();
    assert_eq!(kept.entries.len(), history.entries.len());
    assert_eq!(common::sequence_digest(&kept), common::sequence_digest(&history));

    let account_ids: HashSet<Uuid> = accounts.entries.iter().map(|e| e.transaction.id).collect();
    let mut stripped = accounts.clone();
    stripped.entries = set
        .entries
        .iter()
        .filter(|e| account_ids.contains(&e.transaction.id))
        .map(|entry| {
            let mut entry = entry.clone();
            entry.transaction.card_id = None;
            entry.transaction.cashback = None;
            entry
        })
        .collect();
    assert_eq!(stripped.entries, accounts.entries);
    let transfer_ids: HashSet<Uuid> = accounts.transfers.iter().map(|t| t.id).collect();
    stripped.transfers = set.transfers.iter().filter(|t| transfer_ids.contains(&t.id)).cloned().collect();
    stripped.reconciled_balances = set.reconciled_balances[..accounts.reconciled_balances.len()].to_vec();
    assert_eq!(common::accounts_digest(&stripped, &history), common::accounts_digest(&accounts, &history));
    assert_eq!(set.reconciliations[..accounts.reconciliations.len()], accounts.reconciliations[..]);
    // The capital layer marks the essential spending; nothing else of a category changes.
    let unmarked: Vec<_> = set
        .categories
        .iter()
        .map(|c| {
            let mut c = c.clone();
            c.essential = None;
            c
        })
        .collect();
    assert_eq!(unmarked[..accounts.categories.len()], accounts.categories[..]);
    assert_eq!(set.places[..accounts.places.len()], accounts.places[..]);
    // The credit layer gives the main account its main card; nothing else of an account changes.
    let without_main_cards: Vec<_> = set
        .payment_methods
        .iter()
        .map(|a| {
            let mut a = a.clone();
            a.main_card_id = None;
            a
        })
        .collect();
    assert_eq!(without_main_cards[..accounts.payment_methods.len()], accounts.payment_methods[..]);
}

/// Every live account of the kind «card» has a card named like it, with the id the update of the
/// database gives it; the main account has a second one.
#[test]
fn everyLiveCardAccountHasACard() {
    let set = every_feature("en", None, false);
    for account in set.payment_methods.iter().filter(|a| a.kind == PaymentMethodKind::Card && !a.archived) {
        let card = set.cards.iter().find(|c| c.id == CardsMigration::card_id(account.id)).expect("a card");
        assert_eq!(card.account_id, account.id);
        assert_eq!(card.name, account.name);
    }
    let main = set.payment_methods.iter().find(|m| m.is_default).expect("a main account");
    assert!(set.cards.iter().filter(|c| c.account_id == main.id).any(|c| c.name == "Virtual"));
    assert!(!set.cards.iter().any(|card| {
        set.payment_methods.iter().find(|m| m.id == card.account_id).map(|m| m.kind) == Some(PaymentMethodKind::Cash)
    }));
    let russian = every_feature("ru", None, false);
    assert!(russian.cards.iter().any(|c| c.name == "Виртуальная"));
}

/// About a third of the main account's own purchases name one of its cards.
#[test]
fn aThirdOfTheMainAccountsPurchasesNameACard() {
    let set = every_feature("en", None, false);
    let main = set.payment_methods.iter().find(|m| m.is_default).expect("a main account");
    let purchases: Vec<_> = set.entries.iter().filter(|e| SampleDataSet::names_a_card(e, main.id)).collect();
    let named: Vec<_> = purchases.iter().filter(|e| e.transaction.card_id.is_some()).collect();
    assert!(purchases.len() > 100);
    assert!(named.len() * 100 > purchases.len() * 20, "{} of {}", named.len(), purchases.len());
    assert!(named.len() * 100 < purchases.len() * 45, "{} of {}", named.len(), purchases.len());
    let cards: BTreeSet<Uuid> = set.cards.iter().filter(|c| c.account_id == main.id).map(|c| c.id).collect();
    assert!(named.iter().all(|e| e.transaction.card_id.is_some_and(|c| cards.contains(&c))));
    let used: BTreeSet<Uuid> = named.iter().filter_map(|e| e.transaction.card_id).collect();
    assert_eq!(used, cards, "both cards are used");
}

/// Applied again, the layers change nothing; the same seed gives the same set.
#[test]
fn theLayersAreAppliedOnce() {
    let first = every_feature("en", None, false);
    let again = first.with_every_feature(FEATURE_SEED, &moscow(), "en", None, false);
    assert_eq!(again.entries, first.entries);
    assert_eq!(again.cards, first.cards);
    assert_eq!(again.reconciled_balances, first.reconciled_balances);
    assert_eq!(again.planning(), first.planning());
    let second = every_feature("en", None, false);
    assert_eq!(second.entries, first.entries);
    assert_eq!(second.account_expectations, first.account_expectations);
    assert_eq!(second.expectations, first.expectations);
}

/// The demo adds one payment due before the last day and not paid, and nothing else.
#[test]
fn theDemoAddsOnlyAnOverdueDue() {
    let sample = every_feature("en", None, false);
    let demo = every_feature("en", None, true);
    assert_eq!(demo.entries, sample.entries);
    assert_eq!(demo.reconciled_balances, sample.reconciled_balances);
    let sample_scheduled = sample.planning().scheduled;
    let added: Vec<_> = demo.planning().scheduled.into_iter().filter(|p| !sample_scheduled.contains(p)).collect();
    assert_eq!(added.len(), 1);
    assert_eq!(added.first().and_then(|p| p.next_date).map(|d| d < demo.last_day), Some(true));
    assert!(!sample_scheduled.iter().any(|p| p.next_date.unwrap_or(demo.last_day) < demo.last_day));
}

/// A set made during its last day holds nothing later than that moment: not an operation, not the
/// moment one was written, not a transfer or a count.
#[test]
fn nothingComesAfterTheMomentTheSetIsMade() {
    let day = common::ending_on();
    for hours in [1, 9, 20] {
        let now = moscow().start_of_day(day).adding_seconds(hours * 3_600);
        let set = history(FEATURE_SEED, "en").with_every_feature(FEATURE_SEED, &moscow(), "en", Some(now), false);
        assert!(!set.entries.iter().any(|e| e.transaction.occurred_at > now), "{hours}h");
        assert!(!set.entries.iter().any(|e| e.transaction.created_at > now), "{hours}h");
        assert!(!set.transfers.iter().any(|t| t.occurred_at > now), "{hours}h");
        assert!(!set.reconciliations.iter().any(|r| r.reconciled_at.unwrap_or(now) > now), "{hours}h");
    }
}

/// A history of one day has no count to follow and no room for the layers' operations: it gets
/// its cards and the planning that needs no history, and nothing after the moment it is made.
#[test]
fn aShortHistoryGetsWhatFits() {
    let day = DateOnly::new(2026, 9, 1);
    let now = moscow().start_of_day(day).adding_seconds(10 * 3_600);
    let history = SampleDataGenerator::new(3).generate(1, day, Some(now), &moscow(), "en", 1);
    let accounts = history.with_accounts(3, &moscow(), "en", Some(now));
    let set = history.with_every_feature(3, &moscow(), "en", Some(now), false);
    assert!(!set.cards.is_empty());
    assert_eq!(set.reconciliations, accounts.reconciliations);
    assert_eq!(set.payment_methods, accounts.payment_methods);
    assert!(!set.entries.iter().any(|e| e.transaction.occurred_at > now));
}
