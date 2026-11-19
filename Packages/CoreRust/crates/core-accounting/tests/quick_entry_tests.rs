//! Port of CoreAccountingTests/QuickEntryTests.swift: «Повторить вчера», «ой, 350», splitting by
//! dragging, moving an operation to another day and the evening reminder of lines for later.
#![allow(non_snake_case)]

use std::collections::HashSet;

use core_accounting::quick_entry::draft_reminder::DraftReminder;
use core_accounting::quick_entry::last_correction::{CorrectedAmount, CorrectionRefusal, CorrectionTarget};
use core_accounting::quick_entry::move_to_day::MoveToDay;
use core_accounting::quick_entry::repeat_day::RepeatDay;
use core_accounting::quick_entry::split_bar::SplitBar;
use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::kit::zone::Zone;
use core_kit::model::{
    PendingDraft, RateSource, ReimbursementStatus, Transaction, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Decimal, Instant, Uuid};

fn utc() -> CalendarContext {
    CalendarContext::utc()
}

fn e4(text: &str) -> AmountE4 {
    AmountE4::from_decimal(qdec(text)).unwrap()
}

fn qdec(text: &str) -> Decimal {
    text.parse::<Decimal>().unwrap()
}

fn qday(month: i64, day: i64) -> DateOnly {
    DateOnly::new(2026, month, day)
}

/// Options of [`entry_on`]; everything not named is the plain defaults of a ruble expense.
struct Q {
    hour: i64,
    minute: i64,
    kind: TransactionKind,
    currency: CurrencyCode,
    rate: Option<Decimal>,
    rate_source: Option<RateSource>,
    rubles: Option<&'static str>,
    external_id: Option<&'static str>,
    import_batch: Option<Uuid>,
    debt_id: Option<Uuid>,
    created_at: Option<Instant>,
    part_amounts: Option<Vec<&'static str>>,
    note: Option<&'static str>,
}

impl Default for Q {
    fn default() -> Self {
        Q {
            hour: 12,
            minute: 0,
            kind: TransactionKind::Expense,
            currency: CurrencyCode::rub(),
            rate: None,
            rate_source: None,
            rubles: None,
            external_id: None,
            import_batch: None,
            debt_id: None,
            created_at: None,
            part_amounts: None,
            note: None,
        }
    }
}

fn entry_on(amount: &'static str, date: DateOnly, q: Q) -> TransactionEntry {
    let moment = utc().moment(date, q.hour, q.minute);
    let id = Uuid::new_v4();
    let total = e4(amount);
    let base = Transaction::new(q.kind, moment, q.currency.clone(), total);
    let transaction = Transaction {
        id,
        rate: q.rate,
        rate_source: q.rate_source,
        amount_rub_e4: q.rubles.map(e4).unwrap_or(if q.currency == CurrencyCode::rub() {
            total
        } else {
            base.amount_rub_e4
        }),
        note: q.note.map(String::from),
        debt_id: q.debt_id,
        import_batch_id: q.import_batch,
        external_id: q.external_id.map(String::from),
        created_at: q.created_at.unwrap_or(moment),
        updated_at: q.created_at.unwrap_or(moment),
        ..base
    };
    let amounts = q.part_amounts.unwrap_or_else(|| vec![amount]);
    let shares: Vec<AmountE4> = amounts.iter().map(|a| e4(a)).collect();
    let ruble_shares = transaction.amount_rub_e4.allocated(&shares, total);
    let parts = shares
        .iter()
        .zip(ruble_shares)
        .map(|(share, rub)| TransactionPart {
            category_id: Some(Uuid::new_v4()),
            amount_rub_e4: rub,
            ..TransactionPart::new(id, *share)
        })
        .collect();
    TransactionEntry { transaction, parts }
}

fn plain(amount: &'static str, date: DateOnly) -> TransactionEntry {
    entry_on(amount, date, Q::default())
}

// MARK: repeat yesterday

fn proposals(
    entries: &[TransactionEntry],
    from: DateOnly,
    to: DateOnly,
) -> Vec<core_accounting::quick_entry::repeat_day::RepeatProposal> {
    RepeatDay::proposals(entries, from, to, &utc())
}

