//! Port of CoreKit/Model/BorrowedCard.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// Someone else's money the owner pays with: a parent's card, a partner's, a company card
/// (`payment_methods.borrowed*`). The terms make an account «чужая карта»:
///
/// * What is bought with it is the owner's spending like any other — «Мои расходы», analytics,
///   categories and limits count it, with the cut «с чужой карты <имя>».
/// * Its money is not the owner's: the account has no balance at all — nothing is counted on it,
///   it is in no total, no group, no capital and no forecast, and it never takes from «Можно
///   тратить» or the free sum.
/// * Money moved from it to an account of the owner is income from the person whose card it is,
///   in `incomeCategoryId`; money of the owner is never moved onto it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BorrowedCardTerms {
    /// Whose card it is: a person of the reference book; `nil`: not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_id: Option<Uuid>,
    /// The income category a transfer from the card to an account of the owner is written in;
    /// `nil`: the default one, «Помощь семьи».
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub income_category_id: Option<Uuid>,
}

impl Default for BorrowedCardTerms {
    fn default() -> Self {
        BorrowedCardTerms { person_id: None, income_category_id: None }
    }
}

impl PaymentMethod {
    /// Someone else's card: its spending is the owner's, its balance is not his money.
    pub fn is_borrowed(&self) -> bool {
        self.borrowed.is_some()
    }

    /// Whether the account keeps a balance of the owner's money: every account but someone
    /// else's card.
    pub fn has_balance(&self) -> bool {
        self.borrowed.is_none()
    }
}
