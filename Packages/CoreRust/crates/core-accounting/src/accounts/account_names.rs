//! Port of CoreAccounting/Accounts/AccountNames.swift.

use core_kit::kit::name_key::NameKey;
use core_kit::model::{PaymentCard, PaymentMethod};

use crate::accounts::account_rules::AccountRules;
use crate::cards::card_rules::CardRules;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AccountNameConflict {
    NameTaken,
    OtherNameTaken(String),
    NameTakenByCard(String),
}

impl AccountRules {
    /// Archived names are available. A live account's names must still identify one account in
    /// the entry line and statement matching; cards of an archived account reserve nothing.
    pub fn name_conflict(
        account: &PaymentMethod,
        accounts: &[PaymentMethod],
        cards: &[PaymentCard],
    ) -> Option<AccountNameConflict> {
        if account.archived {
            return None;
        }
        let rivals: Vec<&PaymentMethod> = accounts.iter().filter(|a| !a.archived && a.id != account.id).collect();
        let taken_by_rival = |key: &str| {
            rivals.iter().any(|r| NameKey::fold(&r.name) == key || r.aliases.iter().any(|a| NameKey::fold(a) == key))
        };
        let name = NameKey::fold(&account.name);
        if !name.is_empty() && taken_by_rival(&name) {
            return Some(AccountNameConflict::NameTaken);
        }
        let cards = CardRules::live_naming_cards(cards, accounts);
        for spelling in std::iter::once(&account.name).chain(account.aliases.iter()) {
            if let Some(card) = CardRules::card_taking(spelling, Some(account.id), &cards) {
                return Some(AccountNameConflict::NameTakenByCard(card.name.clone()));
            }
        }
        for alias in &account.aliases {
            let key = NameKey::fold(alias);
            if key.is_empty() {
                continue;
            }
            if taken_by_rival(&key) {
                return Some(AccountNameConflict::OtherNameTaken(alias.clone()));
            }
        }
        None
    }
}
