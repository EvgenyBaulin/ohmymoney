//! Port of CoreAccounting/Accounts/BorrowedCardRules.swift.

use std::cmp::Ordering;

use core_kit::kit::text;
use core_kit::model::{
    Category, CategoryKind, CategorySource, Debt, DebtDirection, PaymentMethod, TransactionDraft, TransactionKind,
    Transfer,
};
use core_kit::{CurrencyCode, Uuid, string_enum};

use crate::category_tree::CategoryTree;

/// Where money moved from someone else's card to an account of the owner is written.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BorrowedIncomeCategoryChoice {
    /// A live income category of the owner's.
    Existing(Uuid),
    /// The category is in the archive — itself, its parent, or both: it comes back live.
    Revive(Uuid, Option<Uuid>),
    /// No such category: a top-level one is made, named by the key in the interface language.
    Create(String),
}

/// Why an account cannot be saved as someone else's card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BorrowedCardIssue {
    Main,
    CreditCard,
    Deposit,
    Cushion,
}

string_enum! {
    /// What money of the owner moved onto someone else's card is.
    pub enum BorrowedTransferPurpose {
        Advance = "advance",
        Gift = "gift",
        DebtRepayment = "debtRepayment",
    }
}

/// The rules of someone else's card: its spending is the owner's, it keeps no balance, money
/// moved from it is income from the person whose card it is.
pub struct BorrowedCardRules;

const DEFAULT_INCOME_NAMES: &[&str] = &["помощь семьи", "family help"];
const GIFT_NAMES: &[&str] = &["подарки", "gifts"];

fn named(category: &Category, names: &[&str]) -> bool {
    names.contains(&text::trimmed_spaces(&category.name).to_lowercase().as_str())
}

fn by_sort(left: &&Category, right: &&Category) -> Ordering {
    left.sort.cmp(&right.sort).then_with(|| left.id.cmp(&right.id))
}

impl BorrowedCardRules {
    pub const DEFAULT_INCOME_NAME_KEY: &'static str = "borrowed.category.familyHelp";
    pub const GIFT_NAME_KEY: &'static str = "borrowed.category.gifts";

    /// Why `account` cannot be someone else's card, or `None` when it can.
    pub fn issue(account: &PaymentMethod) -> Option<BorrowedCardIssue> {
        if !account.is_borrowed() {
            return None;
        }
        if account.is_default {
            return Some(BorrowedCardIssue::Main);
        }
        if account.is_credit_card() {
            return Some(BorrowedCardIssue::CreditCard);
        }
        if account.interest.is_some() {
            return Some(BorrowedCardIssue::Deposit);
        }
        if account.cushion {
            return Some(BorrowedCardIssue::Cushion);
        }
        None
    }

    /// The category a transfer from `card` to an account of the owner is written in.
    pub fn income_category(card: &PaymentMethod, categories: &[Category]) -> BorrowedIncomeCategoryChoice {
        let tree = CategoryTree::new(categories);
        let is_owners_income = |c: &Category| c.kind == CategoryKind::Income && tree.system_role(Some(c.id)).is_none();
        let is_live =
            |c: &Category| is_owners_income(c) && !c.archived && !tree.parent(Some(c.id)).is_some_and(|p| p.archived);
        let revival = |c: &Category| {
            let parent = tree.parent(Some(c.id));
            BorrowedIncomeCategoryChoice::Revive(c.id, parent.filter(|p| p.archived).map(|p| p.id))
        };
        let chosen = card.borrowed.as_ref().and_then(|b| b.income_category_id).and_then(|id| tree.get(id));
        if let Some(chosen) = chosen
            && is_live(chosen)
        {
            return BorrowedIncomeCategoryChoice::Existing(chosen.id);
        }
        let mut found: Vec<&Category> = categories
            .iter()
            .filter(|c| c.parent_id.is_none() && is_owners_income(c) && named(c, DEFAULT_INCOME_NAMES))
            .collect();
        found.sort_by(by_sort);
        if let Some(live) = found.iter().find(|c| is_live(c)) {
            return BorrowedIncomeCategoryChoice::Existing(live.id);
        }
        if let Some(chosen) = chosen
            && is_owners_income(chosen)
        {
            return revival(chosen);
        }
        if let Some(archived) = found.first() {
            return revival(archived);
        }
        BorrowedIncomeCategoryChoice::Create(Self::DEFAULT_INCOME_NAME_KEY.to_string())
    }

    /// The category a gift to the person whose card it is is written in.
    pub fn gift_category(categories: &[Category]) -> BorrowedIncomeCategoryChoice {
        let tree = CategoryTree::new(categories);
        let mut found: Vec<&Category> = categories
            .iter()
            .filter(|c| {
                c.parent_id.is_none()
                    && c.kind == CategoryKind::Expense
                    && tree.system_role(Some(c.id)).is_none()
                    && named(c, GIFT_NAMES)
            })
            .collect();
        found.sort_by(by_sort);
        if let Some(live) = found.iter().find(|c| !c.archived) {
            return BorrowedIncomeCategoryChoice::Existing(live.id);
        }
        if let Some(archived) = found.first() {
            return BorrowedIncomeCategoryChoice::Revive(archived.id, None);
        }
        BorrowedIncomeCategoryChoice::Create(Self::GIFT_NAME_KEY.to_string())
    }

    /// The debt a repayment to the person whose card it is pays: an open debt the owner owes that
    /// person, in the currency that left his account; the first by name.
    pub fn debt_to_repay<'a>(card: &PaymentMethod, currency: &CurrencyCode, debts: &'a [Debt]) -> Option<&'a Debt> {
        let person = card.borrowed.as_ref()?.person_id?;
        debts
            .iter()
            .filter(|d| {
                d.deleted_at.is_none()
                    && !d.closed
                    && d.direction == DebtDirection::IOwe
                    && d.person_id == Some(person)
                    && d.currency == *currency
            })
            .min_by(|l, r| l.name.cmp(&r.name).then_with(|| l.id.cmp(&r.id)))
    }

    /// A gift as the spending it is.
    pub fn gift_draft(transfer: &Transfer, category_id: Uuid) -> TransactionDraft {
        Self::draft(
            TransactionKind::Expense,
            transfer,
            transfer.from_currency.clone(),
            transfer.from_amount_e4,
            transfer.from_account_id,
            category_id,
        )
    }

    /// Whether a transfer from `from_account_id` is income from someone else's card.
    pub fn is_income(from_account_id: Option<Uuid>, accounts: &[PaymentMethod]) -> bool {
        let Some(from) = from_account_id else { return false };
        accounts.iter().find(|a| a.id == from).is_some_and(|a| a.is_borrowed())
    }

    /// Money moved from someone else's card to an account of the owner, as the income it is.
    pub fn income_draft(transfer: &Transfer, category_id: Uuid) -> TransactionDraft {
        Self::draft(
            TransactionKind::Income,
            transfer,
            transfer.to_currency.clone(),
            transfer.to_amount_e4,
            transfer.to_account_id,
            category_id,
        )
    }

    fn draft(
        kind: TransactionKind,
        transfer: &Transfer,
        currency: CurrencyCode,
        amount: core_kit::AmountE4,
        account: Uuid,
        category_id: Uuid,
    ) -> TransactionDraft {
        let mut draft = TransactionDraft {
            kind,
            occurred_at: transfer.occurred_at,
            currency,
            amount,
            note: transfer.note.clone(),
            payment_method_id: Some(account),
            ..Default::default()
        };
        draft.normalize_single_part();
        draft.parts[0].category_id = Some(category_id);
        draft.parts[0].category_source = CategorySource::System;
        draft
    }
}
