//! Port of CoreAccounting/Cards/CardRules.swift.

use std::cmp::Ordering;
use std::collections::HashSet;

use core_kit::kit::name_key::NameKey;
use core_kit::kit::text;
use core_kit::model::{PaymentCard, PaymentMethod, PaymentMethodKind};
use core_kit::{Uuid, string_enum};

use crate::banks::account_labels::AccountLabels;
use crate::collation::compare_case_insensitive;

/// Whose name a card's name clashes with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CardNameOwner {
    Account(Uuid),
    Card(Uuid),
}

/// What is wrong with a card about to be saved.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CardIssue {
    EmptyName,
    /// Another account, or a live card of any account, is already called so.
    NameTaken(CardNameOwner),
    /// One of the card's other names is already a name of another account or live card.
    OtherNameTaken(String, CardNameOwner),
    /// The card's account is in the archive.
    AccountArchived,
}

string_enum! {
    /// «Карта или счёт» of the settings of the entry: what the first purchase at a new place is
    /// made with.
    pub enum FirstPurchasePayment {
        Card = "card",
        Account = "account",
    }
}

impl FirstPurchasePayment {
    /// A purchase is made with a card unless it says otherwise.
    pub const STANDARD: FirstPurchasePayment = FirstPurchasePayment::Card;
}

/// The rules of the cards of an account: which account starts with a card, what a card may be
/// called, how a picker's choice reads, which card an operation keeps.
pub struct CardRules;

impl CardRules {
    /// The words after a card's name: its aliases, then the mark of the main card — unless an
    /// alias already says the same word.
    pub fn caption_parts(aliases: &[String], is_main: bool, main_word: &str) -> Vec<String> {
        let key = |t: &str| text::trimmed(t).to_lowercase();
        if !is_main || aliases.iter().any(|a| key(a) == key(main_word)) {
            return aliases.to_vec();
        }
        let mut parts = aliases.to_vec();
        parts.push(main_word.to_string());
        parts
    }

    /// The card a new account starts with, named `named` — else like the account.
    pub fn starting_card(account: &PaymentMethod, named: Option<&str>, id: Uuid) -> Option<PaymentCard> {
        if !(account.kind == PaymentMethodKind::Card
            || account.kind == PaymentMethodKind::Account
            || account.credit.is_some())
        {
            return None;
        }
        let typed = named.map(text::trimmed).unwrap_or("");
        let name = if typed.is_empty() { text::trimmed(&account.name) } else { typed };
        if name.is_empty() {
            return None;
        }
        Some(PaymentCard { id, account_id: account.id, name: name.to_string(), ..Default::default() })
    }

    /// Whether `account` is a live credit card with no live card.
    pub fn credit_card_lacks_card(account: &PaymentMethod, cards: &[PaymentCard]) -> bool {
        account.credit.is_some()
            && !account.archived
            && !cards.iter().any(|c| c.account_id == account.id && !c.archived)
    }

    /// Whether `card` is the only live card of a live credit card.
    pub fn is_last_card_of_credit_card(card: &PaymentCard, cards: &[PaymentCard], accounts: &[PaymentMethod]) -> bool {
        if card.archived {
            return false;
        }
        let Some(account) = accounts.iter().find(|a| a.id == card.account_id) else { return false };
        if account.credit.is_none() || account.archived {
            return false;
        }
        !cards.iter().any(|c| c.account_id == card.account_id && !c.archived && c.id != card.id)
    }

    /// What is wrong with `card` about to be saved, names compared the way the entry line reads
    /// them.
    pub fn validate(
        card: &PaymentCard,
        _previous: Option<&PaymentCard>,
        cards: &[PaymentCard],
        accounts: &[PaymentMethod],
    ) -> Vec<CardIssue> {
        let mut issues = Vec::new();
        let name = NameKey::fold(&card.name);
        if name.is_empty() {
            issues.push(CardIssue::EmptyName);
        }
        if accounts.iter().find(|a| a.id == card.account_id).is_some_and(|a| a.archived) && !card.archived {
            issues.push(CardIssue::AccountArchived);
        }
        if card.archived {
            return issues;
        }
        if !name.is_empty()
            && let Some(owner) = Self::owner(&name, card, cards, accounts)
        {
            issues.push(CardIssue::NameTaken(owner));
        }
        let mut seen: HashSet<String> = HashSet::from([name]);
        for alias in &card.aliases {
            let folded = NameKey::fold(alias);
            if folded.is_empty() || !seen.insert(folded.clone()) {
                continue;
            }
            if let Some(owner) = Self::owner(&folded, card, cards, accounts) {
                issues.push(CardIssue::OtherNameTaken(text::trimmed_spaces(alias).to_string(), owner));
            }
        }
        issues
    }

    fn owner(
        folded: &str,
        card: &PaymentCard,
        cards: &[PaymentCard],
        accounts: &[PaymentMethod],
    ) -> Option<CardNameOwner> {
        for account in accounts.iter().filter(|a| !a.archived && a.id != card.account_id) {
            if Self::spellings(&account.name, &account.aliases).contains(folded) {
                return Some(CardNameOwner::Account(account.id));
            }
        }
        for other in Self::live_naming_cards(cards, accounts).iter().filter(|o| o.id != card.id) {
            if Self::spellings(&other.name, &other.aliases).contains(folded) {
                return Some(CardNameOwner::Card(other.id));
            }
        }
        None
    }

