//! A recognised purchase against the operations of the books, and «Дополнить».
#![allow(non_snake_case)]

use std::collections::HashSet;
use std::sync::LazyLock;

use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::kit::zone::Zone;
use core_kit::model::{PaymentCard, Transaction, TransactionEntry, TransactionKind, TransactionPart};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Instant, Uuid};
use core_parse::screenshot_match::{ScreenshotCandidate, ScreenshotMatch, ScreenshotQuery};
use core_parse::shared_import::*;

static ACCOUNT: LazyLock<Uuid> = LazyLock::new(Uuid::new_v4);
static OTHER_ACCOUNT: LazyLock<Uuid> = LazyLock::new(Uuid::new_v4);

fn day() -> DateOnly {
    DateOnly::new(2026, 9, 15)
}

fn calendar() -> CalendarContext {
    CalendarContext::utc()
}

fn at_on(hour: i64, minute: i64, day_offset: i64) -> Instant {
    calendar().moment(calendar().adding_days(day_offset, day()), hour, minute)
}

fn at(hour: i64, minute: i64) -> Instant {
    at_on(hour, minute, 0)
}

fn timeless(day_offset: i64) -> Instant {
    calendar().noon(calendar().adding_days(day_offset, day()))
}

struct Spec {
    amount: i64,
    moment: Option<Instant>,
    account: Uuid,
    currency: CurrencyCode,
    kind: TransactionKind,
    charged: Option<(CurrencyCode, i64)>,
    transfer: bool,
    note: Option<&'static str>,
}

fn spec(amount: i64) -> Spec {
    Spec {
        amount,
        moment: None,
        account: *ACCOUNT,
        currency: CurrencyCode::rub(),
        kind: TransactionKind::Expense,
        charged: None,
        transfer: false,
        note: None,
    }
}

impl Spec {
    fn at(mut self, moment: Instant) -> Self {
        self.moment = Some(moment);
        self
    }
    fn account(mut self, account: Uuid) -> Self {
        self.account = account;
        self
    }
    fn currency(mut self, currency: CurrencyCode) -> Self {
        self.currency = currency;
        self
    }
    fn kind(mut self, kind: TransactionKind) -> Self {
        self.kind = kind;
        self
    }
    fn charged(mut self, currency: CurrencyCode, amount: i64) -> Self {
        self.charged = Some((currency, amount));
        self
    }
    fn transfer(mut self) -> Self {
        self.transfer = true;
        self
    }
    fn note(mut self, note: &'static str) -> Self {
        self.note = Some(note);
        self
    }
    fn build(self) -> ScreenshotCandidate {
        ScreenshotCandidate {
            is_transfer: self.transfer,
            charged_amount: self.charged.as_ref().map(|c| AmountE4::whole(c.1)),
            charged_currency: self.charged.map(|c| c.0),
            note: self.note.map(String::from),
            ..ScreenshotCandidate::new(
                Uuid::new_v4(),
                self.account,
                self.kind,
                self.currency,
                AmountE4::whole(self.amount),
                self.moment.unwrap_or_else(|| timeless(0)),
            )
        }
    }
}

fn candidate(amount: i64) -> ScreenshotCandidate {
    spec(amount).build()
}

fn item_with(
    amount: i64,
    time: Option<TimeOfDay>,
    currency: CurrencyCode,
    account: Option<Uuid>,
) -> RecognizedPurchase {
    RecognizedPurchase {
        currency,
        time,
        merchant: Some("Кофейня".into()),
        account_id: account,
        ..RecognizedPurchase::new(AmountE4::whole(amount), day())
    }
}

fn item() -> RecognizedPurchase {
    item_with(1_000, None, CurrencyCode::rub(), Some(*ACCOUNT))
}

fn item_at(hour: i64, minute: i64) -> RecognizedPurchase {
    item_with(1_000, Some(TimeOfDay::new(hour, minute)), CurrencyCode::rub(), Some(*ACCOUNT))
}