#[test]
fn onlyWhatWasWrittenByHandIsOffered() {
    let d = qday(10, 12);
    let hand = entry_on("250", d, Q { hour: 9, ..Default::default() });
    let planned = entry_on("999", d, Q { external_id: Some("sched:abc:2026-10-12"), ..Default::default() });
    let reconcile = entry_on("5", d, Q { external_id: Some("reconcile:x"), ..Default::default() });
    let imported = entry_on("70", d, Q { import_batch: Some(Uuid::new_v4()), ..Default::default() });
    let income = entry_on("5000", d, Q { kind: TransactionKind::Income, ..Default::default() });
    let refund = entry_on("300", d, Q { kind: TransactionKind::Refund, ..Default::default() });
    let debt = entry_on("800", d, Q { debt_id: Some(Uuid::new_v4()), ..Default::default() });
    let mut deleted = plain("40", d);
    deleted.transaction.deleted_at = Some(Instant::now());
    let mut goal = plain("1000", d);
    goal.parts[0].goal_id = Some(Uuid::new_v4());
    let all = [hand.clone(), planned, reconcile, imported, income, refund, debt, deleted, goal];
    let found = proposals(&all, d, qday(10, 13));
    assert_eq!(found.iter().map(|p| p.id).collect::<Vec<_>>(), vec![hand.transaction.id]);
}

#[test]
fn theDraftIsTheSameOperationOnTheNewDayAtTheSameTime() {
    let source = entry_on("250", qday(10, 12), Q { hour: 9, minute: 41, note: Some("кофе"), ..Default::default() });
    let proposal = proposals(std::slice::from_ref(&source), qday(10, 12), qday(10, 13)).remove(0);
    assert!(proposal.is_selected);
    let draft = proposal.draft;
    assert_eq!(utc().day_of(draft.occurred_at), qday(10, 13));
    assert_eq!(utc().time_of_day(draft.occurred_at), TimeOfDay::new(9, 41));
    assert_eq!(draft.amount, e4("250"));
    assert_eq!(draft.note.as_deref(), Some("кофе"));
    assert_eq!(draft.parts.len(), 1);
    assert_eq!(draft.parts[0].amount, e4("250"));
    assert_eq!(draft.parts[0].category_id, source.parts[0].category_id);
    assert!(draft.is_balanced());
}

#[test]
fn theRateAndTheAccountLegAreLeftForTheNewDay() {
    let mut source = entry_on(
        "20",
        qday(10, 12),
        Q {
            currency: CurrencyCode::usd(),
            rate: Some(Decimal::from(90)),
            rate_source: Some(RateSource::Manual),
            rubles: Some("1800"),
            ..Default::default()
        },
    );
    source.transaction.account_currency = Some(CurrencyCode::rub());
    source.transaction.account_amount_e4 = Some(e4("1800"));
    let draft = proposals(&[source], qday(10, 12), qday(10, 13)).remove(0).draft;
    assert_eq!(draft.currency, CurrencyCode::usd());
    assert_eq!(draft.rate, None);
    assert_eq!(draft.rate_source, None);
    assert_eq!(draft.account_amount, None);
    assert_eq!(draft.cashback, None);
}

#[test]
fn aSplitKeepsItsParts() {
    let source = entry_on("1000", qday(10, 12), Q { part_amounts: Some(vec!["600", "400"]), ..Default::default() });
    let draft = proposals(std::slice::from_ref(&source), qday(10, 12), qday(10, 13)).remove(0).draft;
    assert_eq!(draft.parts.iter().map(|p| p.amount).collect::<Vec<_>>(), vec![e4("600"), e4("400")]);
    assert_eq!(draft.parts.iter().map(|p| p.id).collect::<HashSet<_>>().len(), 2);
    assert!(!draft.parts.iter().any(|p| p.id == source.parts[0].id));
    assert!(draft.is_balanced());
}

#[test]
fn theOtherDaysAreNotOffered() {
    let before = plain("1", qday(10, 11));
    let after = plain("2", qday(10, 13));
    assert!(proposals(&[before, after], qday(10, 12), qday(10, 13)).is_empty());
}

