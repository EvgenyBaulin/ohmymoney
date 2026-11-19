//! Port of CoreAccountingTests/LiveCountsTests.swift: live counts.
#![allow(non_snake_case)]

mod common;

use common::count_book::{Count, CountBook, live_counts_tree};
use common::*;
use core_accounting::accounts::live_counts::{
    CountSettlement, CountState, LiveCounts, OperationChange, ReconcileCategories,
};
use core_accounting::accounts::reconcile_difference_ids::ReconcileDifferenceIds;
use core_kit::model::{
    BalanceKey, PaymentMethod, Quality, QualitySource, Reconciliation, ReconciliationKind, ReconciliationOrigin,
    Transaction, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CurrencyCode, Decimal, Instant, Uuid};

fn reconcile() -> ReconcileCategories {
    ReconcileCategories { expense: id(900), income: id(901) }
}
fn groceries() -> Uuid {
    id(110)
}
fn salary() -> Uuid {
    id(119)
}
fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}
fn card_key() -> BalanceKey {
    BalanceKey::new(id(1), CurrencyCode::rub())
}
fn kaspi_key() -> BalanceKey {
    BalanceKey::new(id(3), kzt())
}
fn at(iso: &str, hour: i64) -> Instant {
    moment(iso).adding_seconds(hour * 3600)
}
fn noon(iso: &str) -> Instant {
    at(iso, 12)
}
fn dec(text: &str) -> Decimal {
    core_kit::kit::decimal_math::decimal_from_plain(text).unwrap()
}

fn book() -> CountBook {
    let card = PaymentMethod {
        id: id(1),
        name: "Card".into(),
        currency: Some(CurrencyCode::rub()),
        is_default: true,
        ..Default::default()
    };
    let kaspi = PaymentMethod { id: id(3), name: "Kaspi".into(), currency: Some(kzt()), ..Default::default() };
    CountBook::new(vec![card, kaspi], live_counts_tree(), reconcile())
}

fn op(number: u64, amount: i64, kind: TransactionKind, iso: &str, key: Option<BalanceKey>) -> TransactionEntry {
    let key = key.unwrap_or_else(card_key);
    let transaction = Transaction {
        id: id(number),
        payment_method_id: Some(key.account_id),
        ..Transaction::new(kind, noon(iso), key.currency.clone(), money(amount))
    };
    TransactionEntry {
        transaction,
        parts: vec![TransactionPart {
            id: id(number * 10 + 7),
            category_id: Some(if kind == TransactionKind::Expense { groceries() } else { salary() }),
            ..TransactionPart::new(id(number), money(amount))
        }],
    }
}

fn expense(number: u64, amount: i64, iso: &str) -> TransactionEntry {
    op(number, amount, TransactionKind::Expense, iso, None)
}

fn income(number: u64, amount: i64, iso: &str) -> TransactionEntry {
    op(number, amount, TransactionKind::Income, iso, None)
}

fn the_owners_september(records: bool) -> (CountBook, Uuid) {
    let mut book = book();
    book.add_count(10, at("2026-09-01", 9), &[(card_key(), money(50_000))]);
    book.entries.extend([income(1, 100_000, "2026-09-03"), expense(2, 12_000, "2026-09-05")]);
    let later = book.add_count_with(
        11,
        at("2026-09-20", 10),
        Count { records, ..Count::default() },
        &[(card_key(), money(130_000))],
    );
    (book, later[0])
}

fn diff_id(count: Uuid) -> Uuid {
    ReconcileDifferenceIds::operation(count)
}

#[test]
fn aFirstCountIsNeverCompared() {
    let mut book = book();
    let first = book.add_count(10, at("2026-09-26", 12), &[(card_key(), money(50_000))]);
    book.entries.extend([
        income(1, 100_000, "2026-09-05"),
        expense(2, 60_000, "2026-09-10"),
        expense(3, 4_000, "2026-09-20"),
    ]);
    book.settle();
    assert_eq!(book.count(first[0]).unwrap().expected_e4, None);
    assert_eq!(book.engine().expected(first[0]), None);
    assert!(!book.live_ids().contains(&first[0]));
    assert_eq!(book.engine().get(&card_key()).and_then(|b| b.amount_e4()), Some(money(50_000)));
    assert!(book.entries.iter().all(|e| e.transaction.external_id.is_none()));
}

