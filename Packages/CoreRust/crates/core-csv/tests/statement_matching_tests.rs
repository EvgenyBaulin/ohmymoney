//! Loading the same period twice adds nothing; hand-entered operations are matched with the bank's
//! lines; transfers between the owner's accounts; one question per group of like operations;
//! reading stays fast on a large file.
#![allow(non_snake_case)]

mod common;

use std::collections::BTreeSet;

use common::statement_fixtures::{self as fixtures, RaiffRow};
use common::statement_ops::{day, existing, op};
use core_csv::statements::statement_duplicates::{
    self, Certainty, StatementDedupKey, StatementImportRecord, StatementManualEntry, StatementManualMatch,
    StatementOperationRecord, StatementSource, StatementStatusUpgrade,
};
use core_csv::statements::statement_model::{
    StatementCounterparty, StatementOperationKind as K, StatementOutcome, StatementStatus,
};
use core_csv::statements::statement_parsers;
use core_csv::statements::statement_profile;
use core_csv::statements::statement_text;
use core_csv::statements::statement_transfers::{
    self, StatementIdentity, StatementLeg, StatementQuestionTopic, StatementTransferPair, Strength,
};
use core_kit::{AmountE4, Instant};

// MARK: Loading the same period twice adds nothing, and real repeats are kept

fn key(account: &str, operation: &core_csv::statements::statement_model::ImportedOperation) -> StatementDedupKey {
    StatementDedupKey::of(account, operation)
}

#[test]
fn keyIsStableVersionedAndHoldsNoText() {
    let operation = op(-150).text("Секретный магазин").build();
    let k = key("acc", &operation);
    assert_eq!(k, key("acc", &operation));
    assert!(k.value.starts_with("v1:") && k.value.chars().count() == 3 + 16);
    assert!(!k.value.contains("Секрет"));
    assert_ne!(k, key("other", &operation));
    assert_ne!(k, key("acc", &op(-151).text("Секретный магазин").build()));
    assert_ne!(k, key("acc", &op(-150).minute(Some(616)).text("Секретный магазин").build()));
    assert_ne!(k, key("acc", &op(-150).text("Секретный магазин").doc("X1").build()));
}

#[test]
fn keyIgnoresBlanksCaseAndStatus() {
    let a = op(-150).text("Sample  Cafe").status(StatementStatus::Pending).build();
    let b = op(-150).text(" sample cafe ").status(StatementStatus::Posted).build();
    assert_eq!(key("a", &a), key("a", &b));
}

#[test]
fn theKeyHashDoesNotChange() {
    // Pinned: a changed hash would make every stored key look new. A change needs `v2:`.
    assert_eq!(
        key("acc", &op(-150).build()).value,
        format!(
            "v1:{}",
            statement_text::fnv1a("acc\u{1F}2026-09-14\u{1F}615\u{1F}-1500000\u{1F}RUB\u{1F}sample cafe\u{1F}")
        )
    );
    assert_eq!(statement_text::fnv1a(""), "cbf29ce484222325");
    assert_eq!(statement_text::fnv1a("a"), "af63dc4c8601ec8c");
}

#[test]
fn overlappingStatementsAddOnlyTheDifference() {
    let first: Vec<_> = (0..5).map(|i| op(-100 - i as i64).d(10 + i as i64).index(i).build()).collect();
    let stored: Vec<_> = first.iter().enumerate().map(|(i, o)| existing(o, &format!("e{i}"), "acc")).collect();
    let second: Vec<_> = (3..8).map(|i| op(-100 - i as i64).d(10 + i as i64).index(i - 3).build()).collect();
    let diff = statement_duplicates::diff(&second, "acc", &stored);
    assert_eq!(diff.duplicate_indices, [0, 1]);
    assert_eq!(diff.new_indices, [2, 3, 4]);
}

#[test]
fn twoIdenticalPurchasesStayTwoAndAReloadAddsNone() {
    let pair = [op(-150).index(0).build(), op(-150).index(1).build()];
    let fresh = statement_duplicates::diff(&pair, "acc", &[]);
    assert_eq!(fresh.new_indices, [0, 1]);
    let stored = [existing(&pair[0], "e0", "acc"), existing(&pair[1], "e1", "acc")];
    let reload = statement_duplicates::diff(&pair, "acc", &stored);
    assert!(reload.duplicate_indices == [0, 1] && reload.new_indices.is_empty());
    // Only one of the two is stored: the second is new, not merged into the first.
    let half = statement_duplicates::diff(&pair, "acc", &stored[..1]);
    assert!(half.duplicate_indices == [0] && half.new_indices == [1]);
}

