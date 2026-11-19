//! Port of CoreAccounting/Banks/BankVocabulary.swift.

use std::collections::{HashMap, HashSet};

use core_kit::Uuid;
use core_kit::kit::name_key::NameKey;
use core_kit::kit::text;
use core_kit::model::{Bank, PaymentCard, PaymentMethod};

use crate::accounts::account_rules::AccountRules;
use crate::banks::bank_rules::BankRules;

/// The name of a bank as the entry line reads it.
pub struct BankVocabulary;

impl BankVocabulary {
    /// The other name each account gets from its bank, by account id.
    pub fn spellings(banks: &[Bank], accounts: &[PaymentMethod], cards: &[PaymentCard]) -> HashMap<Uuid, String> {
        let live_accounts: Vec<PaymentMethod> = accounts.iter().filter(|a| !a.archived).cloned().collect();
        let live_ids: HashSet<Uuid> = live_accounts.iter().map(|a| a.id).collect();
        let mut taken: HashSet<String> = HashSet::new();
        for account in &live_accounts {
            for spelling in std::iter::once(&account.name).chain(account.aliases.iter()) {
                taken.insert(NameKey::fold(spelling));
            }
        }
        for card in cards.iter().filter(|c| !c.archived && live_ids.contains(&c.account_id)) {
            for spelling in std::iter::once(&card.name).chain(card.aliases.iter()) {
                taken.insert(NameKey::fold(spelling));
            }
        }
        taken.remove("");
        let mut result = HashMap::new();
        for bank in BankRules::ordered(banks) {
            let word = NameKey::fold(&bank.name);
            if word.is_empty() || taken.contains(&word) {
                continue;
            }
            let under: Vec<PaymentMethod> =
                live_accounts.iter().filter(|a| a.bank_id == Some(bank.id)).cloned().collect();
            let Some(first) = AccountRules::ordered(&under, false).into_iter().next() else { continue };
            result.insert(first.id, text::trimmed(&bank.name).to_string());
            taken.insert(word);
        }
        result
    }
}
