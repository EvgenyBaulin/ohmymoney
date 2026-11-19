//! The preview says line by line what loading a statement would do; two statements loaded
//! together find the transfer between their accounts; a line becomes an operation of the books.
#![allow(non_snake_case)]

mod common;

use std::collections::BTreeSet;

use common::statement_ops::{Op, day, existing, op};
use core_csv::statements::statement_duplicates::{StatementDedupKey, StatementExisting, StatementManualEntry};
use core_csv::statements::statement_entry_builder::{self, EntryRequest, StatementEntryChoice, StatementRubles};
use core_csv::statements::statement_import_preview::{
    self, StatementPreview, StatementRowDisposition, StatementSessionFile,
};
use core_csv::statements::statement_model::*;
use core_csv::statements::statement_transfers::StatementIdentity;
use core_kit::kit::travel_day::TravelDay;
use core_kit::model::*;
use core_kit::{AmountE4, CurrencyCode, Decimal, Instant, Uuid};

fn parse(operations: Vec<ImportedOperation>, checks: Vec<StatementCheck>) -> StatementParseResult {
    StatementParseResult {
        profile_id: "p".into(),
        header: StatementHeader::default(),
        operations,
        declined: vec![],
        unparsed: vec![],
        checks,
        used_legacy_encoding: false,
    }
}

fn preview(
    operations: Vec<ImportedOperation>,
    existing: &[StatementExisting],
    manual: &[StatementManualEntry],
) -> StatementPreview {
    statement_import_preview::build_preview(
        &parse(operations, vec![]),
        "a",
        existing,
        manual,
        &StatementIdentity::default(),
        day(20),
    )
}

fn phone(number: &str) -> StatementCounterparty {
    StatementCounterparty { phone: Some(number.into()), ..StatementCounterparty::default() }
}

fn identity() -> StatementIdentity {
    StatementIdentity { phones: vec!["+7 900 000-00-01".into()], ..StatementIdentity::default() }
}

// MARK: The preview says line by line what loading a statement would do

#[test]
fn everyLineIsNewOnAnEmptyAccount() {
    let result = preview(vec![op(-100).index(0).build(), op(-200).d(15).index(1).build()], &[], &[]);
    assert_eq!(result.new_count(), 2);
    assert!(result.duplicate_count() == 0 && result.changed_count() == 0);
    assert!(result.rows.iter().all(|r| r.starts_ticked()));
}

#[test]
fn loadingTheSameLinesAgainMakesThemDuplicatesAndUntickedAll() {
    let lines = vec![op(-100).index(0).build(), op(-200).d(15).index(1).build()];
    let stored: Vec<_> = lines.iter().enumerate().map(|(i, l)| existing(l, &format!("e{i}"), "a")).collect();
    let result = preview(lines, &stored, &[]);
    assert_eq!(result.duplicate_count(), 2);
    assert_eq!(result.new_count(), 0);
    assert!(result.rows.iter().all(|r| !r.starts_ticked()));
}

#[test]
fn aHeldLineThatIsNowPostedIsAnUpgradeNotASecondLine() {
    let held = op(-100).status(StatementStatus::Pending).build();
    let posted = op(-100).status(StatementStatus::Posted).build();
    let result = preview(vec![posted], &[existing(&held, "held", "a")], &[]);
    assert_eq!(result.rows[0].disposition, StatementRowDisposition::StatusUpgrade { existing_id: "held".into() });
    assert!(result.changed_count() == 1 && result.new_count() == 0);
}

#[test]
fn aHandTypedLineWithinOnePercentMergesAndAFartherOneAsks() {
    let near = StatementManualEntry::new("m1", day(14), AmountE4::whole(-250));
    let merged = preview(vec![op(-251).build()], &[], &[near]);
    assert_eq!(merged.rows[0].disposition, StatementRowDisposition::ManualMerge { entry_id: "m1".into() });
    let far = StatementManualEntry::new("m2", day(14), AmountE4::whole(-230));
    let asked = preview(vec![op(-251).build()], &[], &[far]);
    assert_eq!(asked.rows[0].disposition, StatementRowDisposition::ManualAsk { candidate_ids: vec!["m2".into()] });
    assert!(!asked.rows[0].starts_ticked());
}