#[test]
fn theCountRecordsItsDifferenceOnce() {
    let (book, later) = the_owners_september(true);
    let count = book.count(later).unwrap();
    assert_eq!(count.expected_e4, Some(money(138_000)));
    assert_eq!(count.difference_e4, Some(money(-8_000)));
    let difference = book.operation(later).unwrap();
    assert_eq!(difference.id(), diff_id(later));
    assert_eq!(difference.parts.iter().map(|p| p.id).collect::<Vec<_>>(), vec![ReconcileDifferenceIds::part(later)]);
    assert_eq!(difference.transaction.kind, TransactionKind::Expense);
    assert_eq!(difference.transaction.amount_e4, money(8_000));
    assert_eq!(difference.parts[0].category_id, Some(reconcile().expense));
    assert_eq!(count.transaction_id, Some(difference.id()));
}

#[test]
fn aBackdatedExpenseGrowsTheMissingDifference() {
    let (mut book, later) = the_owners_september(true);
    book.entries.push(expense(3, 3_000, "2026-09-10"));
    book.settle();
    let count = book.count(later).unwrap();
    assert_eq!(count.expected_e4, Some(money(135_000)));
    assert_eq!(count.difference_e4, Some(money(-5_000)));
    let difference = book.operation(later).unwrap();
    assert_eq!(difference.id(), diff_id(later));
    assert_eq!(difference.transaction.amount_e4, money(5_000));
    assert_eq!(difference.transaction.amount_rub_e4, money(5_000));
    assert_eq!(difference.parts[0].amount_e4, money(5_000));
}

#[test]
fn atZeroTheOperationIsPurged() {
    let (mut book, later) = the_owners_september(true);
    book.entries.extend([expense(3, 3_000, "2026-09-10"), expense(4, 5_000, "2026-09-12")]);
    let results = book.settle();
    assert!(results.iter().any(|r| r.operation == OperationChange::Purge(diff_id(later))));
    let count = book.count(later).unwrap();
    assert_eq!(count.difference_e4, Some(AmountE4::ZERO));
    assert_eq!(count.transaction_id, None);
    assert_eq!(count.records_difference, Some(true));
    assert!(book.operation(later).is_none());
}

#[test]
fn aSignChangeWritesTheIncomeTwin() {
    let (mut book, later) = the_owners_september(true);
    book.entries.extend([
        expense(3, 3_000, "2026-09-10"),
        expense(4, 5_000, "2026-09-12"),
        expense(5, 1_500, "2026-09-15"),
    ]);
    book.settle();
    let found = book.operation(later).unwrap();
    assert_eq!(found.transaction.kind, TransactionKind::Income);
    assert_eq!(found.transaction.amount_e4, money(1_500));
    assert_eq!(found.parts[0].category_id, Some(reconcile().income));
    assert_eq!(found.parts[0].quality, None);
    assert_eq!(book.count(later).unwrap().difference_e4, Some(money(1_500)));
}

#[test]
fn aSignChangeOfALiveOperationSwitchesItInPlace() {
    let (mut book, later) = the_owners_september(true);
    book.entries.push(income(3, 9_500, "2026-09-10"));
    book.settle();
    let switched = book.operation(later).unwrap();
    assert_eq!(switched.id(), diff_id(later));
    assert_eq!(switched.parts[0].id, ReconcileDifferenceIds::part(later));
    assert_eq!(switched.transaction.kind, TransactionKind::Expense);
    assert_eq!(switched.transaction.amount_e4, money(17_500));
    book.entries.push(expense(4, 20_000, "2026-09-11"));
    book.settle();
    let found = book.operation(later).unwrap();
    assert_eq!(found.id(), switched.id());
    assert_eq!(found.transaction.kind, TransactionKind::Income);
    assert_eq!(found.transaction.amount_e4, money(2_500));
    assert_eq!(found.parts[0].category_id, Some(reconcile().income));
    assert_eq!(found.parts[0].quality, None);
    assert_eq!(found.parts[0].quality_source, None);
}