#[test]
fn theProposalsAreOldestFirst() {
    let late = entry_on("2", qday(10, 12), Q { hour: 20, ..Default::default() });
    let early = entry_on("1", qday(10, 12), Q { hour: 8, ..Default::default() });
    let found = proposals(&[late.clone(), early.clone()], qday(10, 12), qday(10, 13));
    assert_eq!(found.iter().map(|p| p.id).collect::<Vec<_>>(), vec![early.transaction.id, late.transaction.id]);
}

#[test]
fn theDayIsThatOfTheZoneTheOperationWasRecordedIn() {
    // 21:30 UTC is already the next day in Bali (UTC+8).
    let mut bali = entry_on("500", qday(10, 12), Q { hour: 21, minute: 30, ..Default::default() });
    bali.transaction.time_zone_id = Some("Asia/Makassar".into());
    let found = proposals(std::slice::from_ref(&bali), qday(10, 13), qday(10, 14));
    let draft = found[0].draft.clone();
    let zone = CalendarContext::in_zone(Zone::from_identifier("Asia/Makassar").unwrap());
    assert_eq!(zone.day_of(draft.occurred_at), qday(10, 14));
    assert_eq!(zone.time_of_day(draft.occurred_at), TimeOfDay::new(5, 30));
    assert!(proposals(&[bali], qday(10, 12), qday(10, 14)).is_empty());
}

// MARK: oops: which operation, which amount

fn now() -> Instant {
    utc().moment(qday(10, 14), 12, 0)
}

fn recent_id(target: CorrectionTarget) -> Option<Uuid> {
    match target {
        CorrectionTarget::Recent(e) => Some(e.transaction.id),
        _ => None,
    }
}

#[test]
fn theLastWrittenWinsByTheTimeItWasWritten() {
    // An older operation by date, written later.
    let by_date = entry_on("1", qday(10, 14), Q { created_at: Some(now().adding_seconds(-600)), ..Default::default() });
    let by_writing =
        entry_on("2", qday(10, 1), Q { created_at: Some(now().adding_seconds(-60)), ..Default::default() });
    let found = CorrectionTarget::find(&[by_date, by_writing.clone()], now());
    assert_eq!(recent_id(found), Some(by_writing.transaction.id));
}

#[test]
fn anOldWritingIsAskedAbout() {
    let old = entry_on("1", qday(10, 13), Q { created_at: Some(now().adding_seconds(-3_601)), ..Default::default() });
    match CorrectionTarget::find(std::slice::from_ref(&old), now()) {
        CorrectionTarget::Stale(found) => assert_eq!(found.transaction.id, old.transaction.id),
        other => panic!("not stale: {other:?}"),
    }
    let fresh = entry_on("1", qday(10, 13), Q { created_at: Some(now().adding_seconds(-3_599)), ..Default::default() });
    assert!(matches!(CorrectionTarget::find(&[fresh], now()), CorrectionTarget::Recent(_)));
}

#[test]
fn whatTheApplicationWroteIsNotWhatTheOwnerMeans() {
    let at = Some(now());
    let planned = entry_on("1", qday(10, 14), Q { external_id: Some("sched:x"), created_at: at, ..Default::default() });
    let imported =
        entry_on("1", qday(10, 14), Q { import_batch: Some(Uuid::new_v4()), created_at: at, ..Default::default() });
    let mut deleted = entry_on("1", qday(10, 14), Q { created_at: at, ..Default::default() });
    deleted.transaction.deleted_at = Some(now());
    assert!(matches!(CorrectionTarget::find(&[planned, imported, deleted], now()), CorrectionTarget::None));
    assert!(matches!(CorrectionTarget::find(&[], now()), CorrectionTarget::None));
}

#[test]
fn anIncomeCanBeCorrectedToo() {
    let income = entry_on(
        "5000",
        qday(10, 14),
        Q { kind: TransactionKind::Income, created_at: Some(now()), ..Default::default() },
    );
    assert!(matches!(CorrectionTarget::find(&[income], now()), CorrectionTarget::Recent(_)));
}

