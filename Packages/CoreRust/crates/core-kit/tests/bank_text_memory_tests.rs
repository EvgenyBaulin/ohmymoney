//! Port of BankTextMemoryTests.swift.
#![allow(non_snake_case)]

use core_kit::learning::bank_text_memory::{BankTextFill, BankTextMemory, BankTextScope};
use core_kit::model::{ForWhom, Transaction, TransactionEntry, TransactionKind, TransactionPart};
use core_kit::{AmountE4, CurrencyCode, Instant, Uuid};

struct Fixture {
    account: Uuid,
    bank: Uuid,
    place: Uuid,
}

impl Fixture {
    fn new() -> Self {
        Fixture { account: Uuid::new_v4(), bank: Uuid::new_v4(), place: Uuid::new_v4() }
    }

    fn scope(&self) -> BankTextScope {
        BankTextScope { account_id: self.account, bank_id: Some(self.bank) }
    }
}

fn note(text: &str) -> BankTextFill {
    BankTextFill::new(None, Some(text), None, None, None)
}

#[test]
fn textKeyFoldsCaseYoAndPunctuation() {
    assert_eq!(BankTextMemory::text_key("SAMPLE CAFE"), BankTextMemory::text_key("Sample-Cafe"));
    assert_eq!(BankTextMemory::text_key("Пятёрочка"), BankTextMemory::text_key("ПЯТЕРОЧКА"));
    assert_eq!(BankTextMemory::text_key(" — "), None);
}

#[test]
fn storedFormRoundTripsAndIsStable() {
    let f = Fixture::new();
    let mut memory = BankTextMemory::default();
    memory.learn(
        &f.scope(),
        TransactionKind::Expense,
        "SAMPLE CAFE",
        &BankTextFill::new(Some(f.place), Some("Кофе"), None, Some(ForWhom::Partner), None),
        Some(Uuid::new_v4()),
    );
    let text = memory.encoded().unwrap();
    assert_eq!(Some(text.clone()), BankTextMemory::decoded(Some(&text)).encoded());
    assert_eq!(BankTextMemory::decoded(Some(&text)), memory);
    assert!(text.contains("samplecafe"));
    assert!(!text.contains("SAMPLE CAFE"));
    assert!(BankTextMemory::decoded(None).is_empty());
    assert!(BankTextMemory::decoded(Some("not json")).is_empty());
    // A later build's memory is left alone rather than misread.
    let later = text.replace(r#""version":1"#, r#""version":99"#);
    assert!(BankTextMemory::decoded(Some(&later)).is_empty());
}

#[test]
fn emptyFillOrTextTeachesNothing() {
    let f = Fixture::new();
    let mut memory = BankTextMemory::default();
    assert!(!memory.learn(&f.scope(), TransactionKind::Expense, "CAFE", &BankTextFill::default(), None));
    let me = BankTextFill::new(None, None, None, Some(ForWhom::Me), None);
    assert!(!memory.learn(&f.scope(), TransactionKind::Expense, "CAFE", &me, None));
    assert!(!memory.learn(&f.scope(), TransactionKind::Expense, "***", &note("x"), None));
    assert!(!memory.learn(&f.scope(), TransactionKind::Expense, "CAFE", &note("  "), None));
    assert!(memory.is_empty());
}

#[test]
fn latestWordWinsAndTheSameWordChangesNothing() {
    let f = Fixture::new();
    let mut memory = BankTextMemory::default();
    assert!(memory.learn(&f.scope(), TransactionKind::Expense, "CAFE", &note("Кофе"), None));
    assert!(!memory.learn(&f.scope(), TransactionKind::Expense, "CAFE", &note("Кофе"), None));
    assert!(memory.learn(&f.scope(), TransactionKind::Expense, "CAFE", &note("Обед"), None));
    assert_eq!(memory.fill(&f.scope(), TransactionKind::Expense, "cafe").and_then(|f| f.note).as_deref(), Some("Обед"));
}

#[test]
fn filledThroughAnotherAccountOfTheBankIsCopiedSoAnEditStaysLocal() {
    let f = Fixture::new();
    let mut memory = BankTextMemory::default();
    memory.learn(&f.scope(), TransactionKind::Expense, "CAFE", &note("Кофе"), None);
    let sibling = BankTextScope { account_id: Uuid::new_v4(), bank_id: Some(f.bank) };
    let operation = Uuid::new_v4();
    assert!(memory.filled(operation, &sibling, TransactionKind::Expense, "CAFE"));
    assert!(memory.relearn(operation, &note("Обед")));
    let noted = |memory: &BankTextMemory, scope: &BankTextScope| {
        memory.fill(scope, TransactionKind::Expense, "CAFE").and_then(|f| f.note)
    };
    assert_eq!(noted(&memory, &sibling).as_deref(), Some("Обед"));
    assert_eq!(noted(&memory, &f.scope()).as_deref(), Some("Кофе"));
    // Nothing learned: nothing filled, nothing remembered.
    assert!(!memory.filled(Uuid::new_v4(), &f.scope(), TransactionKind::Expense, "SHOP"));
}

#[test]
fn splitOperationTeachesOnlyItsPlaceAndWords() {
    let f = Fixture::new();
    let id = Uuid::new_v4();
    let transaction = Transaction {
        id,
        note: Some("Ужин".into()),
        place_id: Some(f.place),
        created_at: Instant::from_seconds(0),
        updated_at: Instant::from_seconds(0),
        ..Transaction::new(
            TransactionKind::Expense,
            Instant::from_seconds(0),
            CurrencyCode::rub(),
            AmountE4::whole(300),
        )
    };
    let parts = vec![
        TransactionPart { category_id: Some(Uuid::new_v4()), ..TransactionPart::new(id, AmountE4::whole(100)) },
        TransactionPart {
            category_id: Some(Uuid::new_v4()),
            for_whom: ForWhom::Partner,
            ..TransactionPart::new(id, AmountE4::whole(200))
        },
    ];
    let fill = BankTextFill::from_entry(&TransactionEntry { transaction, parts });
    assert!(fill.place_id == Some(f.place) && fill.note.as_deref() == Some("Ужин"));
    assert!(fill.category_id.is_none() && fill.for_whom.is_none());
}

#[test]
fn capacityKeepsTheLatestPairsAndForgetsTheirOperations() {
    let f = Fixture::new();
    let mut memory = BankTextMemory::default();
    let first = Uuid::new_v4();
    memory.learn(&f.scope(), TransactionKind::Expense, "SHOP0", &note("n"), Some(first));
    for index in 1..=BankTextMemory::CAPACITY {
        memory.learn(&f.scope(), TransactionKind::Expense, &format!("SHOP{index}"), &note("n"), None);
    }
    assert_eq!(memory.items.len(), BankTextMemory::CAPACITY);
    assert_eq!(memory.fill(&f.scope(), TransactionKind::Expense, "SHOP0"), None);
    assert!(!memory.remembers(first));
    assert_eq!(memory.operations.get(&first.uuid_string()), None);
}