#[test]
fn aFailedFooterCheckAllowsWritingAndKeepsTheDiscrepancy() {
    let mut failed = StatementCheck::new(StatementCheckKind::FooterTotals, false, true);
    failed.missing_expense = AmountE4::whole(10);
    failed.violations = 1;
    let result = statement_import_preview::build_preview(
        &parse(vec![op(-100).build()], vec![failed]),
        "a",
        &[],
        &[],
        &StatementIdentity::default(),
        day(20),
    );
    assert!(result.is_importable());
    assert_eq!(result.blocking_failures().len(), 1);
}

#[test]
fn ownTransfersAreRecognisedByTheContractAndByIdentity() {
    let identity = identity();
    let contract = op(-500).kind(StatementOperationKind::OwnContractTransferOut).build();
    let by_phone = op(-700).kind(StatementOperationKind::SbpTransferOut).counterparty(phone("89000000001")).build();
    let stranger = op(-700).kind(StatementOperationKind::SbpTransferOut).counterparty(phone("89000000002")).build();
    assert!(statement_import_preview::is_own_transfer(&contract, &identity));
    assert!(statement_import_preview::is_own_transfer(&by_phone, &identity));
    assert!(!statement_import_preview::is_own_transfer(&stranger, &identity));
    assert!(!statement_import_preview::is_own_transfer(&op(-5).build(), &identity));
}

#[test]
fn staleHeldLinesAreOffered() {
    let old = StatementExisting {
        id: "old".into(),
        key: StatementDedupKey::new("v1:x"),
        status: StatementStatus::Pending,
        day: day(1),
        amount: AmountE4::whole(-9),
        place_key: "x".into(),
    };
    let result = statement_import_preview::build_preview(
        &parse(vec![op(-100).build()], vec![]),
        "a",
        &[old],
        &[],
        &StatementIdentity::default(),
        day(28),
    );
    assert_eq!(result.stale_held.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["old"]);
}

// MARK: Two statements loaded together find the transfer between their accounts

fn file(
    key: usize,
    account: &str,
    bank: &str,
    operations: Vec<ImportedOperation>,
    identity: &StatementIdentity,
) -> StatementSessionFile {
    StatementSessionFile {
        key,
        account_key: account.into(),
        bank_name: Some(bank.into()),
        own_references: BTreeSet::new(),
        preview: statement_import_preview::build_preview(
            &parse(operations, vec![]),
            account,
            &[],
            &[],
            identity,
            day(20),
        ),
    }
}

#[test]
fn equalAmountsAMinuteApartFormOnePair() {
    let identity = identity();
    let own = phone("89000000001");
    let out =
        op(-5000).minute(Some(600)).kind(StatementOperationKind::SbpTransferOut).counterparty(own.clone()).build();
    let into = op(5000).minute(Some(601)).kind(StatementOperationKind::SbpTransferIn).counterparty(own).build();
    let result = statement_import_preview::pair_transfers(
        &[file(0, "a", "A", vec![out], &identity), file(1, "b", "B", vec![into], &identity)],
        &identity,
        day(20),
    );
    assert_eq!(result.pairs.len() + result.soft_pairs.len(), 1);
    let pair = result.pairs.iter().chain(&result.soft_pairs).next().unwrap();
    assert!(pair.outgoing.file == 0 && pair.incoming.file == 1);
    assert!(result.without_statement.is_empty());
}

#[test]
fn anUnpairedTransferToAnOwnAccountIsOneQuestionPerBank() {
    let identity = identity();
    let own = StatementCounterparty { bank_name: Some("Other Bank".into()), ..phone("89000000001") };
    let lines = vec![
        op(-1000).d(10).kind(StatementOperationKind::SbpTransferOut).counterparty(own.clone()).index(0).build(),
        op(-2000).d(11).kind(StatementOperationKind::SbpTransferOut).counterparty(own).index(1).build(),
    ];
    let result = statement_import_preview::pair_transfers(&[file(0, "a", "A", lines, &identity)], &identity, day(28));
    assert_eq!(result.without_statement.len(), 1);
    assert_eq!(result.without_statement[0].lines.len(), 2);
    assert_eq!(result.without_statement[0].total, AmountE4::whole(3000));
    assert!(result.overdue.len() == 2 && result.on_the_way.is_empty());
}