fn apply(entry: &TransactionEntry, amount: i64) -> Result<TransactionEntry, CorrectionRefusal> {
    CorrectedAmount::apply(entry, Decimal::from(amount), None, None, &HashSet::new(), now())
}

#[test]
fn theAmountChangesAndNothingElse() {
    let source = entry_on("250", qday(10, 14), Q { note: Some("кофе"), ..Default::default() });
    let fixed = apply(&source, 350).unwrap();
    assert_eq!(fixed.transaction.amount_e4, e4("350"));
    assert_eq!(fixed.transaction.amount_rub_e4, e4("350"));
    assert_eq!(fixed.parts[0].amount_e4, e4("350"));
    assert_eq!(fixed.parts[0].amount_rub_e4, e4("350"));
    assert_eq!(fixed.transaction.note.as_deref(), Some("кофе"));
    assert_eq!(fixed.transaction.updated_at, now());
    assert_eq!(fixed.parts[0].category_id, source.parts[0].category_id);
    assert!(fixed.is_balanced());
}

#[test]
fn theFormulaIsKept() {
    let source = plain("250", qday(10, 14));
    let fixed = CorrectedAmount::apply(&source, Decimal::from(800), None, Some("(1000+600)/2"), &HashSet::new(), now())
        .unwrap();
    assert_eq!(fixed.transaction.amount_expr.as_deref(), Some("(1000+600)/2"));
}

#[test]
fn aSplitKeepsItsProportions() {
    let source = entry_on("1000", qday(10, 14), Q { part_amounts: Some(vec!["600", "400"]), ..Default::default() });
    let fixed = apply(&source, 500).unwrap();
    assert_eq!(fixed.parts.iter().map(|p| p.amount_e4).collect::<Vec<_>>(), vec![e4("300"), e4("200")]);
    assert!(fixed.is_balanced());
}

#[test]
fn rubleSharesStillAddUpToTheOperationWithAnOddCount() {
    let source = entry_on("30", qday(10, 14), Q { part_amounts: Some(vec!["10", "10", "10"]), ..Default::default() });
    let fixed = CorrectedAmount::apply(&source, qdec("100.01"), None, None, &HashSet::new(), now()).unwrap();
    assert_eq!(AmountE4::sum(fixed.parts.iter().map(|p| p.amount_e4)), fixed.transaction.amount_e4);
    assert_eq!(AmountE4::sum(fixed.parts.iter().map(|p| p.amount_rub_e4)), fixed.transaction.amount_rub_e4);
    assert!(fixed.parts.iter().all(|p| p.amount_e4 > AmountE4::ZERO));
}

fn usd(rate: Option<i64>, source: Option<RateSource>) -> TransactionEntry {
    entry_on(
        "20",
        qday(10, 14),
        Q {
            currency: CurrencyCode::usd(),
            rate: rate.map(Decimal::from),
            rate_source: source,
            rubles: Some("1800"),
            ..Default::default()
        },
    )
}

#[test]
fn aForeignAmountIsPricedByTheRateItHas() {
    let source = usd(Some(90), Some(RateSource::Manual));
    let fixed = apply(&source, 30).unwrap();
    assert_eq!(fixed.transaction.amount_e4, e4("30"));
    assert_eq!(fixed.transaction.amount_rub_e4, e4("2700"));
    assert_eq!(fixed.transaction.rate, Some(Decimal::from(90)));
    assert_eq!(fixed.transaction.rate_source, Some(RateSource::Manual));
    assert_eq!(fixed.parts[0].amount_rub_e4, e4("2700"));
}

#[test]
fn withoutARateTheCostOfAUnitPricesIt() {
    let fixed = apply(&usd(None, None), 10).unwrap();
    assert_eq!(fixed.transaction.amount_rub_e4, e4("900"));
}

#[test]
fn aChargeInRublesOnTheAccountFollows() {
    let mut source = usd(Some(90), None);
    source.transaction.account_currency = Some(CurrencyCode::rub());
    source.transaction.account_amount_e4 = Some(e4("1800"));
    assert_eq!(apply(&source, 30).unwrap().transaction.account_amount_e4, Some(e4("2700")));
}