fn upgrade(index: usize, id: &str) -> StatementStatusUpgrade {
    StatementStatusUpgrade { incoming_index: index, existing_id: id.into() }
}

#[test]
fn heldLineIsUpgradedNotDuplicated() {
    let held = op(-250).status(StatementStatus::Pending).build();
    let posted = op(-250).status(StatementStatus::Posted).build();
    let diff = statement_duplicates::diff(&[posted], "acc", &[existing(&held, "h1", "acc")]);
    assert_eq!(diff.status_upgrades, [upgrade(0, "h1")]);
    assert!(diff.new_indices.is_empty() && diff.duplicate_indices.is_empty());
}

#[test]
fn stillHeldIsSimplyKnown() {
    let held = op(-250).status(StatementStatus::Pending).build();
    let diff = statement_duplicates::diff(std::slice::from_ref(&held), "acc", &[existing(&held, "h1", "acc")]);
    assert!(diff.duplicate_indices == [0] && diff.status_upgrades.is_empty());
}

#[test]
fn postedSelfOfAHeldLineUnderAnotherDayIsAReplacement() {
    let held = op(-1000).d(12).text("SAMPLE STORE").status(StatementStatus::Pending).build();
    let posted =
        op(-1000).d(15).text("SAMPLE STORE MOSCOW").status(StatementStatus::Posted).merchant("SAMPLE STORE").build();
    let diff = statement_duplicates::diff(&[posted], "acc", &[existing(&held, "h", "acc")]);
    assert_eq!(diff.held_replacements, [upgrade(0, "h")]);
    assert!(diff.new_indices.is_empty());
    // Too far apart: a different purchase.
    let far = op(-1000).d(25).text("SAMPLE STORE").status(StatementStatus::Posted).build();
    let apart = statement_duplicates::diff(&[far], "acc", &[existing(&held, "h", "acc")]);
    assert!(apart.new_indices == [0] && apart.held_replacements.is_empty());
}

#[test]
fn heldLinesNobodyPostedAreAskedAboutAfterTwoWeeks() {
    let held = op(-1000).d(1).status(StatementStatus::Pending).build();
    let stored = [existing(&held, "h", "acc")];
    let diff = statement_duplicates::diff(&[], "acc", &stored);
    assert!(statement_duplicates::stale_held(&stored, day(10), &diff).is_empty());
    assert_eq!(statement_duplicates::stale_held(&stored, day(15), &diff).len(), 1);
}

#[test]
fn fixtureFileLoadedTwiceAddsNothing() {
    let StatementOutcome::Parsed(result) =
        statement_parsers::parse_csv(&fixtures::raiffeisen_csv(), &statement_profile::all())
    else {
        panic!("not parsed");
    };
    let stored: Vec<_> =
        result.operations.iter().enumerate().map(|(i, o)| existing(o, &format!("e{i}"), "raif")).collect();
    let diff = statement_duplicates::diff(&result.operations, "raif", &stored);
    assert!(diff.new_indices.is_empty());
    assert_eq!(diff.duplicate_indices.len(), result.operations.len());
}

#[test]
fn recordsRoundTripThroughStorage() {
    let record = StatementImportRecord {
        id: "i1".into(),
        account_id: "a1".into(),
        profile_id: "raiffeisen-csv-v1".into(),
        file_name: "statement.csv".into(),
        imported_at: Instant::from_seconds(1_800_000_000),
        period_from: Some(day(1)),
        period_to: Some(day(30)),
        row_count: 10,
        new_count: 8,
        duplicate_count: 1,
        declined_count: 1,
        unparsed_count: 0,
    };
    let info = StatementOperationRecord {
        operation_id: "o1".into(),
        source: StatementSource::Statement,
        import_id: Some("i1".into()),
        posted_on: Some(day(15)),
        status: StatementStatus::Pending,
        dedup_key: Some(StatementDedupKey::new("v1:0123456789abcdef")),
    };
    let back: StatementImportRecord = serde_json::from_str(&serde_json::to_string(&record).unwrap()).unwrap();
    assert_eq!(back, record);
    let back: StatementOperationRecord = serde_json::from_str(&serde_json::to_string(&info).unwrap()).unwrap();
    assert_eq!(back, info);
    assert_eq!(StatementSource::from_raw_value("screenshot"), Some(StatementSource::Screenshot));
}