fn propose_holding(item: &RecognizedPurchase, candidates: &[ScreenshotCandidate], holding: &[Uuid]) -> ImportProposal {
    ImportMatch::propose(item, candidates, &holding.iter().copied().collect(), &calendar())
}

fn propose(item: &RecognizedPurchase, candidates: &[ScreenshotCandidate]) -> ImportProposal {
    propose_holding(item, candidates, &[])
}

fn one(candidate: &ScreenshotCandidate, is_similar: bool) -> ImportMatchOutcome {
    ImportMatchOutcome::One { candidate: candidate.clone(), is_similar }
}

fn several(candidates: &[&ScreenshotCandidate], is_similar: bool) -> ImportMatchOutcome {
    ImportMatchOutcome::Several { candidates: candidates.iter().map(|c| (*c).clone()).collect(), is_similar }
}

fn create_new(confirmed_duplicate: bool, confirmed_other_account: bool) -> ImportChoice {
    ImportChoice::CreateNew { confirmed_duplicate, confirmed_other_account }
}

#[test]
fn oneExactOperationIsOfferedToSupplement() {
    let found = candidate(1_000);
    assert_eq!(propose(&item(), &[found.clone(), candidate(2_000)]).outcome, one(&found, false));
    assert_eq!(propose(&item(), &[found.clone(), candidate(999)]).outcome, one(&found, false));
}

#[test]
fn severalExactOperationsAreAListWithNothingChosen() {
    let first = spec(1_000).at(at(9, 0)).build();
    let second = spec(1_000).at(at(18, 0)).build();
    let all = [first.clone(), second.clone()];
    let ImportMatchOutcome::Several { candidates, is_similar } = propose(&item(), &all).outcome else {
        panic!("a list")
    };
    assert_eq!(candidates.into_iter().collect::<HashSet<_>>(), HashSet::from([first, second]));
    assert!(!is_similar);
    assert_eq!(
        ImportMatch::resolve(ImportChoice::Supplement(Uuid::new_v4()), &propose(&item(), &all)),
        Err(ImportRefusal::NotOffered)
    );
}

#[test]
fn nothingFitsMeansANewOperation() {
    let outcome = propose(&item(), &[candidate(3_000), spec(1_000).kind(TransactionKind::Income).build()]);
    assert_eq!(outcome.outcome, ImportMatchOutcome::None);
    assert_eq!(ImportMatch::resolve(create_new(false, false), &outcome), Ok(ImportStep::Create));
}

#[test]
fn withoutAnAccountNothingIsMatchedAndNothingIsWritten() {
    let outcome = propose(&item_with(1_000, None, CurrencyCode::rub(), None), &[candidate(1_000)]);
    assert_eq!(outcome.outcome, ImportMatchOutcome::NeedsAccount);
    assert_eq!(ImportMatch::resolve(create_new(true, false), &outcome), Err(ImportRefusal::NeedsAccount));
}

#[test]
fn anInventedNoonIsNoTimeWhenOrderingTheList() {
    let typed = spec(1_000).at(at(12, 30)).build();
    let no_time = candidate(1_000);
    let far_typed = spec(1_000).at(at(20, 0)).build();
    let all = [no_time.clone(), far_typed.clone(), typed.clone()];
    assert_eq!(propose(&item_at(12, 5), &all).outcome, several(&[&typed, &no_time, &far_typed], false));
    let query = ScreenshotQuery {
        amount: AmountE4::whole(1_000),
        kind: TransactionKind::Expense,
        currency: CurrencyCode::rub(),
        account_id: *ACCOUNT,
        day: day(),
        time: Some(TimeOfDay::new(12, 5)),
    };
    assert_eq!(ScreenshotMatch::propose(&query, &all, &calendar()).matches, vec![typed, no_time, far_typed]);
}