#[test]
fn aChargeInTheOperationsOwnCurrencyFollowsToo() {
    let mut source = usd(Some(90), None);
    source.transaction.account_currency = Some(CurrencyCode::usd());
    source.transaction.account_amount_e4 = Some(e4("20"));
    assert_eq!(apply(&source, 25).unwrap().transaction.account_amount_e4, Some(e4("25")));
}

#[test]
fn theBanksFigureForAnotherCurrencyIsNeverGuessed() {
    let mut source = usd(Some(90), None);
    source.transaction.account_currency = Some(CurrencyCode::eur());
    source.transaction.account_amount_e4 = Some(e4("18"));
    assert_eq!(apply(&source, 30), Err(CorrectionRefusal::AccountAmountUnknown));
}

#[test]
fn refusals() {
    let source = plain("250", qday(10, 14));
    assert_eq!(apply(&source, 0), Err(CorrectionRefusal::NotAnAmount));
    assert_eq!(apply(&source, -5), Err(CorrectionRefusal::NotAnAmount));
    assert_eq!(
        CorrectedAmount::apply(&source, Decimal::from(5), Some(&CurrencyCode::usd()), None, &HashSet::new(), now()),
        Err(CorrectionRefusal::OtherCurrency)
    );
    let mut no_rate = entry_on("20", qday(10, 14), Q { currency: CurrencyCode::usd(), ..Default::default() });
    no_rate.transaction.amount_rub_e4 = AmountE4::ZERO;
    assert_eq!(apply(&no_rate, 5), Err(CorrectionRefusal::NoRate));
    assert_eq!(
        CorrectedAmount::apply(&source, qdec("1000000000000.5"), None, None, &HashSet::new(), now()),
        Err(CorrectionRefusal::NotAnAmount)
    );
}

#[test]
fn whatMovesADebtOrASettlementIsNotCorrectedQuietly() {
    let debt_payment = entry_on("800", qday(10, 14), Q { debt_id: Some(Uuid::new_v4()), ..Default::default() });
    assert_eq!(apply(&debt_payment, 5), Err(CorrectionRefusal::DebtOperation));
    let mut on_credit = plain("800", qday(10, 14));
    on_credit.transaction.credit_debt_id = Some(Uuid::new_v4());
    assert_eq!(apply(&on_credit, 5), Err(CorrectionRefusal::DebtOperation));
    let money_back = entry_on("800", qday(10, 14), Q { kind: TransactionKind::Reimbursement, ..Default::default() });
    assert_eq!(apply(&money_back, 5), Err(CorrectionRefusal::MoneyBack));
    let mut refund = entry_on("300", qday(10, 14), Q { kind: TransactionKind::Refund, ..Default::default() });
    refund.parts[0].refund_of_part_id = Some(Uuid::new_v4());
    assert_eq!(apply(&refund, 5), Err(CorrectionRefusal::SettledParts));
    let mut returned = plain("300", qday(10, 14));
    returned.parts[0].reimbursable = true;
    returned.parts[0].reimbursement_status = Some(ReimbursementStatus::Returned);
    assert_eq!(apply(&returned, 5), Err(CorrectionRefusal::SettledParts));
    returned.parts[0].reimbursement_status = Some(ReimbursementStatus::WrittenOff);
    assert_eq!(apply(&returned, 5), Err(CorrectionRefusal::SettledParts));
}

#[test]
fn aPartSomethingLeansOnIsRefused() {
    let source = plain("300", qday(10, 14));
    let leaned: HashSet<Uuid> = HashSet::from([source.parts[0].id]);
    assert_eq!(
        CorrectedAmount::apply(&source, Decimal::from(5), None, None, &leaned, now()),
        Err(CorrectionRefusal::PartsLeanedOn)
    );
    assert_ne!(
        CorrectedAmount::apply(&source, Decimal::from(5), None, None, &HashSet::from([Uuid::new_v4()]), now()),
        Err(CorrectionRefusal::PartsLeanedOn)
    );
}

