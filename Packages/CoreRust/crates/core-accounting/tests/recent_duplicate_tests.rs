//! Port of CoreAccountingTests/RecentDuplicateTests.swift: a new expense or income that repeats
//! what the owner wrote down in the last five minutes is shown to them before it is added.
#![allow(non_snake_case)]

mod common;

use common::*;
use core_accounting::operation_link::OperationLink;
use core_accounting::recent_duplicate::RecentDuplicate;
use core_kit::model::{Transaction, TransactionDraft, TransactionEntry, TransactionKind};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Instant, Uuid};

fn now() -> Instant {
    Instant::from_seconds(1_790_000_000)
}

struct Written {
    kind: TransactionKind,
    currency: CurrencyCode,
    seconds_ago: i64,
    external: Option<String>,
    deleted: bool,
    number: u64,
}

fn w(seconds_ago: i64) -> Written {
    Written {
        kind: TransactionKind::Expense,
        currency: CurrencyCode::rub(),
        seconds_ago,
        external: None,
        deleted: false,
        number: 1,
    }
}

fn written(amount: &str, spec: Written) -> TransactionEntry {
    let at = now().adding_seconds(-spec.seconds_ago);
    let total = m(amount);
    TransactionEntry {
        transaction: Transaction {
            id: id(spec.number),
            note: Some("coffee".into()),
            external_id: spec.external,
            created_at: at,
            updated_at: at,
            deleted_at: spec.deleted.then_some(at),
            ..Transaction::new(spec.kind, at, spec.currency, total)
        },
        parts: vec![part(id(spec.number + 100), total, None)],
    }
}

fn draft(amount: &str, kind: TransactionKind, currency: CurrencyCode) -> TransactionDraft {
    let mut draft = TransactionDraft { kind, currency, amount: m(amount), ..Default::default() };
    draft.normalize_single_part();
    draft
}

fn expense(amount: &str) -> TransactionDraft {
    draft(amount, TransactionKind::Expense, CurrencyCode::rub())
}

fn matched(d: &TransactionDraft, recent: &[TransactionEntry]) -> Option<Uuid> {
    RecentDuplicate::match_of(d, recent, now(), None).map(|e| e.id())
}

#[test]
fn theSameAmountWrittenMomentsAgoIsARepeat() {
    assert_eq!(matched(&expense("250"), &[written("250", w(120))]), Some(id(1)));
}

#[test]
fn anotherAmountIsNoRepeat() {
    assert_eq!(matched(&expense("251"), &[written("250", w(30))]), None);
}

#[test]
fn anotherCurrencyIsNoRepeat() {
    let recent = [written("250", Written { currency: CurrencyCode::usd(), ..w(30) })];
    assert_eq!(matched(&expense("250"), &recent), None);
}

#[test]
fn anotherKindIsNoRepeat() {
    let recent = [written("250", Written { kind: TransactionKind::Income, ..w(30) })];
    assert_eq!(matched(&expense("250"), &recent), None);
    assert!(matched(&draft("250", TransactionKind::Income, CurrencyCode::rub()), &recent).is_some());
}

/// Five minutes is the window: what was written exactly that long ago still counts, a second
/// longer does not.
#[test]
fn theWindowIsFiveMinutes() {
    assert_eq!(RecentDuplicate::WINDOW_SECONDS, 300);
    assert!(matched(&expense("250"), &[written("250", w(300))]).is_some());
    assert!(matched(&expense("250"), &[written("250", w(301))]).is_none());
}

/// What the app writes by itself — the fee of a transfer, the difference of a count — carries an
/// external id and is never the owner's repeat.
#[test]
fn whatTheAppWroteItselfIsNoRepeat() {
    let recent = [
        written("50", Written { external: Some("transfer:1:fee".into()), ..w(10) }),
        written("50", Written { external: Some("reconcile:1:2".into()), number: 2, ..w(20) }),
    ];
    assert_eq!(matched(&expense("50"), &recent), None);
}

#[test]
fn aDeletedOperationIsNoRepeat() {
    let recent = [written("250", Written { deleted: true, ..w(30) })];
    assert_eq!(matched(&expense("250"), &recent), None);
}

#[test]
fn theLatestOfSeveralIsTheOneNamed() {
    let recent = [
        written("250", Written { number: 1, ..w(200) }),
        written("250", Written { number: 2, ..w(20) }),
        written("250", Written { number: 3, ..w(100) }),
    ];
    assert_eq!(matched(&expense("250"), &recent), Some(id(2)));
}

/// A refund and money back repeat nothing: they are tied to what they take back.
#[test]
fn onlyAnExpenseOrAnIncomeIsAsked() {
    let recent = [
        written("250", Written { kind: TransactionKind::Refund, ..w(10) }),
        written("250", Written { kind: TransactionKind::Reimbursement, number: 2, ..w(10) }),
    ];
    assert_eq!(matched(&draft("250", TransactionKind::Refund, CurrencyCode::rub()), &recent), None);
    assert_eq!(matched(&draft("250", TransactionKind::Reimbursement, CurrencyCode::rub()), &recent), None);
}

/// «Провести» of a planned payment is the owner's own record of the money, though the app writes
/// it with a link to the payment: the rent marked as paid in Planning and typed in the line a
/// minute later is the same rent twice.
#[test]
fn aPaymentMarkedAsPaidIsTheOwnersOwn() {
    let payment = Uuid::parse("6F1C1D5E-0000-4000-8000-000000000001").unwrap();
    let link = OperationLink::Scheduled { payment_id: payment, due: DateOnly::new(2026, 9, 1) }.external_id();
    let recent = [written("30000", Written { external: Some(link), ..w(60) })];
    assert_eq!(matched(&expense("30000"), &recent), Some(id(1)));
}

/// A batch written afterwards: the same fare for three different days is no double press.
#[test]
fn theSameFareOnAnotherDayIsNoRepeatButTheSameDayIs() {
    let calendar = CalendarContext::utc();
    let recent = [written("120", w(30))];
    let mut yesterday = expense("120");
    yesterday.occurred_at = now().adding_seconds(-86_400);
    assert!(RecentDuplicate::match_of(&yesterday, &recent, now(), Some(&calendar)).is_none());
    // Without a calendar the day is not looked at, as before.
    assert!(RecentDuplicate::match_of(&yesterday, &recent, now(), None).is_some());
    let mut today = expense("120");
    today.occurred_at = now();
    assert_eq!(RecentDuplicate::match_of(&today, &recent, now(), Some(&calendar)).map(|e| e.id()), Some(id(1)));
}

#[test]
fn aZeroAmountRepeatsNothing() {
    let recent = [written("0", w(10))];
    assert_eq!(matched(&expense("0"), &recent), None);
    let _ = AmountE4::ZERO;
}