#[test]
fn timeOnlyOrdersItNeverPicksOneOfSeveral() {
    let exact_minute = spec(1_000).at(at(14, 7)).build();
    let morning = spec(1_000).at(at(8, 0)).build();
    assert_eq!(
        propose(&item_at(14, 7), &[morning.clone(), exact_minute.clone()]).outcome,
        several(&[&exact_minute, &morning], false)
    );
}

#[test]
fn aTimelessOperationOfTheNextDayIsOnlySimilar() {
    let next_day = spec(1_000).at(timeless(1)).build();
    let two_days_off = spec(1_000).at(timeless(2)).build();
    assert_eq!(propose(&item_at(23, 0), &[next_day.clone(), two_days_off]).outcome, one(&next_day, true));
}

#[test]
fn similarSumsNeedTheReceiptTolerances() {
    let near = spec(1_040).at(at(13, 0)).build();
    let far = spec(1_060).at(at(13, 0)).build();
    let outcome = propose(&item_at(12, 0), &[near.clone(), far]);
    assert_eq!(outcome.outcome, one(&near, true));
    assert_eq!(ImportMatch::resolve(create_new(false, false), &outcome), Ok(ImportStep::Create));
}

#[test]
fn anotherCurrencyIsAnotherOperation() {
    assert_eq!(
        propose(&item(), &[spec(1_000).currency(CurrencyCode::usd()).build()]).outcome,
        ImportMatchOutcome::None
    );
    assert_eq!(
        propose(&item_with(1_000, None, CurrencyCode::usd(), Some(*ACCOUNT)), &[candidate(1_000)]).outcome,
        ImportMatchOutcome::None
    );
}

#[test]
fn whatTheAccountWasChargedMatchesTooForAPurchaseInAnotherCurrency() {
    let abroad = spec(12).currency(CurrencyCode::usd()).charged(CurrencyCode::rub(), 1_000).build();
    assert_eq!(propose(&item(), std::slice::from_ref(&abroad)).outcome, one(&abroad, false));
    assert_eq!(
        propose(&item_with(12, None, CurrencyCode::usd(), Some(*ACCOUNT)), std::slice::from_ref(&abroad)).outcome,
        one(&abroad, false)
    );
}

#[test]
fn anOperationOfAnotherAccountIsNotOffered() {
    let elsewhere = spec(1_000).account(*OTHER_ACCOUNT).build();
    assert_eq!(propose(&item(), std::slice::from_ref(&elsewhere)).outcome, ImportMatchOutcome::None);
    assert_eq!(propose(&item_at(12, 0), &[elsewhere]).outcome, ImportMatchOutcome::None);
}

#[test]
fn theCardDigitsNameTheAccountOnlyWhenOneAccountHasThem() {
    let card =
        PaymentCard { account_id: *ACCOUNT, name: "Visa".into(), last4: Some("1234".into()), ..PaymentCard::default() };
    let twin = PaymentCard {
        account_id: *OTHER_ACCOUNT,
        name: "Mir".into(),
        last4: Some("1234".into()),
        ..PaymentCard::default()
    };
    let old = PaymentCard {
        account_id: *OTHER_ACCOUNT,
        name: "Old".into(),
        archived: true,
        last4: Some("5678".into()),
        ..PaymentCard::default()
    };
    assert_eq!(ImportMatch::account_for_card(Some("1234"), std::slice::from_ref(&card)), Some(*ACCOUNT));
    assert_eq!(ImportMatch::account_for_card(Some("*1234"), std::slice::from_ref(&card)), Some(*ACCOUNT));
    assert_eq!(ImportMatch::account_for_card(Some("1234"), &[card.clone(), twin]), None);
    assert_eq!(ImportMatch::account_for_card(Some("5678"), &[old]), None);
    assert_eq!(ImportMatch::account_for_card(None, &[card]), None);
}