// MARK: Hand-entered operations are matched with the bank's lines

fn entry() -> StatementManualEntry {
    StatementManualEntry::new("m1", day(14), AmountE4::whole(-250))
}

fn matched(
    operations: &[(usize, core_csv::statements::statement_model::ImportedOperation)],
    manual: &[StatementManualEntry],
) -> Vec<StatementManualMatch> {
    statement_duplicates::match_manual(operations, manual)
}

#[test]
fn coffeeWithATipMergesWithoutAsking() {
    let matches = matched(&[(0, op(-251).d(15).build())], &[entry()]);
    assert_eq!(
        matches,
        [StatementManualMatch { incoming_index: 0, candidate_ids: vec!["m1".into()], certainty: Certainty::Merge }]
    );
}

#[test]
fn aBigSumMergesSilentlyOnlyWithinFiftyRoubles() {
    let big = StatementManualEntry::new("b1", day(14), AmountE4::whole(-12_000));
    // 100 ₽ is under 1 % of 12 000 ₽ and yet a second purchase may stand behind it: ask.
    let farther = matched(&[(0, op(-12_100).d(16).build())], std::slice::from_ref(&big));
    assert!(farther[0].certainty == Certainty::Ask && farther[0].candidate_ids == ["b1"]);
    // 40 ₽ and under 1 %: still the same purchase, merged without a question.
    assert_eq!(matched(&[(0, op(-12_040).d(16).build())], std::slice::from_ref(&big))[0].certainty, Certainty::Merge);
    // Fifty roubles exactly is the edge that still merges; a rouble more asks.
    assert_eq!(matched(&[(0, op(-12_050).d(14).build())], std::slice::from_ref(&big))[0].certainty, Certainty::Merge);
    assert_eq!(matched(&[(0, op(-12_051).d(14).build())], std::slice::from_ref(&big))[0].certainty, Certainty::Ask);
}

#[test]
fn biggerDifferenceAsks() {
    let matches = matched(&[(0, op(-270).d(14).build())], &[entry()]);
    assert!(matches[0].certainty == Certainty::Ask && matches[0].candidate_ids == ["m1"]);
}

#[test]
fn farAmountOrDayOrOtherSignIsNoCandidate() {
    assert!(matched(&[(0, op(-500).build())], &[entry()]).is_empty());
    assert!(matched(&[(0, op(-250).d(18).build())], &[entry()]).is_empty());
    assert!(matched(&[(0, op(250).build())], &[entry()]).is_empty());
}

#[test]
fn severalEqualCandidatesAreListed() {
    let other = StatementManualEntry::new("m2", day(14), AmountE4::whole(-250));
    let matches = matched(&[(0, op(-250).build())], &[entry(), other]);
    let mut ids = matches[0].candidate_ids.clone();
    ids.sort();
    assert!(ids == ["m1", "m2"] && matches[0].certainty == Certainty::Ask);
}

#[test]
fn oneHandEntryServesOneBankLine() {
    let matches = matched(&[(0, op(-250).d(14).build()), (1, op(-251).d(15).build())], &[entry()]);
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].incoming_index, 0);
}

// MARK: Transfers between the owner's accounts

fn leg(id: usize, account: &str, operation: core_csv::statements::statement_model::ImportedOperation) -> StatementLeg {
    StatementLeg { id, account_key: account.into(), bank_name: None, own_references: BTreeSet::new(), operation }
}

fn with_bank(mut leg: StatementLeg, bank: &str) -> StatementLeg {
    leg.bank_name = Some(bank.into());
    leg
}

fn with_refs(mut leg: StatementLeg, refs: &[&str]) -> StatementLeg {
    leg.own_references = refs.iter().map(|r| r.to_string()).collect();
    leg
}

fn pair(outgoing: usize, incoming: usize, strength: Strength) -> StatementTransferPair {
    StatementTransferPair { outgoing, incoming, strength }
}

fn contract(reference: &str) -> StatementCounterparty {
    StatementCounterparty { contract_ref: Some(reference.into()), ..StatementCounterparty::default() }
}

