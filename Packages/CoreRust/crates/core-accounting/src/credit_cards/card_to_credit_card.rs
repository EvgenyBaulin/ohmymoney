//! Port of CoreAccounting/CreditCards/CardToCreditCard.swift.

use core_kit::kit::text;
use core_kit::model::{CreditCardTerms, CreditGrace, PaymentCard, PaymentMethod, PaymentMethodKind, Transaction};
use core_kit::{AmountE4, CalendarContext, DateOnly, Uuid};

use crate::accounts::account_names::AccountNameConflict;
use crate::accounts::account_rules::AccountRules;
use crate::operation_link::OperationLink;

/// What happens to the operations a card already paid when it gets an account of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CardPastOperations {
    /// Every operation that names the card goes with it, the ones in the bin too.
    All,
    /// Only the ones of the day and later, each by the day it was recorded on.
    OnAndAfter(DateOnly),
    /// None goes.
    None,
}

/// Why a card cannot become a credit card of its own.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CreditCardConversionIssue {
    NotFound,
    Archived,
    AlreadyCreditCard,
    Borrowed,
    NoBank,
    Terms,
    EmptyName,
    Name(AccountNameConflict),
}

/// A card moved to a debit or credit account of its own, worked out before it is written.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CreditCardConversionPlan {
    pub card: PaymentCard,
    pub account: PaymentMethod,
    pub former: PaymentMethod,
    pub left_card: PaymentCard,
    pub past: CardPastOperations,
}

impl CreditCardConversionPlan {
    /// Whether an operation goes with the card to its own account.
    pub fn moves(&self, transaction: &Transaction, calendar: &CalendarContext) -> bool {
        if transaction.card_id != Some(self.card.id) {
            return false;
        }
        if matches!(
            OperationLink::from_external_id(transaction.external_id.as_deref()),
            Some(
                OperationLink::TransferFee(_)
                    | OperationLink::Reconciliation(_)
                    | OperationLink::ReconciledBalance { .. }
            )
        ) {
            return false;
        }
        match self.past {
            CardPastOperations::All => true,
            CardPastOperations::None => false,
            CardPastOperations::OnAndAfter(day) => calendar.day_of_transaction(transaction) >= day,
        }
    }

    /// The two accounts to count right after: the former one, then the new one.
    pub fn accounts_to_reconcile(&self) -> Vec<Uuid> {
        vec![self.former.id, self.account.id]
    }
}

/// «Сделать кредиткой».
pub struct CreditCardConversion;

impl CreditCardConversion {
    pub fn offered(card: &PaymentCard, accounts: &[PaymentMethod]) -> bool {
        if card.archived {
            return false;
        }
        accounts
            .iter()
            .find(|a| a.id == card.account_id)
            .is_some_and(|a| !a.archived && !a.is_credit_card() && a.borrowed.is_none())
    }

    /// Whether the books can keep `terms`.
    pub fn terms_fit(terms: &CreditCardTerms) -> bool {
        if terms.limit_e4 <= AmountE4::ZERO {
            return false;
        }
        match terms.grace {
            CreditGrace::Statement { day, pay_days } => {
                if !(1..=31).contains(&day) || !(1..=60).contains(&pay_days) {
                    return false;
                }
            }
            CreditGrace::FromPurchase { days } => {
                if !(1..=366).contains(&days) {
                    return false;
                }
            }
        }
        [terms.min_floor_e4, terms.cash_fee_fixed_e4].iter().flatten().all(|s| *s >= AmountE4::ZERO)
    }

    pub fn plan(
        card_id: Uuid,
        terms: CreditCardTerms,
        past: CardPastOperations,
        name: Option<&str>,
        cards: &[PaymentCard],
        accounts: &[PaymentMethod],
        account_id: Uuid,
        left_card_id: Uuid,
    ) -> Result<CreditCardConversionPlan, CreditCardConversionIssue> {
        Self::separation_plan(card_id, Some(terms), past, name, cards, accounts, account_id, left_card_id)
    }

    /// Shared by debit and credit cards that acquire a separate account.
    pub(crate) fn separation_plan(
        card_id: Uuid,
        terms: Option<CreditCardTerms>,
        past: CardPastOperations,
        name: Option<&str>,
        cards: &[PaymentCard],
        accounts: &[PaymentMethod],
        account_id: Uuid,
        left_card_id: Uuid,
    ) -> Result<CreditCardConversionPlan, CreditCardConversionIssue> {
        let Some(original) = cards.iter().find(|c| c.id == card_id) else {
            return Err(CreditCardConversionIssue::NotFound);
        };
        let Some(former) = accounts.iter().find(|a| a.id == original.account_id) else {
            return Err(CreditCardConversionIssue::NotFound);
        };
        let mut former = former.clone();
        if original.archived || former.archived {
            return Err(CreditCardConversionIssue::Archived);
        }
        if former.is_credit_card() {
            return Err(CreditCardConversionIssue::AlreadyCreditCard);
        }
        if former.borrowed.is_some() {
            return Err(CreditCardConversionIssue::Borrowed);
        }
        let Some(bank_id) = former.bank_id else { return Err(CreditCardConversionIssue::NoBank) };
        if terms.as_ref().is_some_and(|t| !Self::terms_fit(t)) {
            return Err(CreditCardConversionIssue::Terms);
        }
        let trimmed = text::trimmed(name.unwrap_or(&original.name)).to_string();
        if trimmed.is_empty() {
            return Err(CreditCardConversionIssue::EmptyName);
        }
        let account = PaymentMethod {
            id: account_id,
            name: trimmed,
            kind: PaymentMethodKind::Card,
            currency: former.currency.clone(),
            group_id: former.group_id,
            sort: former.sort,
            other_currencies: former.other_currencies.clone(),
            bank_id: Some(bank_id),
            cashback_rounding: former.cashback_rounding.clone(),
            cashback_payout: former.cashback_payout.clone(),
            credit: terms,
            main_card_id: Some(original.id),
            hidden: former.hidden,
            cashback_choice_day: former.cashback_choice_day,
            ..Default::default()
        };
        let card = PaymentCard { account_id: account.id, ..original.clone() };
        let moved_cards: Vec<PaymentCard> =
            cards.iter().map(|c| if c.id == card.id { card.clone() } else { c.clone() }).collect();
        let mut all_accounts = accounts.to_vec();
        all_accounts.push(account.clone());
        if let Some(conflict) = AccountRules::name_conflict(&account, &all_accounts, &moved_cards) {
            return Err(CreditCardConversionIssue::Name(conflict));
        }
        if former.main_card_id == Some(original.id) {
            former.main_card_id = None;
        }
        let left = PaymentCard {
            id: left_card_id,
            account_id: former.id,
            name: original.name.clone(),
            aliases: original.aliases.clone(),
            sort: original.sort,
            archived: true,
            ..Default::default()
        };
        Ok(CreditCardConversionPlan { card, account, former, left_card: left, past })
    }
}
