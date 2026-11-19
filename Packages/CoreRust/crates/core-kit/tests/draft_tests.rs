//! Port of DraftTests.swift (drafts keep parts and totals in step; a leg in rubles).
#![allow(non_snake_case)]

mod common;

use common::{day, dec, raw, whole};
use core_kit::model::{
    CategoryKind, PartDraft, Rate, RateSource, ReimbursementStatus, TransactionDraft, TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, CoreError, CurrencyCode, Decimal, Instant, Money, Uuid, Zone};

fn same(amount: AmountE4) -> Result<AmountE4, CoreError> {
    Ok(amount)
}

fn materialize(draft: &TransactionDraft) -> TransactionEntry {
    draft.materialize(Uuid::new_v4(), Instant::now(), &Zone::moscow(), &same).unwrap()
}

fn with_converter(
    draft: &TransactionDraft,
    converter: &dyn Fn(AmountE4) -> Result<AmountE4, CoreError>,
) -> Result<TransactionEntry, CoreError> {
    draft.materialize(Uuid::new_v4(), Instant::now(), &Zone::moscow(), converter)
}

fn part(amount: AmountE4) -> PartDraft {
    PartDraft { amount, ..Default::default() }
}

fn owed(amount: AmountE4, debtor: Uuid) -> PartDraft {
    PartDraft { amount, reimbursable: true, debtor_person_id: Some(debtor), ..Default::default() }
}

fn draft(amount: AmountE4) -> TransactionDraft {
    TransactionDraft { amount, ..Default::default() }
}

fn with_single_part(mut draft: TransactionDraft) -> TransactionDraft {
    draft.normalize_single_part();
    draft
}

fn rubles(entry: &TransactionEntry) -> Vec<i64> {
    entry.parts.iter().map(|p| p.amount_rub_e4.raw).collect()
}

#[test]
fn singlePartDraftIsBalanced() {
    let draft = with_single_part(draft(whole(250)));
    assert!(draft.is_balanced());
    assert!(draft.unallocated().is_zero());
}

#[test]
fn splitMustAddUpToTheTotal() {
    let amount = |text| AmountE4::from_decimal(dec(text)).unwrap();
    let mut draft = draft(amount("1234.50"));
    draft.parts = vec![part(amount("1000.00")), part(amount("200.00"))];
    assert!(!draft.is_balanced());
    assert_eq!(draft.unallocated().decimal(), dec("34.50"));
    draft.parts.push(part(amount("34.50")));
    assert!(draft.is_balanced());
}

fn usd_rate() -> Rate {
    Rate::new(day(2026, 9, 16), CurrencyCode::usd(), dec("81.4321"), 1)
}

#[test]
fn rubleSharesOfAForeignSplitAddUpToTheConvertedTotal() {
    let mut draft = TransactionDraft { currency: CurrencyCode::usd(), amount: whole(100), ..Default::default() };
    draft.parts = vec![part(whole(33)), part(whole(33)), part(whole(34))];
    let rate = usd_rate();
    let entry = with_converter(&draft, &|a| rate.to_rubles(a)).unwrap();
    assert!(entry.is_balanced());
    let parts: Vec<AmountE4> = entry.parts.iter().map(|p| p.amount_rub_e4).collect();
    assert_eq!(AmountE4::sum(parts.clone()), entry.transaction.amount_rub_e4);
}

