//! Port of CoreAccounting/Banks/AccountLabels.swift.

use std::collections::HashMap;

use core_kit::Uuid;
use core_kit::kit::name_key::NameKey;
use core_kit::model::{Bank, PaymentCard, PaymentMethod};

use crate::cards::card_rules::CardRules;

/// A choice of a list.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AccountLabelEntry {
    /// The id of an account, or of a card when `is_card`.
    pub id: Uuid,
    pub name: String,
    pub is_card: bool,
}

/// What a list calls its choices when the money is filed «bank → account → card», and what a
/// column calls the account and the card of an operation.
pub struct AccountLabels {
    accounts: HashMap<Uuid, PaymentMethod>,
    cards: HashMap<Uuid, PaymentCard>,
    banks: HashMap<Uuid, Bank>,
    cards_of: HashMap<Uuid, Vec<PaymentCard>>,
    live_accounts_of: HashMap<Uuid, i64>,
}

impl AccountLabels {
    /// What stands between the parts of a path: `Т-Банк › Black`.
    pub const SEPARATOR: &'static str = " › ";

    pub fn new(accounts: &[PaymentMethod], cards: &[PaymentCard], banks: &[Bank]) -> Self {
        let mut by_account = HashMap::new();
        for a in accounts {
            by_account.entry(a.id).or_insert_with(|| a.clone());
        }
        let mut by_card = HashMap::new();
        for c in cards {
            by_card.entry(c.id).or_insert_with(|| c.clone());
        }
        let mut by_bank = HashMap::new();
        for b in banks {
            by_bank.entry(b.id).or_insert_with(|| b.clone());
        }
        let mut cards_of: HashMap<Uuid, Vec<PaymentCard>> = HashMap::new();
        for c in cards {
            cards_of.entry(c.account_id).or_default().push(c.clone());
        }
        let mut live: HashMap<Uuid, i64> = HashMap::new();
        for account in by_account.values().filter(|a: &&PaymentMethod| !a.archived) {
            if let Some(bank) = account.bank_id {
                *live.entry(bank).or_default() += 1;
            }
        }
        AccountLabels { accounts: by_account, cards: by_card, banks: by_bank, cards_of, live_accounts_of: live }
    }

    pub fn label_account(&self, id: Uuid) -> Option<String> {
        self.accounts.get(&id).map(|a| self.label_of(a))
    }

    pub fn label_card(&self, id: Uuid) -> Option<String> {
        let card = self.cards.get(&id)?;
        let account = self.accounts.get(&card.account_id)?;
        Some(self.label_of_card(card, account))
    }

    /// The account and the card of an operation as a column names them.
    pub fn label(&self, id: Uuid, card_id: Option<Uuid>) -> Option<String> {
        let account = self.accounts.get(&id)?;
        match card_id.and_then(|c| self.cards.get(&c)).filter(|c| c.account_id == id) {
            Some(card) => Some(self.label_of_card(card, account)),
            None => Some(self.label_of(account)),
        }
    }

    /// The choices of a list for `offered`.
    pub fn entries(&self, offered: &[PaymentMethod], with_cards: bool) -> Vec<AccountLabelEntry> {
        let mut entries = Vec::new();
        for account in offered {
            let name = self.label_of(account);
            entries.push(AccountLabelEntry { id: account.id, name: name.clone(), is_card: false });
            if !with_cards {
                continue;
            }
            let live = CardRules::ordered(self.cards_of.get(&account.id).map(Vec::as_slice).unwrap_or(&[]), account.id);
            if live.len() < 2 {
                continue;
            }
            for card in live.iter().filter(|c| !self.stands_for_account(c, account)) {
                entries.push(AccountLabelEntry {
                    id: card.id,
                    name: format!("{name}{}{}", Self::SEPARATOR, card.name),
                    is_card: true,
                });
            }
        }
        entries
    }

    fn label_of(&self, account: &PaymentMethod) -> String {
        let Some(bank) = account.bank_id.and_then(|b| self.banks.get(&b)) else { return account.name.clone() };
        let peers = self.live_accounts_of.get(&bank.id).copied().unwrap_or(0) + i64::from(account.archived);
        if peers <= 1 || NameKey::fold(&account.name) == NameKey::fold(&bank.name) {
            return bank.name.clone();
        }
        format!("{}{}{}", bank.name, Self::SEPARATOR, account.name)
    }

    fn label_of_card(&self, card: &PaymentCard, account: &PaymentMethod) -> String {
        let name = self.label_of(account);
        if self.stands_for_account(card, account) { name } else { format!("{name}{}{}", Self::SEPARATOR, card.name) }
    }

    fn stands_for_account(&self, card: &PaymentCard, account: &PaymentMethod) -> bool {
        if card.id == account.id {
            return true;
        }
        let name = NameKey::fold(&card.name);
        if name == NameKey::fold(&account.name) {
            return true;
        }
        account.bank_id.and_then(|b| self.banks.get(&b)).is_some_and(|bank| name == NameKey::fold(&bank.name))
    }
}
