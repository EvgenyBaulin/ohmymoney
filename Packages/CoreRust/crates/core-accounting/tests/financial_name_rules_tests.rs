//! Port of CoreAccountingTests/FinancialNameRulesTests.swift: financial names stay unique only
//! among live records.
#![allow(non_snake_case)]

use core_accounting::accounts::account_names::AccountNameConflict;
use core_accounting::accounts::account_rules::AccountRules;
use core_accounting::cards::card_rules::{CardIssue, CardNameOwner, CardRules};
use core_kit::model::{PaymentCard, PaymentMethod};

fn account(name: &str, aliases: &[&str], archived: bool) -> PaymentMethod {
    PaymentMethod {
        name: name.into(),
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
        archived,
        ..Default::default()
    }
}

#[test]
fn archivedAccountNamesAndAliasesAreFreeButLiveOnesStayReserved() {
    let mut old = account("Ёлка", &["Reserve"], true);
    let new = account(" елка ", &[], false);
    assert_eq!(AccountRules::name_conflict(&new, std::slice::from_ref(&old), &[]), None);
    let mut alias = account("New", &["RESERVE"], false);
    assert_eq!(AccountRules::name_conflict(&alias, std::slice::from_ref(&old), &[]), None);
    old.archived = false;
    assert_eq!(
        AccountRules::name_conflict(&new, std::slice::from_ref(&old), &[]),
        Some(AccountNameConflict::NameTaken)
    );
    assert_eq!(
        AccountRules::name_conflict(&alias, std::slice::from_ref(&old), &[]),
        Some(AccountNameConflict::OtherNameTaken("RESERVE".into()))
    );
    alias.archived = true;
    assert_eq!(AccountRules::name_conflict(&alias, std::slice::from_ref(&old), &[]), None);
}

#[test]
fn cardsOfArchivedAccountsDoNotReserveNamesOrAliases() {
    let mut old = account("Old", &[], true);
    let card =
        PaymentCard { account_id: old.id, name: "Gold".into(), aliases: vec!["Travel".into()], ..Default::default() };
    let acc = account("GOLD", &[], false);
    assert_eq!(AccountRules::name_conflict(&acc, std::slice::from_ref(&old), std::slice::from_ref(&card)), None);
    let new = PaymentCard { account_id: acc.id, name: "travel".into(), ..Default::default() };
    assert!(CardRules::validate(&new, None, std::slice::from_ref(&card), &[old.clone(), acc.clone()]).is_empty());
    old.archived = false;
    assert_eq!(
        AccountRules::name_conflict(&acc, std::slice::from_ref(&old), std::slice::from_ref(&card)),
        Some(AccountNameConflict::NameTakenByCard("Gold".into()))
    );
    assert_eq!(
        CardRules::validate(&new, None, std::slice::from_ref(&card), &[old, acc]),
        vec![CardIssue::NameTaken(CardNameOwner::Card(card.id))]
    );
}

#[test]
fn anArchivedAccountDoesNotReserveItsNameForCards() {
    let mut old = account("Old", &["Travel"], true);
    let owner = account("Current", &[], false);
    let new =
        PaymentCard { account_id: owner.id, name: "Visa".into(), aliases: vec!["travel".into()], ..Default::default() };
    assert!(CardRules::validate(&new, None, &[], &[old.clone(), owner.clone()]).is_empty());
    old.archived = false;
    assert_eq!(
        CardRules::validate(&new, None, &[], &[old.clone(), owner]),
        vec![CardIssue::OtherNameTaken("travel".into(), CardNameOwner::Account(old.id))]
    );
}