#[test]
fn explicitContractLinkPairs() {
    let out = op(-10_000)
        .d(15)
        .minute(Some(960))
        .kind(K::OwnContractTransferOut)
        .counterparty(contract("1000000002"))
        .build();
    let incoming = op(10_000).d(15).minute(Some(960)).kind(K::OwnContractTransferIn).build();
    let result = statement_transfers::pair(&[
        with_refs(leg(0, "one", out), &["1000000001"]),
        with_refs(leg(1, "two", incoming), &["1000000002"]),
    ]);
    assert_eq!(result.pairs, [pair(0, 1, Strength::Explicit)]);
}

#[test]
fn theMirrorHalfCanNameTheSendingContract() {
    let out = op(-10_000).d(15).minute(Some(960)).kind(K::OwnContractTransferOut).build();
    let incoming =
        op(10_000).d(15).minute(Some(961)).kind(K::OwnContractTransferIn).counterparty(contract("1000000001")).build();
    let result = statement_transfers::pair(&[
        with_refs(leg(0, "one", out), &["1000000001"]),
        with_refs(leg(1, "two", incoming), &["1000000002"]),
    ]);
    assert_eq!(result.pairs, [pair(0, 1, Strength::Exact)]);
}

#[test]
fn equalAmountAndTimePairsAcrossAccounts() {
    let out = op(-5_000).d(15).minute(Some(600)).kind(K::SbpTransferOut).build();
    let incoming = op(5_000).d(15).minute(Some(601)).kind(K::SbpTransferIn).build();
    assert_eq!(
        statement_transfers::pair(&[leg(0, "a", out), leg(1, "b", incoming)]).pairs,
        [pair(0, 1, Strength::Exact)]
    );
}

#[test]
fn sameAccountNeverPairsWithItself() {
    let out = op(-5_000).minute(Some(600)).kind(K::SbpTransferOut).build();
    let incoming = op(5_000).minute(Some(600)).kind(K::SbpTransferIn).build();
    let result = statement_transfers::pair(&[leg(0, "a", out), leg(1, "a", incoming)]);
    assert!(result.pairs.is_empty() && result.soft_pairs.is_empty());
}

#[test]
fn aPurchaseAndItsLookalikeRefundNeverPair() {
    let purchase = op(-1_000).minute(Some(600)).kind(K::Purchase).build();
    let refund = op(1_000).minute(Some(601)).kind(K::CardCredit).build();
    let result = statement_transfers::pair(&[leg(0, "a", purchase), leg(1, "b", refund)]);
    assert!(result.pairs.is_empty() && result.soft_pairs.is_empty() && result.ambiguous.is_empty());
}

#[test]
fn theNamedReceivingBankMustBeTheOtherLegsBank() {
    let named = StatementCounterparty { bank_name: Some("Т-Банк".into()), ..StatementCounterparty::default() };
    let out = op(-5_000).minute(Some(600)).kind(K::SbpTransferOut).counterparty(named).build();
    let incoming = op(5_000).minute(Some(600)).kind(K::SbpTransferIn).build();
    let wrong = statement_transfers::pair(&[leg(0, "a", out.clone()), with_bank(leg(1, "b", incoming.clone()), "ВТБ")]);
    assert!(wrong.pairs.is_empty());
    let right = statement_transfers::pair(&[leg(0, "a", out), with_bank(leg(1, "b", incoming), "Т-Банк")]);
    assert_eq!(right.pairs.len(), 1);
}

#[test]
fn twoEquallyGoodCandidatesAreAskedNotGuessed() {
    let out = op(-5_000).minute(Some(600)).kind(K::SbpTransferOut).build();
    let in1 = op(5_000).minute(Some(600)).kind(K::SbpTransferIn).build();
    let in2 = op(5_000).minute(Some(600)).kind(K::SbpTransferIn).build();
    let result = statement_transfers::pair(&[leg(0, "a", out), leg(1, "b", in1), leg(2, "c", in2)]);
    assert!(result.pairs.is_empty());
    assert_eq!(result.ambiguous, [vec![0, 1, 2]]);
}

