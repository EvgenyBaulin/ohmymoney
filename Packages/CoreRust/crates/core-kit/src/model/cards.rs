//! Port of CoreKit/Model/Cards.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// A card of an account (`cards`): a physical or a virtual card, what paid. The money and the
/// balance stay on the account; an operation that names a card moves its account, so every
/// figure of money reads the account alone.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentCard {
    pub id: Uuid,
    /// The account the card belongs to (`payment_method_id`). A card never moves to another
    /// account, except when its account is merged into another or when it acquires its own
    /// balance or credit account (`CardOwnBalance`, `CreditCardConversion`).
    pub account_id: Uuid,
    pub name: String,
    /// Other names the entry line knows the card by, one per line in the database.
    pub aliases: Vec<String>,
    /// The place the owner dragged it to; 0 everywhere means alphabetical.
    pub sort: i64,
    pub archived: bool,
    /// What the card costs abroad, as the owner typed it; all empty until then.
    pub foreign: CardForeignTerms,
    /// The four digits a bank text names the card by; `nil` until typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last4: Option<String>,
    /// Whatever else the owner keeps about the card, free text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    /// The last month the card works; `nil` until typed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_on: Option<MonthKey>,
}

impl Default for PaymentCard {
    fn default() -> Self {
        PaymentCard {
            id: Uuid::new_v4(),
            account_id: Default::default(),
            name: Default::default(),
            aliases: Vec::new(),
            sort: 0,
            archived: false,
            foreign: Default::default(),
            last4: None,
            details: None,
            expires_on: None,
        }
    }
}

/// A cashback percent kept exactly, in 1/10000 of a percent: 1.5 % is 15 000. From 0 to 100 %,
/// with at most four places after the point — what a bank ever announces, and what an integer
/// column holds without a rounding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize)]
pub struct CashbackPercent {
    e4: i64,
}

/// What makes a cashback rule one of its kind: its holder — the account, and the card or none —,
/// its month or none, and its category or none. The database keeps one rule per key.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CashbackRuleKey {
    pub account_id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month: Option<MonthKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Uuid>,
}

impl Default for CashbackRuleKey {
    fn default() -> Self {
        CashbackRuleKey { account_id: Default::default(), card_id: None, month: None, category_id: None }
    }
}

/// «Category — N %», always or only in one month (`cashback_rules`): the bank's promise of what
/// a purchase of that category earns. It lives on a card, or on an account while the account
/// has no cards. Only an expectation: cashback counts as income when it is received.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CashbackRule {
    pub id: Uuid,
    /// The account of the card, or the account the rule is on when it has no card.
    pub account_id: Uuid,
    /// `nil`: the account's own rule, for an account without cards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<Uuid>,
    /// A category or a subcategory; `nil`: everything else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Uuid>,
    /// `nil`: always; a month: only in that month, as a bank's categories of the month are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub month: Option<MonthKey>,
    pub percent: CashbackPercent,
    /// «Не больше N в месяц»: the most this rule earns in one calendar month, in rubles; `nil`:
    /// no ceiling. What a month's purchases would earn beyond it is not expected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monthly_cap_e4: Option<AmountE4>,
}

impl Default for CashbackRule {
    fn default() -> Self {
        CashbackRule {
            id: Uuid::new_v4(),
            account_id: Default::default(),
            card_id: None,
            category_id: None,
            month: None,
            percent: Default::default(),
            monthly_cap_e4: None,
        }
    }
}

impl CashbackPercent {
    pub const UNITS_PER_PERCENT: i64 = 10_000;
    pub const MAX_E4: i64 = 100 * Self::UNITS_PER_PERCENT;
    pub const ZERO: CashbackPercent = CashbackPercent { e4: 0 };

    /// A percent in units of 1/10000 %, 0…100 %; `None` outside.
    pub fn from_e4(e4: i64) -> Option<Self> {
        (0..=Self::MAX_E4).contains(&e4).then_some(CashbackPercent { e4 })
    }

    /// A percent written as a decimal; `None` for more than four digits after the point or
    /// outside 0…100 %.
    pub fn from_decimal(decimal: Decimal) -> Option<Self> {
        let scaled = decimal.checked_mul(Decimal::from(Self::UNITS_PER_PERCENT))?;
        if decimal_math::round(scaled, 0) != scaled {
            return None;
        }
        Self::from_e4(decimal_math::int64_rounding(scaled).ok()?)
    }

    pub fn e4(self) -> i64 {
        self.e4
    }

    pub fn decimal(self) -> Decimal {
        Decimal::new(self.e4, 4)
    }

    /// The percent as a share of one: 5 % is 0.05.
    pub fn fraction(self) -> Decimal {
        Decimal::new(self.e4, 6)
    }
}

impl<'de> Deserialize<'de> for CashbackPercent {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Stored {
            e4: i64,
        }
        let stored = Stored::deserialize(deserializer)?;
        CashbackPercent::from_e4(stored.e4).ok_or_else(|| serde::de::Error::custom("a percent outside 0…100"))
    }
}

impl CashbackRuleKey {
    pub fn new(account_id: Uuid, card_id: Option<Uuid>, month: Option<MonthKey>, category_id: Option<Uuid>) -> Self {
        CashbackRuleKey { account_id, card_id, month, category_id }
    }
}

impl CashbackRule {
    pub fn key(&self) -> CashbackRuleKey {
        CashbackRuleKey::new(self.account_id, self.card_id, self.month, self.category_id)
    }
}

impl Transaction {
    /// The cashback the owner typed for an expense, in the currency that moved on the account.
    pub fn kept_cashback(&self) -> Option<Money> {
        let cashback = self.cashback.as_ref()?;
        if self.kind != TransactionKind::Expense
            || cashback.currency != self.moved_money().currency
            || cashback.amount.is_negative()
        {
            return None;
        }
        Some(cashback.clone())
    }
}