#[test]
fn anotherPurchaseOverAnExactMatchNeedsASecondYes() {
    let found = candidate(1_000);
    let outcome = propose(&item(), std::slice::from_ref(&found));
    assert!(outcome.needs_duplicate_confirmation());
    assert_eq!(
        ImportMatch::resolve(create_new(false, false), &outcome),
        Err(ImportRefusal::DuplicateNeedsConfirmation)
    );
    assert_eq!(ImportMatch::resolve(create_new(true, false), &outcome), Ok(ImportStep::Create));
    assert_eq!(
        ImportMatch::resolve(ImportChoice::Supplement(found.id), &outcome),
        Ok(ImportStep::Supplement(found.id))
    );
}

#[test]
fn theSameFileOnAnOperationComesBeforeEveryMatch() {
    let holder = spec(5_000).at(at(9, 0)).build();
    let exact = candidate(1_000);
    let outcome = propose_holding(&item(), &[exact.clone(), holder.clone()], &[holder.id]);
    assert_eq!(outcome.outcome, ImportMatchOutcome::AlreadyAttached(holder.clone()));
    assert!(outcome.needs_duplicate_confirmation());
    assert_eq!(ImportMatch::resolve(ImportChoice::Supplement(holder.id), &outcome), Ok(ImportStep::Open(holder.id)));
    assert_eq!(ImportMatch::resolve(ImportChoice::Supplement(exact.id), &outcome), Err(ImportRefusal::NotOffered));
    assert_eq!(
        ImportMatch::resolve(create_new(false, false), &outcome),
        Err(ImportRefusal::DuplicateNeedsConfirmation)
    );
    assert_eq!(propose_holding(&item(), std::slice::from_ref(&exact), &[Uuid::new_v4()]).outcome, one(&exact, false));
}

#[test]
fn aTransferIsOpenedNotSupplemented() {
    let transfer = spec(1_000).transfer().build();
    let outcome = propose(&item(), std::slice::from_ref(&transfer));
    assert_eq!(outcome.outcome, one(&transfer, false));
    assert_eq!(
        ImportMatch::resolve(ImportChoice::Supplement(transfer.id), &outcome),
        Ok(ImportStep::Open(transfer.id))
    );
}

#[test]
fn theSameSumAndDayOnAnotherAccountAsksBeforeANewOperation() {
    let elsewhere = spec(1_000).at(at(15, 0)).account(*OTHER_ACCOUNT).build();
    let proposal = propose(&item(), std::slice::from_ref(&elsewhere));
    assert_eq!(proposal.outcome, ImportMatchOutcome::None);
    assert_eq!(proposal.other_account, vec![elsewhere.clone()]);
    assert_eq!(
        ImportMatch::resolve(create_new(false, false), &proposal),
        Err(ImportRefusal::OtherAccountNeedsConfirmation)
    );
    assert_eq!(ImportMatch::resolve(create_new(false, true), &proposal), Ok(ImportStep::Create));
    assert_eq!(ImportMatch::resolve(ImportChoice::Supplement(elsewhere.id), &proposal), Err(ImportRefusal::NotOffered));
}

#[test]
fn onlyTheSameSumAndDayOnAnotherAccountAsks() {
    let other_day = spec(1_000).at(at_on(10, 0, 1)).account(*OTHER_ACCOUNT).build();
    let other_sum = spec(1_010).account(*OTHER_ACCOUNT).build();
    let other_kind = spec(1_000).account(*OTHER_ACCOUNT).kind(TransactionKind::Income).build();
    let transfer = spec(1_000).account(*OTHER_ACCOUNT).transfer().build();
    let charged =
        spec(12).account(*OTHER_ACCOUNT).currency(CurrencyCode::usd()).charged(CurrencyCode::rub(), 1_000).build();
    let all = [other_day.clone(), other_sum.clone(), other_kind.clone(), transfer.clone(), charged.clone()];
    assert_eq!(propose(&item(), &all).other_account, vec![charged.clone()]);
    assert!(!propose(&item(), &[other_day, other_sum, other_kind, transfer]).needs_other_account_confirmation());
    assert!(propose(&item_with(1_000, None, CurrencyCode::rub(), None), &[charged]).other_account.is_empty());
}

