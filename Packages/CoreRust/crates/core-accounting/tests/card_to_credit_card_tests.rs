//! Port of CoreAccountingTests/CardToCreditCardTests.swift: a card becomes a credit card of its
//! own. Synthetic data only. The fixture is shared with `card_own_balance_tests.rs`.
#![allow(non_snake_case)]

mod common;

use common::card_fixture::*;
use core_accounting::accounts::account_names::AccountNameConflict;
use core_accounting::credit_cards::card_to_credit_card::{
    CardPastOperations, CreditCardConversion, CreditCardConversionIssue,
};
use core_accounting::operation_link::OperationLink;
use core_kit::model::{BorrowedCardTerms, CreditCardTerms, CreditGrace, PaymentCard, PaymentMethod, PaymentMethodKind};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Zone};

#[test]
fn theCreditCardIsANewAccountOfTheSameBankAndGroupWithTheCardAsItsMainOne() {
    let worked = plan(PlanArgs::default()).unwrap();
    let account = &worked.account;
    assert!(account.id == cid(5) && account.name == "Кредитная карта");
    assert!(account.bank_id == Some(bank()) && account.group_id == Some(group()) && account.sort == 3);
    assert!(
        account.kind == PaymentMethodKind::Card
            && account.currency == Some(CurrencyCode::rub())
            && account.other_currencies == vec![CurrencyCode::usd()]
    );
    assert!(account.credit == Some(terms()) && account.is_credit_card());
    assert_eq!(account.main_card_id, Some(cid(11)));
    assert!(account.cashback_choice_day == Some(25) && account.cashback_rounding == debit().cashback_rounding);
    // The former account's own things stay with it.
    assert!(!account.is_default && !account.cushion && !account.piggy);
    assert!(account.cashback_monthly_cap_e4.is_none() && account.interest.is_none());
    // The card keeps everything it is known by and moves.
    assert!(worked.card.id == black().id && worked.card.account_id == account.id);
    assert!(worked.card.aliases == vec!["Платинум".to_string()] && worked.card.last4.as_deref() == Some("1234"));
    // The former account lets go of it as its main card, and stays the main account.
    assert!(worked.former.main_card_id.is_none() && worked.former.is_default);
    assert_eq!(worked.accounts_to_reconcile(), vec![cid(1), cid(5)]);
}

#[test]
fn theLeftCardIsArchivedOnTheFormerAccountAndCalledAsTheCardWas() {
    let left = plan(PlanArgs::default()).unwrap().left_card;
    assert!(left.id == cid(15) && left.account_id == cid(1) && left.archived);
    assert!(left.name == "Кредитная карта" && left.aliases == vec!["Платинум".to_string()]);
    assert!(left.last4.is_none());
}

#[test]
fn anotherMainCardOfTheFormerAccountStaysMain() {
    let account = PaymentMethod { main_card_id: Some(cid(12)), ..debit() };
    let worked = plan(PlanArgs { accounts: Some(vec![account, sber()]), ..Default::default() }).unwrap();
    assert_eq!(worked.former.main_card_id, Some(cid(12)));
}

#[test]
fn aNameTypedIsTrimmedAndAClashIsRefused() {
    assert_eq!(
        plan(PlanArgs { name: Some("  Платинум Т  "), ..Default::default() }).unwrap().account.name,
        "Платинум Т"
    );
    assert_eq!(
        failure(PlanArgs { name: Some("   "), ..Default::default() }),
        Some(CreditCardConversionIssue::EmptyName)
    );
    assert_eq!(
        failure(PlanArgs { name: Some("сбер"), ..Default::default() }),
        Some(CreditCardConversionIssue::Name(AccountNameConflict::NameTaken))
    );
    assert_eq!(
        failure(PlanArgs { name: Some("Блэк"), ..Default::default() }),
        Some(CreditCardConversionIssue::Name(AccountNameConflict::NameTakenByCard("Блэк".into())))
    );
    // A card called as its account: the credit card needs another name.
    let same = PaymentCard { id: cid(11), account_id: cid(1), name: "Т-Банк".into(), ..Default::default() };
    assert_eq!(
        failure(PlanArgs { cards: Some(vec![same]), ..Default::default() }),
        Some(CreditCardConversionIssue::Name(AccountNameConflict::NameTaken))
    );
}

#[test]
fn whatCannotBeConvertedIsRefused() {
    let archived_card = PaymentCard { archived: true, ..black() };
    assert_eq!(
        failure(PlanArgs { cards: Some(vec![archived_card]), ..Default::default() }),
        Some(CreditCardConversionIssue::Archived)
    );
    let shut = PaymentMethod { archived: true, ..debit() };
    assert_eq!(
        failure(PlanArgs { accounts: Some(vec![shut]), ..Default::default() }),
        Some(CreditCardConversionIssue::Archived)
    );
    let credit = PaymentMethod { credit: Some(terms()), ..debit() };
    assert_eq!(
        failure(PlanArgs { accounts: Some(vec![credit]), ..Default::default() }),
        Some(CreditCardConversionIssue::AlreadyCreditCard)
    );
    let borrowed = PaymentMethod { borrowed: Some(BorrowedCardTerms::default()), ..debit() };
    assert_eq!(
        failure(PlanArgs { accounts: Some(vec![borrowed]), ..Default::default() }),
        Some(CreditCardConversionIssue::Borrowed)
    );
    let loose = PaymentMethod { bank_id: None, ..debit() };
    assert_eq!(
        failure(PlanArgs { accounts: Some(vec![loose]), ..Default::default() }),
        Some(CreditCardConversionIssue::NoBank)
    );
    assert_eq!(
        failure(PlanArgs { accounts: Some(vec![sber()]), ..Default::default() }),
        Some(CreditCardConversionIssue::NotFound)
    );
    assert_eq!(
        CreditCardConversion::plan(
            cid(99),
            terms(),
            CardPastOperations::All,
            None,
            &[black()],
            &[debit()],
            cid(5),
            cid(15)
        )
        .err(),
        Some(CreditCardConversionIssue::NotFound)
    );
}