#[test]
fn aPartPaidForSomebodyWhoHasNotPaidBackIsCorrected() {
    let mut source = plain("300", qday(10, 14));
    source.parts[0].reimbursable = true;
    source.parts[0].reimbursement_status = Some(ReimbursementStatus::Expected);
    assert_eq!(apply(&source, 350).unwrap().parts[0].amount_e4, e4("350"));
}

#[test]
fn theSameCurrencyNamedIsFine() {
    let source = plain("250", qday(10, 14));
    assert!(
        CorrectedAmount::apply(&source, Decimal::from(5), Some(&CurrencyCode::rub()), None, &HashSet::new(), now())
            .is_ok()
    );
}

// MARK: splitting by dragging

fn bar(total: &str) -> SplitBar {
    SplitBar::new(e4(total)).unwrap()
}

#[test]
fn aBorderStopsAtEveryTenRubles() {
    let bar = bar("2340");
    assert_eq!(bar.step, e4("10"));
    assert_eq!(bar.snapped(e4("1234")), e4("1230"));
    assert_eq!(bar.snapped(e4("1235")), e4("1240"));
    assert_eq!(bar.snapped(e4("1236")), e4("1240"));
}

#[test]
fn theBorderStaysInsideTheBar() {
    let bar = bar("2340");
    assert_eq!(bar.snapped(AmountE4::ZERO), e4("10"));
    assert_eq!(bar.snapped(e4("-50")), e4("10"));
    assert_eq!(bar.snapped(e4("2340")), e4("2330"));
    assert_eq!(bar.snapped(e4("9999")), e4("2330"));
}

#[test]
fn theFractionGivesTwoPartsThatAddUp() {
    let bar = bar("2340");
    let halves = bar.parts_at_fraction(qdec("0.5"));
    assert_eq!(halves.0, e4("1170"));
    assert_eq!(halves.1, e4("1170"));
    let third = bar.parts_at_fraction(qdec("0.3333"));
    assert_eq!(third.0 + third.1, e4("2340"));
    assert_eq!(bar.parts_at_fraction(Decimal::from(-1)).0, e4("10"));
    assert_eq!(bar.parts_at_fraction(Decimal::from(7)).1, e4("10"));
}

#[test]
fn theRemainderOfAnOddTotalIsInTheLastPart() {
    let parts = bar("2345.67").parts_at_fraction(qdec("0.5"));
    assert_eq!(parts.0, e4("1170"));
    assert_eq!(parts.1, e4("1175.67"));
}

#[test]
fn aSmallBarHasFinerStops() {
    assert_eq!(bar("10").step, e4("1"));
    assert_eq!(bar("1").step, e4("0.01"));
    assert_eq!(bar("10.01").step, e4("10"));
    assert!(SplitBar::new(e4("0.01")).is_none());
    assert!(SplitBar::new(AmountE4::ZERO).is_none());
}

#[test]
fn theExactAmountIsTypedToTheKopek() {
    let bar = bar("2340");
    let parts = bar.parts_exact_first(e4("1234.56")).unwrap();
    assert_eq!(parts.0, e4("1234.56"));
    assert_eq!(parts.1, e4("1105.44"));
    assert!(bar.parts_exact_first(AmountE4::ZERO).is_none());
    assert!(bar.parts_exact_first(e4("2340")).is_none());
    assert!(bar.parts_exact_first(e4("-1")).is_none());
}

#[test]
fn severalBordersMakePartsThatAddUp() {
    let bar = bar("2340");
    let parts = bar.parts_at_fractions(&[qdec("0.25"), qdec("0.5"), qdec("0.9")]).unwrap();
    assert_eq!(parts.len(), 4);
    assert_eq!(AmountE4::sum(parts.iter().copied()), e4("2340"));
    assert!(parts.iter().all(|p| *p >= e4("10")));
    assert!(parts[..parts.len() - 1].iter().all(|p| p.raw % e4("10").raw == 0));
}