#[test]
fn theNearerCandidateWinsWhenTheyDiffer() {
    let out = op(-5_000).minute(Some(600)).kind(K::SbpTransferOut).build();
    let near = op(5_000).minute(Some(601)).kind(K::SbpTransferIn).build();
    let far = op(5_000).minute(Some(608)).kind(K::SbpTransferIn).build();
    let result = statement_transfers::pair(&[leg(0, "a", out), leg(1, "b", far), leg(2, "c", near)]);
    // The out has one nearest (`near`), and `near`'s nearest is the out: paired.
    assert_eq!(result.pairs, [pair(0, 2, Strength::Exact)]);
}

#[test]
fn softPairIsOnlyProposedWithinTwoDays() {
    let out = op(-20_000).d(14).minute(Some(23 * 60 + 5)).kind(K::SbpTransferOut).build();
    let incoming = op(20_000).d(15).minute(Some(7 * 60 + 6)).kind(K::SbpTransferIn).build();
    let result = statement_transfers::pair(&[leg(0, "a", out.clone()), leg(1, "b", incoming)]);
    assert!(result.pairs.is_empty());
    assert_eq!(result.soft_pairs, [pair(0, 1, Strength::Soft)]);
    let late = op(20_000).d(17).minute(Some(7 * 60)).kind(K::SbpTransferIn).build();
    assert!(statement_transfers::pair(&[leg(0, "a", out), leg(1, "b", late)]).soft_pairs.is_empty());
}

#[test]
fn ownTransfersWithoutAStatementAreOneQuestionPerBank() {
    let identity = StatementIdentity {
        phones: vec!["+7 900 111-22-33".into()],
        names: vec!["Иван Петрович К".into()],
        ..StatementIdentity::default()
    };
    let to_own = StatementCounterparty {
        phone: Some("79001112233".into()),
        bank_name: Some("Яндекс".into()),
        ..StatementCounterparty::default()
    };
    let legs = [
        leg(0, "a", op(-1_000).kind(K::SbpTransferOut).counterparty(to_own.clone()).build()),
        leg(1, "a", op(-2_000).d(15).kind(K::SbpTransferOut).counterparty(to_own).build()),
        leg(
            2,
            "a",
            op(-500)
                .kind(K::SbpTransferOut)
                .counterparty(StatementCounterparty {
                    phone: Some("79005550000".into()),
                    ..StatementCounterparty::default()
                })
                .build(),
        ),
        leg(
            3,
            "a",
            op(-700)
                .kind(K::PersonTransferOut)
                .counterparty(StatementCounterparty {
                    name: Some("Иван Петрович К.".into()),
                    ..StatementCounterparty::default()
                })
                .build(),
        ),
    ];
    let questions = statement_transfers::to_accounts_without_statement(&legs, &BTreeSet::new(), &identity);
    assert_eq!(questions.len(), 2);
    assert!(questions[0].bank_name.as_deref() == Some("Яндекс") && questions[0].leg_ids == [0, 1]);
    assert_eq!(questions[0].total, AmountE4::whole(3_000));
    assert_eq!(questions[1].leg_ids, [3]);
    let after = statement_transfers::to_accounts_without_statement(&legs, &[0, 1].into_iter().collect(), &identity);
    assert_eq!(after.iter().map(|q| q.leg_ids.clone()).collect::<Vec<_>>(), [vec![3]]);
}

#[test]
fn identityDoesNotLeakAndMatchesOnWholeNamesOnly() {
    let identity = StatementIdentity {
        phones: vec!["89001112233".into()],
        names: vec!["Иван Петрович К".into()],
        contract_numbers: vec!["1000000002".into()],
        ..StatementIdentity::default()
    };
    assert_eq!(format!("{identity:?}"), "StatementIdentity(redacted)");
    assert_eq!(format!("{identity:#?}"), "StatementIdentity(redacted)");
    let named = |name: &str| StatementCounterparty { name: Some(name.into()), ..StatementCounterparty::default() };
    assert!(
        identity.owns(&StatementCounterparty {
            phone: Some("+7 (900) 111-22-33".into()),
            ..StatementCounterparty::default()
        })
    );
    assert!(identity.owns(&named("иван петрович к.")));
    // A relative with the same initial is someone else.
    assert!(!identity.owns(&named("Ольга Петровна К")));
    assert!(identity.owns(&contract("1000000002")));
    assert!(!identity.owns(&StatementCounterparty::default()));
}

#[test]
fn transfersWaitFiveDaysThenAreAsked() {
    let young = leg(0, "a", op(-1_000).d(12).kind(K::SbpTransferOut).build());
    let old = leg(1, "a", op(-1_000).d(3).kind(K::SbpTransferOut).build());
    let result = statement_transfers::in_transit(&[young, old], day(15));
    assert!(result.on_the_way == [0] && result.overdue == [1]);
}