#[test]
fn aRecentUnpairedSendIsOnTheWay() {
    let identity = identity();
    let send = op(-1000).d(18).kind(StatementOperationKind::SbpTransferOut).counterparty(phone("89000000001")).build();
    let result =
        statement_import_preview::pair_transfers(&[file(0, "a", "A", vec![send], &identity)], &identity, day(20));
    assert!(result.on_the_way.len() == 1 && result.overdue.is_empty());
}

// MARK: A line becomes an operation of the books

fn now() -> Instant {
    Instant::from_seconds(1_800_000_000)
}

fn rubles(operation: &ImportedOperation) -> StatementRubles {
    statement_entry_builder::resolve_rubles(operation, &|_, _| None).unwrap()
}

/// A line with the money fields of the Swift tests' `op(…)` in this file.
fn foreign(
    op: Op,
    currency: &str,
    account_amount: Option<AmountE4>,
    account_currency: Option<&str>,
) -> ImportedOperation {
    let mut line = op.build();
    line.currency = CurrencyCode::new(currency);
    line.account_amount = account_amount;
    line.account_currency = account_currency.map(CurrencyCode::new);
    line
}

fn build(
    line: &ImportedOperation,
    account: Uuid,
    import_id: Option<Uuid>,
    rubles: &StatementRubles,
    choice: &StatementEntryChoice,
) -> TransactionEntry {
    statement_entry_builder::entry(EntryRequest {
        operation: line,
        account_id: account,
        account_key: "a",
        import_id,
        zone_id: TravelDay::MOSCOW_ID,
        rubles,
        choice,
        id: Uuid::new_v4(),
        now: now(),
    })
}

#[test]
fn anExpenseKeepsTheBanksStatusKeyAndImport() {
    let mut line = op(-1234).status(StatementStatus::Pending).build();
    line.cashback_accrued = Some(AmountE4::whole(12));
    let import_id = Uuid::new_v4();
    let choice =
        StatementEntryChoice { quality: Some(Quality::Good), ..StatementEntryChoice::new(Some(Uuid::new_v4())) };
    let entry = build(&line, Uuid::new_v4(), Some(import_id), &rubles(&line), &choice);
    let transaction = &entry.transaction;
    assert_eq!(transaction.kind, TransactionKind::Expense);
    assert_eq!(transaction.amount_e4, AmountE4::whole(1234));
    assert!(
        transaction.source.as_deref() == Some("statement") && transaction.bank_status.as_deref() == Some("pending")
    );
    assert_eq!(transaction.import_batch_id, Some(import_id));
    assert_eq!(transaction.dedup_key, Some(StatementDedupKey::of("a", &line).value));
    assert_eq!(transaction.cashback.as_ref().map(|c| c.amount), Some(AmountE4::whole(12)));
    assert_eq!(transaction.time_zone_id, None);
    assert!(entry.is_balanced() && entry.parts.len() == 1);
    assert_eq!(entry.parts[0].quality, Some(Quality::Good));
}

#[test]
fn incomeAndRefundKindsFollowTheSignAndTheBanksWording() {
    assert_eq!(statement_entry_builder::kind_of(&op(500).build()), TransactionKind::Income);
    assert_eq!(
        statement_entry_builder::kind_of(&op(500).kind(StatementOperationKind::PurchaseRefund).build()),
        TransactionKind::Refund
    );
    assert_eq!(
        statement_entry_builder::kind_of(&op(-500).kind(StatementOperationKind::PurchaseRefund).build()),
        TransactionKind::Expense
    );
}

#[test]
fn aLineWithoutATimeSitsAtNoonOfItsDay() {
    let moment = StatementMoment::new(day(14), None);
    let date = statement_entry_builder::occurred_at(&moment, TravelDay::MOSCOW_ID);
    assert_eq!(TravelDay::day(date, None), day(14));
    assert_eq!(TravelDay::time_of_day(date, None).hour, 12);
}