    pub fn live_naming_cards(cards: &[PaymentCard], accounts: &[PaymentMethod]) -> Vec<PaymentCard> {
        let archived: HashSet<Uuid> = accounts.iter().filter(|a| a.archived).map(|a| a.id).collect();
        cards.iter().filter(|c| !c.archived && !archived.contains(&c.account_id)).cloned().collect()
    }

    fn spellings(name: &str, aliases: &[String]) -> HashSet<String> {
        std::iter::once(name)
            .chain(aliases.iter().map(String::as_str))
            .map(NameKey::fold)
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// A live card of an account other than `account_id` known by `spelling`.
    pub fn card_taking<'a>(
        spelling: &str,
        account_id: Option<Uuid>,
        cards: &'a [PaymentCard],
    ) -> Option<&'a PaymentCard> {
        let folded = NameKey::fold(spelling);
        if folded.is_empty() {
            return None;
        }
        cards.iter().find(|c| {
            Some(c.account_id) != account_id && !c.archived && Self::spellings(&c.name, &c.aliases).contains(&folded)
        })
    }

    /// «Сбер › Visa»; only «Сбер» when there is no card, or when the card is called like its
    /// account.
    pub fn display_name(account: &str, card: Option<&str>) -> String {
        match card {
            Some(card) if !NameKey::fold(card).is_empty() && NameKey::fold(card) != NameKey::fold(account) => {
                format!("{account}{}{card}", AccountLabels::SEPARATOR)
            }
            _ => account.to_string(),
        }
    }

    /// A picker's choice — the id of an account or of a card — as the account and the card of an
    /// operation.
    pub fn resolve(selection: Option<Uuid>, cards: &[PaymentCard]) -> (Option<Uuid>, Option<Uuid>) {
        let Some(selection) = selection else { return (None, None) };
        if let Some(card) = cards.iter().find(|c| c.id == selection) {
            return (Some(card.account_id), Some(card.id));
        }
        (Some(selection), None)
    }

    /// The live cards of an account in the order of the lists.
    pub fn ordered(cards: &[PaymentCard], account_id: Uuid) -> Vec<PaymentCard> {
        let mut list: Vec<PaymentCard> =
            cards.iter().filter(|c| c.account_id == account_id && !c.archived).cloned().collect();
        list.sort_by(Self::order);
        list
    }

    /// The order of the lists for any cards: dragged order, then name, then id.
    pub fn order(left: &PaymentCard, right: &PaymentCard) -> Ordering {
        left.sort
            .cmp(&right.sort)
            .then_with(|| compare_case_insensitive(&left.name, &right.name))
            .then_with(|| left.id.cmp(&right.id))
    }

    pub fn precedes(left: &PaymentCard, right: &PaymentCard) -> bool {
        Self::order(left, right) == Ordering::Less
    }

    /// The card a new operation starts with: the card of the last operation at its place, while
    /// that operation was on the account chosen now and the card is still live.
    pub fn card_for_new_operation(
        chosen_account: Option<Uuid>,
        last_at_place: Option<(Option<Uuid>, Option<Uuid>)>,
        cards: &[PaymentCard],
    ) -> Option<Uuid> {
        let chosen = chosen_account?;
        let (account, card_id) = last_at_place?;
        if account != Some(chosen) {
            return None;
        }
        let card_id = card_id?;
        let card = cards.iter().find(|c| c.id == card_id)?;
        (!card.archived && card.account_id == chosen).then_some(card_id)
    }

    /// The card after the account changed: it stays only when it belongs to the new account.
    pub fn card_after_account_change(
        card_id: Option<Uuid>,
        account_id: Option<Uuid>,
        cards: &[PaymentCard],
    ) -> Option<Uuid> {
        let (card_id, account_id) = (card_id?, account_id?);
        cards.iter().any(|c| c.id == card_id && c.account_id == account_id).then_some(card_id)
    }

    /// The card a purchase on the account is made with unless it says otherwise.
    pub fn default_card(account: &PaymentMethod, cards: &[PaymentCard]) -> Option<Uuid> {
        let live: Vec<&PaymentCard> = cards.iter().filter(|c| c.account_id == account.id && !c.archived).collect();
        if let Some(main) = account.main_card_id
            && live.iter().any(|c| c.id == main)
        {
            return Some(main);
        }
        (live.len() == 1).then(|| live[0].id)
    }

    /// The card of an operation on `account`, in the order the entry asks.
    pub fn operation_card(
        named: Option<Uuid>,
        without_card: bool,
        place_card: Option<Uuid>,
        account: &PaymentMethod,
        cards: &[PaymentCard],
        first_at_place: bool,
        first_purchase: FirstPurchasePayment,
    ) -> Option<Uuid> {
        if named.is_some() {
            return named;
        }
        if without_card {
            return None;
        }
        if place_card.is_some() {
            return place_card;
        }
        if first_at_place && first_purchase == FirstPurchasePayment::Account {
            return None;
        }
        Self::default_card(account, cards)
    }

    /// The main card `account` may keep: its own live card, else none.
    pub fn valid_main_card(account: &PaymentMethod, cards: &[PaymentCard]) -> Option<Uuid> {
        let main = account.main_card_id?;
        cards.iter().any(|c| c.id == main && c.account_id == account.id && !c.archived).then_some(main)
    }

    /// The account once `card_id` goes to the archive, when the card was its main one.
    pub fn account_after_archiving(account: &PaymentMethod, card_id: Uuid) -> Option<PaymentMethod> {
        if account.main_card_id != Some(card_id) {
            return None;
        }
        Some(PaymentMethod { main_card_id: None, ..account.clone() })
    }
}