#[test]
fn bordersThatMeetAreMovedApart() {
    let bar = bar("100");
    let parts = bar.parts_at_fractions(&[qdec("0.5"), qdec("0.5"), qdec("0.5")]).unwrap();
    assert_eq!(parts.len(), 4);
    assert_eq!(AmountE4::sum(parts.iter().copied()), e4("100"));
    assert!(parts.iter().all(|p| *p >= e4("10")));
}

#[test]
fn bordersAtTheEndAreMovedBack() {
    let bar = bar("100");
    let parts = bar.parts_at_fractions(&[Decimal::from(1), Decimal::from(1)]).unwrap();
    assert_eq!(parts.len(), 3);
    assert_eq!(AmountE4::sum(parts.iter().copied()), e4("100"));
    assert!(parts.iter().all(|p| *p >= e4("10")));
}

#[test]
fn thereIsNoRoomForMoreThanTheStepsAllow() {
    let bar = bar("30");
    assert_eq!(bar.parts_at_fractions(&[qdec("0.3"), qdec("0.6")]).map(|p| p.len()), Some(3));
    assert_eq!(bar.parts_at_fractions(&[qdec("0.2"), qdec("0.4"), qdec("0.6")]), None);
    assert_eq!(bar.parts_at_fractions(&[]), Some(vec![e4("30")]));
}

#[test]
fn manyTotalsAlwaysSplitToTheUnit() {
    for fraction in ["0", "0.01", "0.2", "0.5", "0.77", "0.99", "1"] {
        let fraction = qdec(fraction);
        let mut raw: i64 = 200_000;
        while raw <= 3_000_000_000 {
            if let Some(bar) = SplitBar::new(AmountE4::new(raw)) {
                let parts = bar.parts_at_fraction(fraction);
                assert_eq!(parts.0 + parts.1, bar.total, "fraction {fraction}, raw {raw}");
                assert!(parts.0 > AmountE4::ZERO && parts.1 > AmountE4::ZERO, "fraction {fraction}, raw {raw}");
            }
            raw += 7_777_777;
        }
    }
}

// MARK: moving an operation to another day

fn today() -> DateOnly {
    qday(10, 14)
}

fn moved(date: DateOnly, hour: i64, minute: i64, currency: CurrencyCode, source: Option<RateSource>) -> Transaction {
    let foreign = currency != CurrencyCode::rub();
    entry_on(
        "3500",
        date,
        Q {
            hour,
            minute,
            currency,
            rate: foreign.then(|| Decimal::from(90)),
            rate_source: source,
            rubles: foreign.then_some("315000"),
            ..Default::default()
        },
    )
    .transaction
}

fn usual(date: DateOnly) -> Transaction {
    moved(date, 19, 45, CurrencyCode::rub(), None)
}

#[test]
fn theClockTimeStaysOnTheNewDay() {
    let plan = MoveToDay::plan(&usual(qday(10, 13)), qday(10, 12), today(), &utc()).unwrap();
    assert_eq!(utc().day_of(plan.occurred_at), qday(10, 12));
    assert_eq!(utc().time_of_day(plan.occurred_at), TimeOfDay::new(19, 45));
    assert_eq!(plan.from_day, qday(10, 13));
    assert_eq!(plan.to_day, qday(10, 12));
}

#[test]
fn theSameDayIsNoMove() {
    assert!(MoveToDay::plan(&usual(qday(10, 13)), qday(10, 13), today(), &utc()).is_none());
}

#[test]
fn aMonthChangeIsReported() {
    let across = MoveToDay::plan(&usual(qday(10, 1)), qday(9, 30), today(), &utc()).unwrap();
    assert!(across.changes_month);
    let within = MoveToDay::plan(&usual(qday(10, 5)), qday(10, 4), today(), &utc()).unwrap();
    assert!(!within.changes_month);
}