#[test]
fn aRewriteKeepsTheOwnersCategoryNoteAndPartId() {
    let (mut book, later) = the_owners_september(true);
    let index = book.entries.iter().position(|e| e.id() == diff_id(later)).unwrap();
    book.entries[index].transaction.note = Some("cash I lost".into());
    book.entries[index].parts[0].category_id = Some(groceries());
    book.entries[index].parts[0].quality = Some(Quality::Bad);
    book.entries[index].parts[0].quality_source = Some(QualitySource::Manual);
    let owners = book.entries[index].clone();
    book.entries.push(expense(3, 3_000, "2026-09-10"));
    book.settle_at(noon("2026-09-22"));
    let rewritten = book.operation(later).unwrap();
    assert_eq!(rewritten.transaction.amount_e4, money(5_000));
    assert_eq!(rewritten.transaction.note.as_deref(), Some("cash I lost"));
    assert_eq!(rewritten.parts[0].id, owners.parts[0].id);
    assert_eq!(rewritten.parts[0].category_id, Some(groceries()));
    assert_eq!(rewritten.parts[0].quality, Some(Quality::Bad));
    assert_eq!(rewritten.parts[0].quality_source, Some(QualitySource::Manual));
    assert_eq!(rewritten.transaction.updated_at, noon("2026-09-22"));
    assert_eq!(rewritten.transaction.created_at, owners.transaction.created_at);
}

#[test]
fn aPurgedDifferenceComesBackFromItsTemplate() {
    let (book, later) = the_owners_september(true);
    let mut owners = book.operation(later).unwrap();
    owners.transaction.note = Some("for mum".into());
    owners.transaction.updated_at = noon("2026-09-21");
    owners.parts[0].category_id = Some(groceries());
    owners.parts[0].quality = Some(Quality::Bad);
    owners.parts[0].quality_source = Some(QualitySource::Manual);
    let mut count = book.count(later).unwrap();
    count.transaction_id = None;
    count.difference_e4 = Some(AmountE4::ZERO);
    count.expected_e4 = Some(money(130_000));
    let state = CountState::new(count, at("2026-09-20", 10), None);
    let now = noon("2026-09-23");
    let tree = live_counts_tree();
    let settled = |expected: i64, template: &TransactionEntry| -> CountSettlement {
        LiveCounts::settle(&state, money(expected), None, Some(reconcile()), &tree, now, Some(template))
    };
    let same = settled(138_000, &owners);
    assert_eq!(same.operation, OperationChange::Create(owners.clone()));
    assert_eq!(same.count.transaction_id, Some(owners.id()));
    assert_eq!(same.count.difference_e4, Some(money(-8_000)));
    let OperationChange::Create(resized) = settled(135_000, &owners).operation else {
        panic!("no operation for a smaller difference")
    };
    assert_eq!(resized.id(), owners.id());
    assert_eq!(
        resized.parts.iter().map(|p| p.id).collect::<Vec<_>>(),
        owners.parts.iter().map(|p| p.id).collect::<Vec<_>>()
    );
    assert_eq!(resized.transaction.amount_e4, money(5_000));
    assert_eq!(resized.transaction.note.as_deref(), Some("for mum"));
    assert_eq!(resized.parts[0].category_id, Some(groceries()));
    assert_eq!(resized.parts[0].quality, Some(Quality::Bad));
    assert_eq!(resized.transaction.created_at, owners.transaction.created_at);
    assert_eq!(resized.transaction.updated_at, now);
    let OperationChange::Create(found) = settled(125_000, &owners).operation else {
        panic!("no operation of the other sign")
    };
    assert_eq!(found.id(), owners.id());
    assert_eq!(found.transaction.kind, TransactionKind::Income);
    assert_eq!(found.transaction.amount_e4, money(5_000));
    assert_eq!(found.transaction.note.as_deref(), Some("for mum"));
    assert_eq!(found.parts[0].category_id, Some(reconcile().income));
    assert_eq!(found.parts[0].quality, None);
    let mut binned = owners.clone();
    binned.transaction.deleted_at = Some(noon("2026-09-21"));
    let OperationChange::Create(derived) = settled(138_000, &binned).operation else {
        panic!("no operation next to a binned template")
    };
    assert_eq!(derived.id(), diff_id(later));
    assert_eq!(derived.transaction.note, None);
    assert_eq!(derived.parts[0].category_id, Some(reconcile().expense));
}