#[test]
fn bothQuestionsAreAskedOneAfterTheOther() {
    let here = candidate(1_000);
    let elsewhere = spec(1_000).account(*OTHER_ACCOUNT).build();
    let proposal = propose(&item(), &[here.clone(), elsewhere]);
    assert_eq!(proposal.outcome, one(&here, false));
    assert_eq!(
        ImportMatch::resolve(create_new(false, false), &proposal),
        Err(ImportRefusal::DuplicateNeedsConfirmation)
    );
    assert_eq!(
        ImportMatch::resolve(create_new(true, false), &proposal),
        Err(ImportRefusal::OtherAccountNeedsConfirmation)
    );
    assert_eq!(ImportMatch::resolve(create_new(true, true), &proposal), Ok(ImportStep::Create));
}

#[test]
fn aSimilarSumInTheSameShopNeedsTheSecondYes() {
    let same_shop = spec(980).at(at(13, 0)).note("кофейня у дома").build();
    let proposal = propose(&item_at(12, 0), std::slice::from_ref(&same_shop));
    assert_eq!(proposal.outcome, one(&same_shop, true));
    assert!(proposal.needs_duplicate_confirmation());
    assert_eq!(
        ImportMatch::resolve(create_new(false, false), &proposal),
        Err(ImportRefusal::DuplicateNeedsConfirmation)
    );
    assert_eq!(ImportMatch::resolve(create_new(true, false), &proposal), Ok(ImportStep::Create));
}

#[test]
fn aSimilarSumElsewhereOrWithoutAShopIsWrittenWithoutAsking() {
    let other_shop = spec(980).at(at(13, 0)).note("Аптека").build();
    let no_note = spec(990).at(at(13, 0)).build();
    let proposal = propose(&item_at(12, 0), &[other_shop.clone(), no_note.clone()]);
    assert_eq!(proposal.outcome, several(&[&no_note, &other_shop], true));
    assert!(!proposal.needs_duplicate_confirmation());
    let mut unread = item_at(12, 0);
    unread.merchant = None;
    assert!(!propose(&unread, &[spec(980).at(at(13, 0)).note("Кофейня").build()]).needs_duplicate_confirmation());
}

#[test]
fn theShopIsComparedWithoutCaseYoAndSpaces() {
    assert!(ImportMatch::is_same_merchant(Some("ПЯТЁРОЧКА"), Some("пятерочка у дома")));
    assert!(ImportMatch::is_same_merchant(Some("  Кофейня  "), Some("Кофейня")));
    assert!(ImportMatch::is_same_merchant(Some("Coffee Bean"), Some("coffee bean #12")));
    assert!(!ImportMatch::is_same_merchant(Some("Аптека"), Some("Кофейня")));
    assert!(!ImportMatch::is_same_merchant(Some("Ок"), Some("Окей")), "too short to say");
    assert!(!ImportMatch::is_same_merchant(None, Some("Кофейня")));
    assert!(!ImportMatch::is_same_merchant(Some("Кофейня"), None));
}

fn split(total: i64, parts: &[i64], moment: Instant) -> TransactionEntry {
    let mut transaction =
        Transaction::new(TransactionKind::Expense, moment, CurrencyCode::rub(), AmountE4::whole(total));
    transaction.payment_method_id = Some(*ACCOUNT);
    let id = transaction.id;
    TransactionEntry {
        transaction,
        parts: parts
            .iter()
            .map(|amount| TransactionPart {
                category_id: Some(Uuid::new_v4()),
                ..TransactionPart::new(id, AmountE4::whole(*amount))
            })
            .collect(),
    }
}

#[test]
fn theNoteOfAnOperationGoesWithItsCandidate() {
    let mut entry = split(1_000, &[1_000], timeless(0));
    entry.transaction.note = Some("Кофейня".into());
    assert_eq!(
        ScreenshotMatch::candidates(&[entry], &[]).first().and_then(|c| c.note.clone()).as_deref(),
        Some("Кофейня")
    );
}