#[test]
fn aForeignLineTakesTheBanksRubleFigureAndItsRate() {
    let line = foreign(op(-10), "USD", Some(AmountE4::whole(-900)), Some("RUB"));
    let resolved = statement_entry_builder::resolve_rubles(&line, &|_, _| None).unwrap();
    assert_eq!(resolved.amount, AmountE4::whole(900));
    assert_eq!(resolved.source, Some(RateSource::Imported));
    assert_eq!(resolved.rate, Some(Decimal::from(90)));
}

#[test]
fn aForeignLineWithoutAnyRateWaitsInsteadOfBeingGuessed() {
    let line = foreign(op(-10), "USD", None, None);
    assert!(statement_entry_builder::resolve_rubles(&line, &|_, _| None).is_none());
    let rated = statement_entry_builder::resolve_rubles(&line, &|_, _| Some((Decimal::from(95), true))).unwrap();
    assert_eq!(rated.amount, AmountE4::whole(950));
    assert!(rated.is_provisional);
}

#[test]
fn mergingKeepsTheCategoryAndTheCommentAndTakesTheBanksFigure() {
    let line = op(-251).build();
    let category_id = Uuid::new_v4();
    let typed_line = op(-250).build();
    let choice = StatementEntryChoice {
        category_source: CategorySource::Manual,
        ..StatementEntryChoice::new(Some(category_id))
    };
    let mut hand = build(&typed_line, Uuid::new_v4(), None, &rubles(&typed_line), &choice);
    hand.transaction.dedup_key = None;
    hand.transaction.note = Some("my note".into());
    let merged = statement_entry_builder::merged(&hand, &line, "a", TravelDay::MOSCOW_ID, &rubles(&line), now());
    assert_eq!(merged.transaction.amount_e4, AmountE4::whole(251));
    assert_eq!(merged.parts[0].amount_e4, AmountE4::whole(251));
    assert_eq!(merged.parts[0].category_id, Some(category_id));
    assert_eq!(merged.transaction.note.as_deref(), Some("my note"));
    assert_eq!(merged.transaction.dedup_key, Some(StatementDedupKey::of("a", &line).value));
    assert_eq!(merged.transaction.import_batch_id, None);
    assert!(merged.is_balanced());
}

#[test]
fn aTransferTakesBothAccountsAndBothFigures() {
    let out = op(-5000).kind(StatementOperationKind::SbpTransferOut).build();
    let into = op(5000).d(16).kind(StatementOperationKind::SbpTransferIn).build();
    let account = Uuid::new_v4();
    let other = Uuid::new_v4();
    let transfer =
        statement_entry_builder::transfer(&out, account, &into, other, TravelDay::MOSCOW_ID, now(), 0, Uuid::new_v4());
    assert!(transfer.from_account_id == account && transfer.to_account_id == other);
    assert_eq!(transfer.from_amount_e4, AmountE4::whole(5000));
    assert_eq!(transfer.to_amount_e4, AmountE4::whole(5000));
    assert!(transfer.arrived_at.is_some());
    assert!(transfer.external_id.as_deref().is_some_and(|id| id.starts_with("stmt:")));
    // The zone of the statement, as its operations have it: Moscow as none.
    assert_eq!(transfer.time_zone_id, None);
    let abroad =
        statement_entry_builder::transfer(&out, account, &into, other, "Asia/Makassar", now(), 0, Uuid::new_v4());
    assert_eq!(abroad.time_zone_id.as_deref(), Some("Asia/Makassar"));
}

#[test]
fn theExternalIdOfATransferTellsEqualTransfersApartAndFindsTheSameOneAgain() {
    let out = op(-5000).kind(StatementOperationKind::SbpTransferOut).build();
    let into = op(5000).kind(StatementOperationKind::SbpTransferIn).build();
    let account = Uuid::new_v4();
    let other = Uuid::new_v4();
    let id =
        |ordinal: i64, from: Uuid| statement_entry_builder::transfer_external_id(&out, from, &into, other, ordinal);
    assert_eq!(id(0, account), id(0, account));
    assert_ne!(id(0, account), id(1, account));
    assert_ne!(id(0, account), id(0, Uuid::new_v4()));
    assert!(id(0, account).starts_with("stmt:"));
}