// MARK: One question per group of like operations

#[test]
fn groupsByPersonAndSumsThem() {
    let person = StatementCounterparty {
        name: Some("Анна Ивановна Т".into()),
        phone: Some("79005550000".into()),
        ..StatementCounterparty::default()
    };
    let mut one = op(-1_000).d(10).kind(K::SbpTransferOut).counterparty(person.clone()).build();
    one.message = Some("С Днём Рождения!".into());
    let two = op(-2_000).d(12).kind(K::SbpTransferOut).counterparty(person).build();
    let shop = op(-300).d(11).text("SAMPLE SHOP").kind(K::Purchase).build();
    let groups = statement_transfers::question_groups(&[one, shop, two], false, &|_| false);
    assert_eq!(groups.len(), 2);
    assert!(groups[0].topic == StatementQuestionTopic::Person && groups[0].indices == [0, 2]);
    assert_eq!(groups[0].total, AmountE4::whole(-3_000));
    assert!(groups[0].from == day(10) && groups[0].to == day(12));
    assert_eq!(groups[0].messages, ["С Днём Рождения!"]);
    assert!(!groups[0].remember_by_default);
    assert!(groups[1].topic == StatementQuestionTopic::Merchant && groups[1].remember_by_default);
}

#[test]
fn answeredOperationsAndDeclinedOnesAreNotAsked() {
    let shop = op(-300).text("SAMPLE SHOP").build();
    let declined = op(-300).text("OTHER").status(StatementStatus::Declined).build();
    let groups = statement_transfers::question_groups(&[shop, declined], false, &|o| {
        o.merchant.as_deref() == Some("SAMPLE SHOP")
    });
    assert!(groups.is_empty());
}

#[test]
fn loanAndContractIncomeFollowTheirOwnRules() {
    let loan = op(200_000).kind(K::LoanProceeds).build();
    let contract = op(25_000).kind(K::ContractIncome).build();
    let topics = |on: bool| {
        statement_transfers::question_groups(&[loan.clone(), contract.clone()], on, &|_| false)
            .iter()
            .map(|g| g.topic)
            .collect::<Vec<_>>()
    };
    assert_eq!(topics(false), [StatementQuestionTopic::Loan]);
    assert_eq!(topics(true), [StatementQuestionTopic::Loan, StatementQuestionTopic::SelfEmployedIncome]);
}

#[test]
fn incomeWithoutASenderIsItsOwnQuestion() {
    let groups = statement_transfers::question_groups(&[op(5_000).kind(K::SbpTransferIn).build()], false, &|_| false);
    assert!(groups[0].topic == StatementQuestionTopic::UnknownIncomingSource && !groups[0].remember_by_default);
}

// MARK: Statement reading stays fast on a large file

/// A loose guard against an accidental quadratic step, not a product budget.
#[test]
fn tenThousandRowsParseAndDiffInReasonableTime() {
    let rows: Vec<RaiffRow> = (0..10_000)
        .map(|i| RaiffRow {
            moment: format!("{:02}.{:02}.2025 {:02}:{:02}", i % 28 + 1, i % 12 + 1, i % 24, i % 60),
            done: "01.01.2026".into(),
            doc: format!("D{i}"),
            income: String::new(),
            expense: format!("{},00", i % 900 + 10),
            details: format!(" SAMPLE SHOP {}", i % 50),
            card: "*1111".into(),
        })
        .collect();
    let data = fixtures::raiffeisen_csv_of(&rows);
    let start = std::time::Instant::now();
    let StatementOutcome::Parsed(result) = statement_parsers::parse_csv(&data, &statement_profile::all()) else {
        panic!("not parsed");
    };
    let stored: Vec<_> =
        result.operations.iter().take(5_000).enumerate().map(|(i, o)| existing(o, &format!("e{i}"), "x")).collect();
    let diff = statement_duplicates::diff(&result.operations, "x", &stored);
    let elapsed = start.elapsed().as_secs();
    assert_eq!(result.operations.len(), 10_000);
    assert!(diff.duplicate_indices.len() == 5_000 && diff.new_indices.len() == 5_000);
    assert!(elapsed < 30, "took {elapsed} s");
}