#[test]
fn theBanksRateIsReplacedButAHandTypedOneStays() {
    let plan = |source: RateSource| {
        MoveToDay::plan(&moved(qday(10, 13), 19, 45, CurrencyCode::usd(), Some(source)), qday(10, 12), today(), &utc())
            .unwrap()
    };
    assert!(plan(RateSource::Cbr).needs_rate_of_new_day);
    assert!(!plan(RateSource::Manual).needs_rate_of_new_day);
    assert!(!plan(RateSource::Imported).needs_rate_of_new_day);
    let rubles = MoveToDay::plan(&usual(qday(10, 13)), qday(10, 12), today(), &utc()).unwrap();
    assert!(!rubles.needs_rate_of_new_day);
}

#[test]
fn aDayAfterTodayIsAhead() {
    let ahead = MoveToDay::plan(&usual(qday(10, 13)), qday(10, 20), today(), &utc()).unwrap();
    assert!(ahead.is_ahead);
    let on_today = MoveToDay::plan(&usual(qday(10, 13)), today(), today(), &utc()).unwrap();
    assert!(!on_today.is_ahead);
}

#[test]
fn theClockOfTheRecordingZoneIsKept() {
    let mut bali = moved(qday(10, 13), 15, 30, CurrencyCode::rub(), None); // 23:30 in Bali
    bali.time_zone_id = Some("Asia/Makassar".into());
    let plan = MoveToDay::plan(&bali, qday(10, 12), today(), &utc()).unwrap();
    let zone = CalendarContext::in_zone(Zone::from_identifier("Asia/Makassar").unwrap());
    assert_eq!(zone.day_of(plan.occurred_at), qday(10, 12));
    assert_eq!(zone.time_of_day(plan.occurred_at), TimeOfDay::new(23, 30));
}

// MARK: lines for later

fn draft(text: &str, at: Instant, resolved: bool) -> PendingDraft {
    PendingDraft { id: Uuid::new_v4(), text: text.into(), created_at: at, resolved_at: resolved.then_some(at) }
}

fn at(day: DateOnly, hour: i64, minute: i64) -> Instant {
    utc().moment(day, hour, minute)
}

#[test]
fn theRowAppearsFromNineInTheEvening() {
    let morning = at(qday(10, 14), 9, 0);
    let drafts = [draft("а", morning, false), draft("б", morning.adding_seconds(60), false)];
    assert!(DraftReminder::line(&drafts, at(qday(10, 14), 20, 59), &utc()).is_none());
    assert_eq!(DraftReminder::line(&drafts, at(qday(10, 14), 21, 0), &utc()).map(|l| l.count), Some(2));
    assert_eq!(DraftReminder::line(&drafts, at(qday(10, 14), 23, 59), &utc()).map(|l| l.count), Some(2));
}

#[test]
fn resolvedLinesAreNotCounted() {
    let morning = at(qday(10, 14), 9, 0);
    let drafts = [draft("а", morning, false), draft("б", morning, true)];
    let late = at(qday(10, 14), 22, 0);
    assert_eq!(DraftReminder::line(&drafts, late, &utc()).map(|l| l.count), Some(1));
    assert!(DraftReminder::line(&drafts[1..], late, &utc()).is_none());
    assert!(DraftReminder::line(&[], late, &utc()).is_none());
}

#[test]
fn waitingLinesAreOldestFirst() {
    let base = at(qday(10, 14), 9, 0);
    let late = draft("поздно", base.adding_seconds(100), false);
    let early = draft("рано", base, false);
    let texts: Vec<String> = DraftReminder::waiting(&[late, early]).into_iter().map(|d| d.text).collect();
    assert_eq!(texts, vec!["рано", "поздно"]);
}

#[test]
fn theNextReminderIsTheNext9pm() {
    assert_eq!(DraftReminder::next_fire(at(qday(10, 14), 9, 0), &utc()), at(qday(10, 14), 21, 0));
    assert_eq!(DraftReminder::next_fire(at(qday(10, 14), 21, 0), &utc()), at(qday(10, 15), 21, 0));
    assert_eq!(DraftReminder::next_fire(at(qday(10, 14), 23, 30), &utc()), at(qday(10, 15), 21, 0));
}

#[test]
fn theReminderCrossesTheEndOfAMonth() {
    assert_eq!(DraftReminder::next_fire(at(qday(10, 31), 22, 0), &utc()), at(qday(11, 1), 21, 0));
}