#[test]
fn aForeignTemplateNeedsNoRate() {
    let mut book = book();
    book.rates.insert(kzt(), dec("0.19"));
    book.add_count(10, at("2026-09-01", 9), &[(kaspi_key(), money(200_000))]);
    let later = book.add_count(11, at("2026-09-20", 10), &[(kaspi_key(), money(198_000))]);
    let template = book.operation(later[0]).unwrap();
    let mut count = book.count(later[0]).unwrap();
    count.transaction_id = None;
    let result = LiveCounts::settle(
        &CountState::new(count, at("2026-09-20", 10), None),
        money(200_000),
        None,
        None,
        &live_counts_tree(),
        noon("2026-09-23"),
        Some(&template),
    );
    assert!(!result.waits_for_rate);
    assert!(!result.needs_categories);
    assert_eq!(result.operation, OperationChange::Create(template.clone()));
    assert_eq!(template.transaction.amount_rub_e4, money(380));
}

#[test]
fn anUnchangedDifferenceWritesNothing() {
    let (mut book, _) = the_owners_september(true);
    let before = book.entries.clone();
    let results = book.settle();
    assert!(results.iter().all(|r| !r.count_changed && r.operation == OperationChange::None));
    assert_eq!(book.entries, before);
}

#[test]
fn keepModeFollowsTheNumbersOnly() {
    let (mut book, later) = the_owners_september(false);
    assert!(book.operation(later).is_none());
    assert_eq!(book.count(later).unwrap().difference_e4, Some(money(-8_000)));
    book.entries.push(expense(3, 8_000, "2026-09-12"));
    book.settle();
    let count = book.count(later).unwrap();
    assert_eq!(count.difference_e4, Some(AmountE4::ZERO));
    assert_eq!(count.records_difference, Some(false));
    book.entries.push(expense(4, 1_000, "2026-09-13"));
    book.settle();
    assert_eq!(book.count(later).unwrap().difference_e4, Some(money(1_000)));
    assert!(book.operation(later).is_none());
}

#[test]
fn anOperationTheOwnerDeletedSwitchesToKeep() {
    let (mut book, later) = the_owners_september(true);
    let index = book.entries.iter().position(|e| e.id() == diff_id(later)).unwrap();
    book.entries[index].transaction.deleted_at = Some(noon("2026-09-21"));
    let results = book.settle();
    let count = book.count(later).unwrap();
    assert_eq!(count.records_difference, Some(false));
    assert_eq!(count.transaction_id, None);
    assert_eq!(count.difference_e4, Some(money(-8_000)));
    assert!(results.iter().any(|r| r.mode_changed));
    assert!(book.operation(later).unwrap().transaction.is_deleted());
}

#[test]
fn aRestoredOperationSwitchesBackToRecord() {
    let (mut book, later) = the_owners_september(true);
    let index = book.entries.iter().position(|e| e.id() == diff_id(later)).unwrap();
    book.entries[index].transaction.deleted_at = Some(noon("2026-09-21"));
    book.settle();
    book.entries[index].transaction.deleted_at = None;
    book.settle();
    let count = book.count(later).unwrap();
    assert_eq!(count.records_difference, Some(true));
    assert_eq!(count.transaction_id, Some(book.entries[index].id()));
}

#[test]
fn askingToRecordAgainWritesTheDifferenceOverTheBin() {
    let (mut book, later) = the_owners_september(true);
    let index = book.entries.iter().position(|e| e.id() == diff_id(later)).unwrap();
    book.entries[index].transaction.deleted_at = Some(noon("2026-09-21"));
    book.settle();
    assert_eq!(book.count(later).unwrap().records_difference, Some(false));
    let count_index = book.balances.iter().position(|b| b.id == later).unwrap();
    book.balances[count_index].records_difference = Some(true);
    book.balances[count_index].transaction_id = None;
    book.settle();
    let count = book.count(later).unwrap();
    assert_eq!(count.records_difference, Some(true));
    let operation = book.operation(later).unwrap();
    assert!(!operation.transaction.is_deleted());
    assert_eq!(operation.transaction.amount_e4, money(8_000));
    assert_eq!(count.transaction_id, Some(operation.id()));
    assert_eq!(book.entries.iter().filter(|e| e.id() == operation.id()).count(), 1);
}

