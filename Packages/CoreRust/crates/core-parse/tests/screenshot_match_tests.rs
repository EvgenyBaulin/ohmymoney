//! A bank screenshot against the operations of one account.
#![allow(non_snake_case)]

use std::sync::LazyLock;

use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::kit::zone::Zone;
use core_kit::model::{TransactionDraft, TransactionKind, Transfer};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Instant, Uuid};
use core_parse::screenshot_match::{ScreenshotCandidate, ScreenshotMatch, ScreenshotProposal, ScreenshotQuery};

static ACCOUNT: LazyLock<Uuid> = LazyLock::new(Uuid::new_v4);

fn day() -> DateOnly {
    DateOnly::new(2026, 9, 15)
}

fn candidate_on(amount: i64, hours: i64, account: Uuid, currency: CurrencyCode) -> ScreenshotCandidate {
    ScreenshotCandidate::new(
        Uuid::new_v4(),
        account,
        TransactionKind::Expense,
        currency,
        AmountE4::whole(amount),
        CalendarContext::utc().start_of_day(day()).adding_seconds(hours * 3_600),
    )
}

fn candidate(amount: i64, hours: i64) -> ScreenshotCandidate {
    candidate_on(amount, hours, *ACCOUNT, CurrencyCode::rub())
}

fn query(kind: TransactionKind, account_id: Uuid, time: Option<TimeOfDay>) -> ScreenshotQuery {
    ScreenshotQuery {
        amount: AmountE4::whole(1_000),
        kind,
        currency: CurrencyCode::rub(),
        account_id,
        day: day(),
        time,
    }
}

fn matched(candidates: &[ScreenshotCandidate]) -> ScreenshotProposal {
    ScreenshotMatch::propose(
        &query(TransactionKind::Expense, *ACCOUNT, Some(TimeOfDay::new(12, 0))),
        candidates,
        &CalendarContext::utc(),
    )
}

#[test]
fn exactWinsEvenWhenASimilarCandidateIsCloserInTime() {
    let exact = candidate(1_000, 9);
    let similar = candidate(1_001, 12);
    let proposal = matched(&[similar, exact.clone()]);
    assert_eq!(proposal.matches, vec![exact]);
    assert!(!proposal.is_similar);
}

#[test]
fn fallbackIncludesFivePercentAndTwentyFourHoursButNotBeyond() {
    let limit = candidate(1_050, 36);
    let too_far = candidate(1_000, 37);
    let wrong_sum = candidate(1_051, 12);
    let wrong_account = candidate_on(1_000, 12, Uuid::new_v4(), CurrencyCode::rub());
    let wrong_currency = candidate_on(1_000, 12, *ACCOUNT, CurrencyCode::usd());
    let proposal = matched(&[limit.clone(), too_far, wrong_sum, wrong_account.clone(), wrong_currency.clone()]);
    assert_eq!(proposal.matches, vec![limit]);
    assert!(proposal.is_similar);
    assert!(matched(&[wrong_account, wrong_currency]).matches.is_empty());
}

#[test]
fn sameAmountOnTheNextDayIsOnlyASuggestion() {
    let other_day = candidate(1_000, 25);
    assert!(matched(std::slice::from_ref(&other_day)).is_similar);
    assert_eq!(matched(std::slice::from_ref(&other_day)).matches, vec![other_day]);
}

#[test]
fn aDateWithoutAClockCanMatchExactlyButCannotEstablishTwentyFourHours() {
    let similar = candidate(1_050, 12);
    let exact = candidate(1_000, 12);
    let propose = |candidates: &[ScreenshotCandidate]| {
        ScreenshotMatch::propose(&query(TransactionKind::Expense, *ACCOUNT, None), candidates, &CalendarContext::utc())
    };
    assert!(propose(std::slice::from_ref(&similar)).matches.is_empty());
    assert_eq!(propose(&[similar, exact.clone()]).matches, vec![exact]);
}

#[test]
fn deletedEntriesStayOutAndBothSidesOfATransferCanBeFound() {
    let utc = CalendarContext::utc();
    let mut draft = TransactionDraft {
        occurred_at: utc.start_of_day(day()),
        amount: AmountE4::whole(1_000),
        payment_method_id: Some(*ACCOUNT),
        ..TransactionDraft::default()
    };
    draft.normalize_single_part();
    let mut entry = draft.materialize(Uuid::new_v4(), Instant::now(), &Zone::utc(), &|a| Ok(a)).expect("an entry");
    entry.transaction.deleted_at = Some(Instant::now());
    let destination = Uuid::new_v4();
    let transfer = Transfer {
        occurred_at: utc.moment(day(), 12, 0),
        from_account_id: *ACCOUNT,
        from_currency: CurrencyCode::rub(),
        from_amount_e4: AmountE4::whole(1_000),
        to_account_id: destination,
        to_currency: CurrencyCode::rub(),
        to_amount_e4: AmountE4::whole(1_000),
        ..Transfer::default()
    };
    let candidates = ScreenshotMatch::candidates(&[entry], std::slice::from_ref(&transfer));
    assert_eq!(candidates.len(), 2);
    assert_eq!(matched(&candidates).matches.first().map(|c| c.id), Some(transfer.id));
    assert_eq!(matched(&candidates).matches.first().map(|c| c.is_transfer), Some(true));
    let incoming = ScreenshotMatch::propose(&query(TransactionKind::Income, destination, None), &candidates, &utc);
    assert_eq!(incoming.matches.first().map(|c| c.id), Some(transfer.id));
}
