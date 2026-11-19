//! Port of CoreKit/Model/Enums.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

string_enum! {
    /// Raw values match the SQL schema in `Schema/` exactly: the same strings are stored by
    /// the macOS app today and must be readable by the future Windows port.
    pub enum TransactionKind {
        Expense = "expense",
        Income = "income",
        Refund = "refund",
        Reimbursement = "reimbursement",
    }
}

string_enum! {
    pub enum CategoryKind {
        Expense = "expense",
        Income = "income",
    }
}

string_enum! {
    /// How good a piece of spending is for me. Income has no quality.
    pub enum Quality {
        Good = "good",
        Neutral = "neutral",
        Bad = "bad",
    }
}

string_enum! {
    /// Which rule produced the quality, in the order the rules are applied.
    pub enum QualitySource {
        System = "system",
        History = "history",
        Category = "category",
        Manual = "manual",
    }
}

string_enum! {
    pub enum CategorySource {
        Manual = "manual",
        History = "history",
        Model = "model",
        Template = "template",
        Imported = "import",
        System = "system",
    }
}

string_enum! {
    /// Categories the app owns: they cannot be renamed, deleted or given a limit.
    pub enum SystemRole {
        Goals = "goals",
        Loans = "loans",
        Unknown = "unknown",
        Surcharges = "surcharges",
    }
}

string_enum! {
    /// Analytics-only split. It never changes whether something counts as my spending.
    pub enum ForWhom {
        Me = "me",
        Partner = "partner",
        Friends = "friends",
        Family = "family",
        Other = "other",
    }
}

string_enum! {
    pub enum PersonRelation {
        Family = "family",
        Partner = "partner",
        Friend = "friend",
        Other = "other",
    }
}

string_enum! {
    pub enum PaymentMethodKind {
        Card = "card",
        Cash = "cash",
        Account = "account",
        Other = "other",
    }
}

string_enum! {
    pub enum EventKind {
        Birthday = "birthday",
        NewYear = "new_year",
        Trip = "trip",
        Holiday = "holiday",
        Other = "other",
    }
}

string_enum! {
    /// A part paid for someone else: it is not my spending until it is written off.
    pub enum ReimbursementStatus {
        Expected = "expected",
        Returned = "returned",
        WrittenOff = "written_off",
    }
}

string_enum! {
    pub enum RateSource {
        Cbr = "cbr",
        CbrMirror = "cbr_mirror",
        Manual = "manual",
        Imported = "import",
        /// The price of a coin from the network. Not protected: the next price of the day replaces it.
        Coingecko = "coingecko",
    }
}

string_enum! {
    pub enum DebtDirection {
        IOwe = "i_owe",
        OwedToMe = "owed_to_me",
    }
}

string_enum! {
    pub enum DebtType {
        Loan = "loan",
        CreditCard = "credit_card",
        Installment = "installment",
        Personal = "personal",
    }
}

string_enum! {
    /// `existing` — a debt I already had: its payments are expenses in Loans.
    /// `purchase` — something bought on credit here: the expense is recorded once, at purchase.
    pub enum DebtOrigin {
        Existing = "existing",
        Purchase = "purchase",
    }
}

string_enum! {
    pub enum DebtEntryKind {
        Borrowed = "borrowed",
        Offset = "offset",
        Payment = "payment",
        TransferIn = "transfer_in",
        TransferOut = "transfer_out",
        Adjustment = "adjustment",
    }
}

string_enum! {
    pub enum ScheduledKind {
        Bill = "bill",
        Subscription = "subscription",
    }
}

string_enum! {
    pub enum Frequency {
        Weekly = "weekly",
        Monthly = "monthly",
        Yearly = "yearly",
    }
}

string_enum! {
    pub enum ExpectedIncomeKind {
        OneOff = "one_off",
        Recurring = "recurring",
    }
}

string_enum! {
    /// What a payout of a holding is (`expected_income.payout_kind`).
    pub enum PayoutKind {
        Dividend = "dividend",
        Coupon = "coupon",
    }
}

string_enum! {
    pub enum BudgetScope {
        Category = "category",
        BadTotal = "bad_total",
        ForWhom = "for_whom",
    }
}

string_enum! {
    pub enum LimitStatus {
        Ok = "ok",
        Warning = "warning",
        Over = "over",
    }
}

impl TransactionKind {
    /// Refunds and reimbursements move money back to me, so they never create new spending.
    pub fn reduces_spending(self) -> bool {
        self == Self::Refund || self == Self::Reimbursement
    }

    /// The kind of category an operation of this kind is filed under.
    pub fn category_kind(self) -> CategoryKind {
        if self == Self::Income { CategoryKind::Income } else { CategoryKind::Expense }
    }

    /// Only spending is rated good, neutral or bad: an expense, and a refund.
    pub fn has_quality(self) -> bool {
        self == Self::Expense || self == Self::Refund
    }
}

impl RateSource {
    /// Manual rates and rates that came with an import are never overwritten automatically.
    pub fn is_protected(self) -> bool {
        self == Self::Manual || self == Self::Imported
    }

    /// The mark an operation stores for a rate taken from this source.
    pub fn operation_mark(self) -> RateSource {
        if self == Self::Coingecko { Self::Cbr } else { self }
    }
}