#[test]
fn aForeignDifferenceKeepsItsOwnRate() {
    let mut book = book();
    book.rates.insert(kzt(), dec("0.19"));
    book.add_count(10, at("2026-09-01", 9), &[(kaspi_key(), money(200_000))]);
    book.entries.push(op(1, 50_000, TransactionKind::Expense, "2026-09-05", Some(kaspi_key())));
    let later = book.add_count(11, at("2026-09-20", 10), &[(kaspi_key(), money(148_000))]);
    let created = book.operation(later[0]).unwrap();
    assert_eq!(created.transaction.amount_e4, money(2_000));
    assert_eq!(created.transaction.amount_rub_e4, money(380));
    assert_eq!(created.transaction.rate, Some(dec("0.19")));
    book.rates.insert(kzt(), dec("0.25"));
    book.entries.push(op(2, 1_200, TransactionKind::Expense, "2026-09-12", Some(kaspi_key())));
    book.settle();
    let rewritten = book.operation(later[0]).unwrap();
    assert_eq!(rewritten.transaction.amount_e4, money(800));
    assert_eq!(rewritten.transaction.amount_rub_e4, money(152));
    assert_eq!(rewritten.parts[0].amount_rub_e4, money(152));
}

#[test]
fn aNewForeignDifferenceWithoutARateWaits() {
    let mut book = book();
    book.add_count(10, at("2026-09-01", 9), &[(kaspi_key(), money(200_000))]);
    let later = book.add_count(11, at("2026-09-20", 10), &[(kaspi_key(), money(198_000))]);
    let count = book.count(later[0]).unwrap();
    assert_eq!(count.difference_e4, Some(money(-2_000)));
    assert_eq!(count.transaction_id, None);
    assert!(book.operation(later[0]).is_none());
    let state = CountState::new(count, at("2026-09-20", 10), None);
    let waiting =
        LiveCounts::settle(&state, money(200_000), None, Some(reconcile()), &live_counts_tree(), Instant::now(), None);
    assert!(waiting.waits_for_rate);
    book.rates.insert(kzt(), dec("0.19"));
    book.settle();
    assert_eq!(book.operation(later[0]).unwrap().transaction.amount_rub_e4, money(380));
}

#[test]
fn aNewDifferenceAsksForTheCategories() {
    let (book, later) = the_owners_september(false);
    let mut count = book.count(later).unwrap();
    count.records_difference = Some(true);
    let result = LiveCounts::settle(
        &CountState::new(count, at("2026-09-20", 10), None),
        money(138_000),
        None,
        None,
        &live_counts_tree(),
        Instant::now(),
        None,
    );
    assert!(result.needs_categories);
    assert_eq!(result.operation, OperationChange::None);
    assert_eq!(result.count.transaction_id, None);
}

#[test]
fn countsBeforeALaterOpeningAreFrozen() {
    let (mut book, later) = the_owners_september(true);
    book.add_count_with(
        12,
        at("2026-09-25", 9),
        Count { kind: ReconciliationKind::Opening, origin: Some(ReconciliationOrigin::Merge), ..Count::default() },
        &[(card_key(), money(1_000))],
    );
    assert!(!book.live_ids().contains(&later));
    book.entries.push(expense(3, 3_000, "2026-09-10"));
    book.settle();
    assert_eq!(book.count(later).unwrap().difference_e4, Some(money(-8_000)));
    assert_eq!(book.operation(later).unwrap().transaction.amount_e4, money(8_000));
}

#[test]
fn openingsAndTotalsAreNeverLive() {
    let mut book = book();
    let opening = book.add_count_with(
        10,
        at("2026-09-01", 9),
        Count { kind: ReconciliationKind::Opening, origin: Some(ReconciliationOrigin::Setup), ..Count::default() },
        &[(card_key(), money(1_000))],
    );
    book.reconciliations.push(Reconciliation {
        id: id(20),
        date: day("2026-09-02"),
        reconciled_at: Some(noon("2026-09-02")),
        actual_total_rub_e4: money(5_000),
        expected_total_rub_e4: Some(money(4_000)),
        difference_e4: Some(money(1_000)),
        kind: ReconciliationKind::Total,
        ..Default::default()
    });
    let live = book.live_ids();
    assert!(!live.contains(&opening[0]));
    assert!(live.is_empty());
}

#[test]
fn aFirstCountCandidateIsFrozenUntilKept() {
    let mut book = book();
    book.add_count_with(
        10,
        at("2026-09-20", 9),
        Count { kind: ReconciliationKind::Opening, ..Count::default() },
        &[(card_key(), AmountE4::ZERO)],
    );
    let candidate = book.add_count(11, at("2026-09-26", 12), &[(card_key(), money(120_000))]);
    assert_eq!(book.count(candidate[0]).unwrap().difference_e4, Some(money(120_000)));
    assert!(!book.live_ids().contains(&candidate[0]));
    let frozen = book.count(candidate[0]);
    book.entries.extend([income(1, 100_000, "2026-09-25"), expense(2, 4_000, "2026-09-22")]);
    book.settle();
    assert_eq!(book.count(candidate[0]), frozen);
    book.kept = [candidate[0]].into_iter().collect();
    book.settle();
    assert_eq!(book.count(candidate[0]).unwrap().expected_e4, Some(money(96_000)));
    assert_eq!(book.count(candidate[0]).unwrap().difference_e4, Some(money(24_000)));
}