#[test]
fn rubleSharesAreRoundedAndTheLastPartTakesTheRest() {
    let mut draft = TransactionDraft { currency: CurrencyCode::usd(), amount: whole(10), ..Default::default() };
    draft.parts = vec![part(raw(33_300)), part(raw(33_300)), part(raw(33_400))];
    let rate = usd_rate();
    let entry = with_converter(&draft, &|a| rate.to_rubles(a)).unwrap();
    // 8 143.2100 ₽ × 0.333 = 2 711.688 93 → 2 711.6889 for each of the first two parts.
    assert_eq!(entry.transaction.amount_rub_e4, raw(8_143_210));
    assert_eq!(rubles(&entry), [2_711_689, 2_711_689, 2_719_832]);
    // Exactly half a unit goes away from zero, on both sides of it.
    let mut halves = draft_of(raw(2));
    halves.parts = vec![part(raw(1)), part(raw(1))];
    assert_eq!(rubles(&with_converter(&halves, &|_| Ok(raw(5))).unwrap()), [3, 2]);
    assert_eq!(rubles(&with_converter(&halves, &|_| Ok(raw(-5))).unwrap()), [-3, -2]);
    // A zero total leaves every part at zero rubles.
    let mut empty = draft_of(AmountE4::ZERO);
    empty.parts = vec![part(AmountE4::ZERO), part(AmountE4::ZERO)];
    assert_eq!(rubles(&with_converter(&empty, &|_| Ok(raw(7))).unwrap()), [0, 0]);
}

fn draft_of(amount: AmountE4) -> TransactionDraft {
    draft(amount)
}

#[test]
fn partPaidForSomeoneElseGetsAnExpectedStatus() {
    let mut draft = draft(whole(1_000));
    draft.parts = vec![part(whole(500)), owed(whole(500), Uuid::new_v4())];
    let entry = materialize(&draft);
    assert_eq!(entry.parts[0].reimbursement_status, None);
    assert_eq!(entry.parts[1].reimbursement_status, Some(ReimbursementStatus::Expected));
}

#[test]
fn editingASavedOperationKeepsWhenAndWhereItCameFrom() {
    let created = Instant::from_seconds(1_780_000_000);
    let batch = Uuid::new_v4();
    let coffee = with_single_part(TransactionDraft { note: Some("coffee".into()), ..draft(whole(250)) });
    let mut original = coffee.materialize(Uuid::new_v4(), created, &Zone::moscow(), &same).unwrap();
    original.transaction.import_batch_id = Some(batch);
    original.transaction.external_id = Some("bank:0042".into());

    let mut draft = TransactionDraft::from_entry(&original);
    draft.amount = whole(400);
    draft.normalize_single_part();
    let later = created.adding_seconds(3600);
    let edited = draft.materialize_updating(&original, later, &Zone::moscow(), &same).unwrap();

    assert_eq!(edited.transaction.id, original.transaction.id);
    assert_eq!(edited.transaction.amount_e4, whole(400));
    assert_eq!(edited.transaction.created_at, created);
    assert_eq!(edited.transaction.updated_at, later);
    assert_eq!(edited.transaction.import_batch_id, Some(batch));
    assert_eq!(edited.transaction.external_id.as_deref(), Some("bank:0042"));
    let ids = |entry: &TransactionEntry| entry.parts.iter().map(|p| p.id).collect::<Vec<_>>();
    assert_eq!(ids(&edited), ids(&original));
    assert!(edited.parts.iter().all(|p| p.transaction_id == original.transaction.id));
}

