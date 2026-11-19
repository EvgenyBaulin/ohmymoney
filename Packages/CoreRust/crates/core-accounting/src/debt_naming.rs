//! Port of CoreAccounting/DebtNaming.swift.

use std::collections::HashSet;

use core_kit::kit::name_key::NameKey;
use core_kit::model::{PaymentCard, PaymentMethod};

/// The account a debt's name is the name of.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DebtNameMatch {
    /// The account's name — the card's account's, for a card.
    pub account_name: String,
    /// The name is a card's, not the account's.
    pub is_card: bool,
}

/// A credit card is an account with a minus balance, not a debt: the form of a new debt tells the
/// owner when the name it was given is one an account — or a card of an account — answers to.
pub struct DebtNaming;

impl DebtNaming {
    /// The live account, else the live card of a live account, that `name` is the name or another
    /// name of; `None` when none is, and for an empty name.
    pub fn account_answering(name: &str, accounts: &[PaymentMethod], cards: &[PaymentCard]) -> Option<DebtNameMatch> {
        let wanted = NameKey::fold(name);
        if wanted.is_empty() {
            return None;
        }
        let live: Vec<&PaymentMethod> = accounts.iter().filter(|a| !a.archived).collect();
        if let Some(account) = live.iter().find(|a| Self::spellings(&a.name, &a.aliases).contains(&wanted)) {
            return Some(DebtNameMatch { account_name: account.name.clone(), is_card: false });
        }
        for card in cards.iter().filter(|c| !c.archived && Self::spellings(&c.name, &c.aliases).contains(&wanted)) {
            if let Some(account) = live.iter().find(|a| a.id == card.account_id) {
                return Some(DebtNameMatch { account_name: account.name.clone(), is_card: true });
            }
        }
        None
    }

    fn spellings(name: &str, aliases: &[String]) -> HashSet<String> {
        std::iter::once(name)
            .chain(aliases.iter().map(String::as_str))
            .map(NameKey::fold)
            .filter(|s| !s.is_empty())
            .collect()
    }
}