#[test]
fn aTypedZeroOfOneTwoIsACount() {
    let mut book = book();
    book.add_count_with(
        10,
        at("2026-09-20", 9),
        Count { kind: ReconciliationKind::Opening, origin: Some(ReconciliationOrigin::Setup), ..Count::default() },
        &[(card_key(), AmountE4::ZERO)],
    );
    let later = book.add_count(11, at("2026-09-26", 12), &[(card_key(), money(500))]);
    assert!(book.live_ids().contains(&later[0]));
    assert_eq!(book.operation(later[0]).unwrap().transaction.amount_e4, money(500));
}

#[test]
fn aLinkedRefundMovesAtItsOwnMoment() {
    let (mut book, later) = the_owners_september(true);
    book.entries.push(expense(3, 10_000, "2026-09-10"));
    book.settle();
    assert_eq!(book.count(later).unwrap().difference_e4, Some(money(2_000)));
    let mut refund = op(4, 4_000, TransactionKind::Refund, "2026-09-22", None);
    refund.parts[0].refund_of_part_id = Some(id(37));
    book.entries.push(refund);
    book.settle();
    assert_eq!(book.count(later).unwrap().difference_e4, Some(money(2_000)));
    assert_eq!(book.engine().get(&card_key()).and_then(|b| b.amount_e4()), Some(money(134_000)));
    let index = book.entries.iter().position(|e| e.id() == id(4)).unwrap();
    book.entries[index].transaction.occurred_at = noon("2026-09-18");
    book.settle();
    assert_eq!(book.count(later).unwrap().difference_e4, Some(money(-2_000)));
}

#[test]
fn aChargedLegMovesTheRubleWindow() {
    let (mut book, later) = the_owners_september(true);
    let mut purchase = expense(3, 100, "2026-09-12");
    purchase.transaction.currency = CurrencyCode::usd();
    purchase.transaction.account_currency = Some(CurrencyCode::rub());
    purchase.transaction.account_amount_e4 = Some(money(9_200));
    book.entries.push(purchase);
    book.settle();
    assert_eq!(book.count(later).unwrap().difference_e4, Some(money(1_200)));
    let index = book.entries.iter().position(|e| e.id() == id(3)).unwrap();
    book.entries[index].transaction.account_amount_e4 = Some(money(9_235));
    book.settle();
    assert_eq!(book.count(later).unwrap().difference_e4, Some(money(1_235)));
    assert_eq!(book.operation(later).unwrap().transaction.amount_e4, money(1_235));
}

#[test]
fn anEditMovingTheDaySettlesBothCounts() {
    let mut book = book();
    book.add_count(10, at("2026-09-01", 9), &[(card_key(), money(110_000))]);
    book.entries.extend([expense(1, 2_000, "2026-09-05"), expense(2, 8_000, "2026-09-25")]);
    let first = book.add_count(11, at("2026-09-20", 10), &[(card_key(), money(108_000))]);
    let second = book.add_count(12, at("2026-09-30", 10), &[(card_key(), money(100_000))]);
    assert_eq!(book.count(first[0]).unwrap().difference_e4, Some(AmountE4::ZERO));
    assert_eq!(book.count(second[0]).unwrap().difference_e4, Some(AmountE4::ZERO));
    let index = book.entries.iter().position(|e| e.id() == id(1)).unwrap();
    book.entries[index].transaction.occurred_at = noon("2026-09-25");
    book.settle();
    assert_eq!(book.count(first[0]).unwrap().difference_e4, Some(money(-2_000)));
    assert_eq!(book.count(second[0]).unwrap().difference_e4, Some(money(2_000)));
    assert_eq!(book.operation(first[0]).unwrap().transaction.kind, TransactionKind::Expense);
    assert_eq!(book.operation(second[0]).unwrap().transaction.kind, TransactionKind::Income);
}