#[test]
fn termsTheBooksCannotKeepAreRefused() {
    let one = || CreditCardTerms { limit_e4: AmountE4::whole(1), ..Default::default() };
    let refused = |t: CreditCardTerms| failure(PlanArgs { terms: Some(t), ..Default::default() });
    assert_eq!(
        refused(CreditCardTerms { limit_e4: AmountE4::ZERO, ..Default::default() }),
        Some(CreditCardConversionIssue::Terms)
    );
    assert_eq!(
        refused(CreditCardTerms { grace: CreditGrace::Statement { day: 32, pay_days: 1 }, ..one() }),
        Some(CreditCardConversionIssue::Terms)
    );
    assert_eq!(
        refused(CreditCardTerms { grace: CreditGrace::Statement { day: 1, pay_days: 61 }, ..one() }),
        Some(CreditCardConversionIssue::Terms)
    );
    assert_eq!(
        refused(CreditCardTerms { grace: CreditGrace::FromPurchase { days: 367 }, ..one() }),
        Some(CreditCardConversionIssue::Terms)
    );
    assert_eq!(
        refused(CreditCardTerms { min_floor_e4: Some(AmountE4::new(-1)), ..one() }),
        Some(CreditCardConversionIssue::Terms)
    );
    assert!(CreditCardConversion::terms_fit(&CreditCardTerms {
        grace: CreditGrace::FromPurchase { days: 366 },
        ..one()
    }));
}

#[test]
fn theActionIsOfferedForALiveCardOfAnOwnDebitAccount() {
    assert!(CreditCardConversion::offered(&black(), &[debit()]));
    let credit = PaymentMethod { credit: Some(terms()), ..debit() };
    assert!(!CreditCardConversion::offered(&black(), &[credit]));
    let borrowed = PaymentMethod { borrowed: Some(BorrowedCardTerms::default()), ..debit() };
    assert!(!CreditCardConversion::offered(&black(), &[borrowed]));
    let archived = PaymentCard { archived: true, ..black() };
    assert!(!CreditCardConversion::offered(&archived, &[debit()]));
    assert!(!CreditCardConversion::offered(&black(), &[sber()]));
}

// MARK: which operations go

fn moscow() -> CalendarContext {
    CalendarContext::in_zone(Zone::from_identifier("Europe/Moscow").unwrap())
}

#[test]
fn allTakesEveryOperationOfTheCardAndNoneTakesNothing() {
    let calendar = moscow();
    let all = plan(PlanArgs { past: Some(CardPastOperations::All), ..Default::default() }).unwrap();
    let none = plan(PlanArgs { past: Some(CardPastOperations::None), ..Default::default() }).unwrap();
    let paid = operation(1, "2026-01-10T09:00:00Z", None, Some(cid(11)), None);
    assert!(all.moves(&paid, &calendar));
    assert!(!none.moves(&paid, &calendar));
    // An operation of another card, or of the account itself, never goes.
    assert!(!all.moves(&operation(2, "2026-01-10T09:00:00Z", None, Some(cid(12)), None), &calendar));
    assert!(!all.moves(&operation(3, "2026-01-10T09:00:00Z", None, None, None), &calendar));
}

#[test]
fn onAndAfterGoesByTheDayEachOperationWasRecordedOn() {
    // The Mac is in Moscow; the boundary day is 1 March.
    let calendar = moscow();
    let worked =
        plan(PlanArgs { past: Some(CardPastOperations::OnAndAfter(DateOnly::new(2026, 3, 1))), ..Default::default() })
            .unwrap();
    let at = |n, iso, zone| operation(n, iso, Some(zone), Some(cid(11)), None);
    // 28 February 23:30 in Moscow: before the day.
    assert!(!worked.moves(&at(1, "2026-02-28T20:30:00Z", "Europe/Moscow"), &calendar));
    // 1 March 00:10 in Moscow: on the day.
    assert!(worked.moves(&at(2, "2026-02-28T21:10:00Z", "Europe/Moscow"), &calendar));
    // The same instant written in Los Angeles is still 28 February there: it stays.
    assert!(!worked.moves(&at(3, "2026-02-28T21:10:00Z", "America/Los_Angeles"), &calendar));
    // 1 March 08:00 in Auckland is 28 February in Moscow, yet the operation's own day is 1 March.
    assert!(worked.moves(&at(4, "2026-02-28T19:00:00Z", "Pacific/Auckland"), &calendar));
}

#[test]
fn theFeeOfATransferAndTheDifferenceOfACountStayWithTheirRows() {
    let utc = CalendarContext::utc();
    let worked = plan(PlanArgs { past: Some(CardPastOperations::All), ..Default::default() }).unwrap();
    let ext = |link: OperationLink| Some(link.external_id());
    let fee = operation(1, "2026-01-10T09:00:00Z", None, Some(cid(11)), ext(OperationLink::TransferFee(cid(70))));
    let count = operation(2, "2026-01-10T09:00:00Z", None, Some(cid(11)), ext(OperationLink::Reconciliation(cid(71))));
    let paid = operation(
        3,
        "2026-01-10T09:00:00Z",
        None,
        Some(cid(11)),
        ext(OperationLink::Scheduled { payment_id: cid(72), due: DateOnly::new(2026, 1, 10) }),
    );
    assert!(!worked.moves(&fee, &utc));
    assert!(!worked.moves(&count, &utc));
    assert!(worked.moves(&paid, &utc));
}