#[test]
fn anEditLaidOverTheOperationAsItIsNowKeepsWhatHappenedElsewhere() {
    let created = Instant::from_seconds(1_780_000_000);
    let debtor = Uuid::new_v4();
    let mut dinner = TransactionDraft { note: Some("Dinner".into()), ..draft(whole(4_800)) };
    dinner.parts = vec![part(whole(1_600)), owed(whole(1_600), debtor), owed(whole(1_600), debtor)];
    let opened = dinner.materialize(Uuid::new_v4(), created, &Zone::moscow(), &same).unwrap();
    let statuses = |entry: &TransactionEntry| entry.parts.iter().map(|p| p.reimbursement_status).collect::<Vec<_>>();
    assert_eq!(statuses(&opened), [None, Some(ReimbursementStatus::Expected), Some(ReimbursementStatus::Expected)]);

    // Elsewhere: one part came back, one was written off, then the operation was deleted.
    let mut current = opened.clone();
    current.parts[1].reimbursement_status = Some(ReimbursementStatus::Returned);
    current.parts[2].reimbursement_status = Some(ReimbursementStatus::WrittenOff);
    current.transaction.deleted_at = Some(created.adding_seconds(60));

    // Here, on the copy opened before that: a new note, and a fourth part for the friend.
    let mut edit = TransactionDraft::from_entry(&opened);
    edit.note = Some("Dinner with Alex".into());
    edit.amount = whole(5_000);
    edit.parts.push(owed(whole(200), debtor));
    let edited = edit.materialize_updating(&opened, created.adding_seconds(120), &Zone::moscow(), &same).unwrap();

    let saved = edited.rebased(&current);
    assert_eq!(saved.transaction.note.as_deref(), Some("Dinner with Alex"));
    assert_eq!(saved.transaction.amount_e4, whole(5_000));
    assert_eq!(
        statuses(&saved),
        [
            None,
            Some(ReimbursementStatus::Returned),
            Some(ReimbursementStatus::WrittenOff),
            Some(ReimbursementStatus::Expected)
        ]
    );
    assert_eq!(saved.transaction.deleted_at, current.transaction.deleted_at);
    assert_eq!(saved.transaction.updated_at, edited.transaction.updated_at);
    assert!(saved.is_balanced());

    // A part the edit no longer pays for somebody else waits for nobody.
    let mut mine = TransactionDraft::from_entry(&opened);
    mine.parts[1].reimbursable = false;
    let unowed = mine.materialize_updating(&opened, Instant::now(), &Zone::moscow(), &same).unwrap().rebased(&current);
    assert_eq!(unowed.parts[1].reimbursement_status, None);
}

#[test]
fn anOperationIsFiledUnderACategoryOfItsOwnKind() {
    assert_eq!(TransactionKind::Expense.category_kind(), CategoryKind::Expense);
    assert_eq!(TransactionKind::Refund.category_kind(), CategoryKind::Expense);
    assert_eq!(TransactionKind::Reimbursement.category_kind(), CategoryKind::Expense);
    assert_eq!(TransactionKind::Income.category_kind(), CategoryKind::Income);
}

// A leg in rubles is the operation's rubles

fn leg_rate() -> Decimal {
    dec("81.4321")
}

fn purchase(leg: Option<AmountE4>, split: &[i64]) -> TransactionDraft {
    TransactionDraft {
        kind: TransactionKind::Expense,
        currency: CurrencyCode::usd(),
        amount: whole(50),
        rate: Some(leg_rate()),
        rate_date: Some(day(2026, 9, 16)),
        rate_source: Some(RateSource::Cbr),
        rate_provisional: true,
        payment_method_id: Some(Uuid::new_v4()),
        account_currency: leg.map(|_| CurrencyCode::rub()),
        account_amount: leg,
        parts: split.iter().map(|w| part(whole(*w))).collect(),
        ..Default::default()
    }
}

fn converter(amount: AmountE4) -> Result<AmountE4, CoreError> {
    AmountE4::from_decimal(amount.decimal() * leg_rate())
}

#[test]
fn anUntouchedLegKeepsTheBanksRate() {
    let prefill = converter(whole(50)).unwrap();
    let entry = with_converter(&purchase(Some(prefill), &[30, 20]), &converter).unwrap();
    assert_eq!(entry.transaction.amount_rub_e4, prefill);
    assert_eq!(entry.transaction.rate, Some(leg_rate()));
    assert_eq!(entry.transaction.rate_source, Some(RateSource::Cbr));
    assert!(entry.transaction.rate_provisional);
    assert_eq!(entry.transaction.account_currency, Some(CurrencyCode::rub()));
    assert_eq!(entry.transaction.account_amount_e4, Some(prefill));
    assert_eq!(entry.transaction.moved_money(), Money::new(prefill, CurrencyCode::rub()));
    let parts: Vec<AmountE4> = entry.parts.iter().map(|p| p.amount_rub_e4).collect();
    assert_eq!(AmountE4::sum(parts.clone()), prefill);
}

