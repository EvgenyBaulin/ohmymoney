//! Port of CoreAccountingTests/CardOwnBalanceTests.swift: a card with its own balance. Synthetic
//! data only.
#![allow(non_snake_case)]

mod common;

use std::collections::HashSet;

use common::card_fixture::*;
use core_accounting::banks::account_labels::AccountLabels;
use core_accounting::credit_cards::card_own_balance::{CardOwnBalance, CardOwnBalanceIssue};
use core_accounting::credit_cards::card_to_credit_card::CardPastOperations;
use core_kit::model::{PaymentCard, PaymentMethod};
use core_kit::{CalendarContext, DateOnly, Uuid};

fn separate(
    card: &PaymentCard,
    past: CardPastOperations,
    cards: &[PaymentCard],
    accounts: &[PaymentMethod],
) -> Result<core_accounting::credit_cards::card_to_credit_card::CreditCardConversionPlan, CardOwnBalanceIssue> {
    CardOwnBalance::plan(card.id, past, None, cards, accounts, Uuid::new_v4())
}

#[test]
fn aSeparateDebitAccountKeepsTheBankGroupCurrenciesAndCard() {
    let plan = separate(&black(), CardPastOperations::None, &[black(), plain()], &[debit(), sber()]).unwrap();
    assert_eq!(plan.account.id, black().id);
    assert!(plan.account.credit.is_none() && !plan.account.is_credit_card());
    assert!(plan.account.bank_id == Some(bank()) && plan.account.group_id == Some(group()));
    assert_eq!(plan.account.currencies(), debit().currencies());
    assert_eq!(plan.account.main_card_id, Some(black().id));
    assert_eq!(plan.card.account_id, plan.account.id);
    assert!(plan.card.aliases == black().aliases && plan.card.last4 == black().last4);
    assert!(plan.former.main_card_id.is_none() && plan.former.is_default);
    assert_eq!(plan.accounts_to_reconcile(), vec![debit().id, plan.account.id]);
    assert!(CardOwnBalance::is_on(&plan.card, &[plan.account.clone(), plan.former.clone()]));
}

#[test]
fn existingMainCardsStillShareTheirAccountAndRepeatedSeparationIsRefused() {
    assert!(!CardOwnBalance::is_on(&black(), &[debit()]));
    let plan = separate(&black(), CardPastOperations::All, &[black()], &[debit()]).unwrap();
    assert!(!CardOwnBalance::offered(&plan.card, std::slice::from_ref(&plan.account)));
    assert!(
        separate(
            &plan.card,
            CardPastOperations::All,
            std::slice::from_ref(&plan.card),
            std::slice::from_ref(&plan.account)
        )
        .is_err()
    );
    // Changing the main card or the names does not switch an independent balance off.
    let mut renamed = plan.account.clone();
    renamed.name = "Renamed".into();
    renamed.main_card_id = None;
    assert!(CardOwnBalance::is_on(&plan.card, &[renamed]));
}

#[test]
fn anExistingAccountIdCannotBeOverwritten() {
    let occupied = PaymentMethod { id: black().id, name: "Occupied".into(), ..Default::default() };
    assert_eq!(
        separate(&black(), CardPastOperations::All, &[black()], &[debit(), occupied]).err(),
        Some(CardOwnBalanceIssue::AccountIdInUse)
    );
}

#[test]
fn theChosenDayUsesTheExistingMovementRules() {
    let day = DateOnly::new(2026, 3, 1);
    let plan = separate(&black(), CardPastOperations::OnAndAfter(day), &[black()], &[debit()]).unwrap();
    let utc = CalendarContext::utc();
    assert!(!plan.moves(&operation(1, "2026-02-28T12:00:00Z", None, Some(cid(11)), None), &utc));
    assert!(plan.moves(&operation(2, "2026-03-01T12:00:00Z", None, Some(cid(11)), None), &utc));
    assert!(!plan.moves(&operation(3, "2026-03-02T12:00:00Z", None, None, None), &utc));
}

#[test]
fn aMergedAwayOwnAccountCanBeUsedAgain() {
    let archived = PaymentMethod {
        id: black().id,
        name: "Old own".into(),
        bank_id: Some(bank()),
        archived: true,
        ..Default::default()
    };
    assert!(CardOwnBalance::offered(&black(), &[debit(), archived.clone()]));
    let plan = separate(&black(), CardPastOperations::All, &[black()], &[debit(), archived.clone()]).unwrap();
    assert!(plan.account.id == archived.id && !plan.account.archived);
}

#[test]
fn renamingAndAddingAnotherCardDoesNotDuplicatePickerIds() {
    let plan = separate(&black(), CardPastOperations::All, &[black()], &[debit()]).unwrap();
    let mut account = plan.account.clone();
    account.name = "Own account renamed".into();
    let extra = PaymentCard { account_id: account.id, name: "Extra".into(), ..Default::default() };
    let labels = AccountLabels::new(std::slice::from_ref(&account), &[plan.card.clone(), extra], &[]);
    let entries = labels.entries(std::slice::from_ref(&account), true);
    assert_eq!(entries.iter().map(|e| e.id).collect::<HashSet<_>>().len(), entries.len());
}
