//! Port of CoreAccounting/CreditCards/CardOwnBalance.swift.

use core_kit::Uuid;
use core_kit::model::{PaymentCard, PaymentMethod};

use crate::credit_cards::card_to_credit_card::{
    CardPastOperations, CreditCardConversion, CreditCardConversionIssue, CreditCardConversionPlan,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CardOwnBalanceIssue {
    Conversion(CreditCardConversionIssue),
    AlreadyOwnBalance,
    AccountIdInUse,
}

/// A debit card's independent balance: an ordinary account with the card as its main card,
/// whose id is the card's.
pub struct CardOwnBalance;

impl CardOwnBalance {
    pub fn is_on(card: &PaymentCard, accounts: &[PaymentMethod]) -> bool {
        card.account_id == card.id && accounts.iter().any(|a| a.id == card.account_id)
    }

    pub fn offered(card: &PaymentCard, accounts: &[PaymentMethod]) -> bool {
        !Self::is_on(card, accounts)
            && !accounts.iter().any(|a| a.id == card.id && !Self::can_reuse(a))
            && CreditCardConversion::offered(card, accounts)
    }

    pub fn plan(
        card_id: Uuid,
        past: CardPastOperations,
        name: Option<&str>,
        cards: &[PaymentCard],
        accounts: &[PaymentMethod],
        left_card_id: Uuid,
    ) -> Result<CreditCardConversionPlan, CardOwnBalanceIssue> {
        if cards.iter().find(|c| c.id == card_id).is_some_and(|c| Self::is_on(c, accounts)) {
            return Err(CardOwnBalanceIssue::AlreadyOwnBalance);
        }
        if accounts.iter().any(|a| a.id == card_id && !Self::can_reuse(a))
            || cards.iter().any(|c| c.account_id == card_id && c.id != card_id)
        {
            return Err(CardOwnBalanceIssue::AccountIdInUse);
        }
        CreditCardConversion::separation_plan(card_id, None, past, name, cards, accounts, card_id, left_card_id)
            .map_err(CardOwnBalanceIssue::Conversion)
    }

    fn can_reuse(account: &PaymentMethod) -> bool {
        account.archived && !account.is_credit_card() && account.borrowed.is_none()
    }

    /// The accounts the card may share again: live accounts of its bank that keep a balance.
    pub fn sharing_targets(card: &PaymentCard, accounts: &[PaymentMethod]) -> Vec<PaymentMethod> {
        if !Self::is_on(card, accounts) {
            return Vec::new();
        }
        let Some(own) = accounts.iter().find(|a| a.id == card.account_id) else { return Vec::new() };
        if own.archived || own.is_credit_card() || own.borrowed.is_some() {
            return Vec::new();
        }
        let Some(bank) = own.bank_id else { return Vec::new() };
        accounts
            .iter()
            .filter(|a| {
                a.id != own.id
                    && a.bank_id == Some(bank)
                    && !a.archived
                    && !a.is_credit_card()
                    && a.borrowed.is_none()
                    && a.has_balance()
            })
            .cloned()
            .collect()
    }
}