#[test]
fn aTypedLegIsTheRublesWithTheRateItImplies() {
    let charged = raw(41_937_600); // 4 193.76 ₽: 3 % above the bank's rate
    let entry = with_converter(&purchase(Some(charged), &[30, 20]), &converter).unwrap();
    assert_eq!(entry.transaction.amount_rub_e4, charged);
    assert_eq!(entry.transaction.rate, Some(dec("83.8752")));
    assert_eq!(entry.transaction.rate_source, Some(RateSource::Manual));
    assert!(!entry.transaction.rate_provisional);
    assert_eq!(entry.transaction.rate_date, Some(day(2026, 9, 16)));
    assert_eq!(rubles(&entry), [25_162_560, 16_775_040]);
    let parts: Vec<AmountE4> = entry.parts.iter().map(|p| p.amount_rub_e4).collect();
    assert_eq!(AmountE4::sum(parts.clone()), charged);
}

#[test]
fn theImpliedRateIsRoundedToSixPlaces() {
    let mut draft = purchase(Some(whole(1_000)), &[3]);
    draft.amount = whole(3);
    let entry = with_converter(&draft, &converter).unwrap();
    assert_eq!(entry.transaction.amount_rub_e4, whole(1_000));
    assert_eq!(entry.transaction.rate, Some(dec("333.333333")));
}

#[test]
fn aLegNeedsNoRate() {
    let mut draft = purchase(Some(whole(4_100)), &[30, 20]);
    draft.rate = None;
    draft.rate_source = None;
    let entry = with_converter(&draft, &|_| Err(CoreError::AmountOutOfRange)).unwrap();
    assert_eq!(entry.transaction.amount_rub_e4, whole(4_100));
    assert_eq!(entry.transaction.rate, Some(Decimal::from(82)));
    assert_eq!(entry.transaction.rate_source, Some(RateSource::Manual));
}

#[test]
fn aLegInAnotherCurrencyLeavesTheRublesToTheRate() {
    let mut draft = purchase(Some(whole(23_000)), &[30, 20]);
    draft.account_currency = Some(CurrencyCode::new("KZT"));
    let entry = with_converter(&draft, &converter).unwrap();
    assert_eq!(entry.transaction.amount_rub_e4, converter(whole(50)).unwrap());
    assert_eq!(entry.transaction.rate_source, Some(RateSource::Cbr));
    assert_eq!(entry.transaction.account_amount_e4, Some(whole(23_000)));
}

#[test]
fn aRefundOfAPurchaseKeepsItsRate() {
    let mut draft = purchase(Some(whole(4_300)), &[50]);
    draft.kind = TransactionKind::Refund;
    draft.parts[0].refund_of_part_id = Some(Uuid::new_v4());
    let entry = with_converter(&draft, &converter).unwrap();
    assert_eq!(entry.transaction.amount_rub_e4, converter(whole(50)).unwrap());
    assert_eq!(entry.transaction.rate, Some(leg_rate()));
    assert_eq!(entry.transaction.rate_source, Some(RateSource::Cbr));
    assert_eq!(entry.transaction.account_amount_e4, Some(whole(4_300)));
    assert_eq!(entry.parts[0].refund_of_part_id, draft.parts[0].refund_of_part_id);
}

#[test]
fn theLegAndTheRefundLinkSurviveAnEdit() {
    let mut draft = purchase(Some(whole(4_300)), &[50]);
    draft.parts[0].refund_of_part_id = Some(Uuid::new_v4());
    let saved = with_converter(&draft, &converter).unwrap();
    let reopened = TransactionDraft::from_entry(&saved);
    assert_eq!(reopened.account_currency, Some(CurrencyCode::rub()));
    assert_eq!(reopened.account_amount, Some(whole(4_300)));
    assert_eq!(reopened.parts[0].refund_of_part_id, draft.parts[0].refund_of_part_id);

    let mut edited = reopened;
    edited.account_amount = Some(whole(4_250));
    let again = edited.materialize_updating(&saved, Instant::now(), &Zone::moscow(), &converter).unwrap();
    assert_eq!(again.transaction.account_amount_e4, Some(whole(4_250)));
    assert_eq!(again.parts[0].refund_of_part_id, draft.parts[0].refund_of_part_id);
}