#[test]
fn aSplitOperationIsMatchedByItsWholeSumNotByAPart() {
    let entry = split(1_000, &[600, 400], timeless(0));
    let candidates = ScreenshotMatch::candidates(&[entry], &[]);
    assert_eq!(propose(&item(), &candidates).outcome, one(&candidates[0], false));
    assert_eq!(
        propose(&item_with(600, None, CurrencyCode::rub(), Some(*ACCOUNT)), &candidates).outcome,
        ImportMatchOutcome::None
    );
}

#[test]
fn supplementFillsTheEmptyNoteTimeAndCode() {
    let entry = split(1_000, &[1_000], timeless(0));
    let mut recognised = item_at(9, 41);
    recognised.mcc = Some("5814".into());
    let (filled, fields) = ImportSupplement::fill(&entry, &recognised, &calendar());
    assert_eq!(
        fields,
        HashSet::from([ImportSupplementField::Note, ImportSupplementField::Time, ImportSupplementField::Mcc])
    );
    assert_eq!(filled.transaction.note.as_deref(), Some("Кофейня"));
    assert_eq!(filled.transaction.mcc.as_deref(), Some("5814"));
    assert_eq!(filled.transaction.occurred_at, at(9, 41));
    assert_eq!(filled.transaction.amount_e4, entry.transaction.amount_e4);
    assert_eq!(filled.transaction.payment_method_id, entry.transaction.payment_method_id);
    assert_eq!(filled.transaction.kind, entry.transaction.kind);
    assert_eq!(filled.parts, entry.parts);
}

#[test]
fn supplementKeepsWhatTheOwnerAlreadyWrote() {
    let mut entry = split(1_000, &[1_000], at(18, 15));
    entry.transaction.note = Some("Обед с Аней".into());
    entry.transaction.mcc = Some("5812".into());
    let mut recognised = item_at(9, 41);
    recognised.mcc = Some("5814".into());
    let (filled, fields) = ImportSupplement::fill(&entry, &recognised, &calendar());
    assert!(fields.is_empty());
    assert_eq!(filled, entry);
}

#[test]
fn supplementNeverMovesAnOperationToAnotherDay() {
    let entry = split(1_000, &[1_000], timeless(1));
    let (filled, fields) = ImportSupplement::fill(&entry, &item_at(23, 50), &calendar());
    assert_eq!(fields, HashSet::from([ImportSupplementField::Note]));
    assert_eq!(filled.transaction.occurred_at, entry.transaction.occurred_at);
}

#[test]
fn supplementReadsTheTimeOnTheClockTheOperationWasRecordedIn() {
    let bali = Zone::from_identifier("Asia/Makassar").unwrap();
    let local = CalendarContext::in_zone(bali);
    let mut entry = split(1_000, &[1_000], local.noon(day()));
    entry.transaction.time_zone_id = Some("Asia/Makassar".into());
    let (filled, fields) = ImportSupplement::fill(&entry, &item_at(21, 0), &calendar());
    assert!(fields.contains(&ImportSupplementField::Time));
    assert_eq!(filled.transaction.occurred_at, local.moment(day(), 21, 0));
}

#[test]
fn aSplitOperationKeepsItsPartsWhenSupplemented() {
    let entry = split(1_000, &[600, 400], timeless(0));
    let (filled, _) = ImportSupplement::fill(&entry, &item_at(9, 0), &calendar());
    assert_eq!(filled.parts, entry.parts);
    assert!(filled.is_balanced());
}

#[test]
fn aBlankMerchantOrABadCodeFillsNothing() {
    let entry = split(1_000, &[1_000], at(10, 0));
    let mut recognised = item();
    recognised.merchant = Some("  ".into());
    recognised.mcc = Some("54115".into());
    let (_, fields) = ImportSupplement::fill(&entry, &recognised, &calendar());
    assert!(fields.is_empty());
}
