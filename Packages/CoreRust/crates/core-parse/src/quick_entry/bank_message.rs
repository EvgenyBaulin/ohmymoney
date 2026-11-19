//! A bank's message about one operation, read into its parts.

use serde::{Deserialize, Serialize};

use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::kit::number_text::NumberText;
use core_kit::kit::text;
use core_kit::model::{MerchantCode, TransactionKind};
use core_kit::{AmountE4, CurrencyCode, DateOnly, Money};

core_kit::string_enum! {
    pub enum BankBrand {
        Sber = "sber",
        Tbank = "tbank",
        Vtb = "vtb",
        Raiffeisen = "raiffeisen",
        Alfa = "alfa",
        Unknown = "unknown",
    }
}

core_kit::string_enum! {
    pub enum BankOperation {
        Purchase = "purchase",
        CashWithdrawal = "cashWithdrawal",
        TransferOut = "transferOut",
        TransferIn = "transferIn",
        Income = "income",
        Refund = "refund",
        Fee = "fee",
    }
}

impl BankOperation {
    pub fn kind(self) -> TransactionKind {
        match self {
            Self::Purchase | Self::CashWithdrawal | Self::TransferOut | Self::Fee => TransactionKind::Expense,
            Self::TransferIn | Self::Income => TransactionKind::Income,
            Self::Refund => TransactionKind::Refund,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BankMessage {
    pub bank: BankBrand,
    pub operation: BankOperation,
    pub money: Money,
    pub merchant: Option<String>,
    pub card_last4: Option<String>,
    pub is_account_digits: bool,
    pub balance: Option<Money>,
    pub time: Option<TimeOfDay>,
    pub day: Option<DateOnly>,
    pub source: String,
    pub fee: Option<Money>,
    pub cashback: Option<Money>,
    pub available_balance: Option<Money>,
    pub mcc: Option<i64>,
    pub syncid: Option<String>,
    pub comment: Option<String>,
    pub format_id: Option<String>,
}

impl BankMessage {
    /// Whether a message with a balance offers a reconciliation without being asked.
    pub const RECONCILE_OFFERED_BY_DEFAULT: bool = false;

    pub fn new(operation: BankOperation, money: Money) -> Self {
        BankMessage {
            bank: BankBrand::Unknown,
            operation,
            money,
            merchant: None,
            card_last4: None,
            is_account_digits: false,
            balance: None,
            time: None,
            day: None,
            source: String::new(),
            fee: None,
            cashback: None,
            available_balance: None,
            mcc: None,
            syncid: None,
            comment: None,
            format_id: None,
        }
    }

    pub fn kind(&self) -> TransactionKind {
        self.operation.kind()
    }

    pub fn merchant_code(&self) -> Option<String> {
        MerchantCode::normalized_number(self.mcc)
    }

    /// The fields an operation keeps of the message; `None` when it keeps none.
    pub fn stored_fields(&self) -> Option<BankStoredFields> {
        let fields = BankStoredFields::new(self.merchant_code().as_deref(), self.fee.clone());
        if fields.mcc.is_none() && fields.fee.is_none() { None } else { Some(fields) }
    }

    /// The entry line the message comes to: the shop and the sum, a «+» for money that came,
    /// «возврат» for a refund, and the cashback the message names as the line's own phrase.
    pub fn suggested_line(&self, merchant_name: Option<&str>) -> String {
        let name = text::trimmed_spaces(merchant_name.or(self.merchant.as_deref()).unwrap_or("")).to_string();
        let mut amount = Self::plain(self.money.amount);
        if self.money.currency != CurrencyCode::rub() {
            amount = format!("{amount} {}", self.money.currency.code);
        }
        let words: Vec<String> = match self.operation {
            BankOperation::Purchase | BankOperation::TransferOut | BankOperation::Fee => vec![name, amount],
            BankOperation::CashWithdrawal => {
                vec![if name.is_empty() { "снятие наличных".into() } else { name }, amount]
            }
            BankOperation::Income | BankOperation::TransferIn => vec![name, format!("+{amount}")],
            BankOperation::Refund => vec!["возврат".into(), name, amount],
        };
        let mut kept: Vec<String> = words.into_iter().filter(|w| !w.is_empty()).collect();
        // The cashback goes in as the entry line's own phrase; a figure in another currency
        // than the amount would be read as the amount's.
        if self.kind() == TransactionKind::Expense
            && let Some(cashback) = &self.cashback
            && cashback.amount > AmountE4::ZERO
            && cashback.currency == self.money.currency
        {
            kept.push("кэшбэк".into());
            kept.push(Self::plain(cashback.amount));
        }
        kept.join(" ")
    }

    pub(crate) fn plain(amount: AmountE4) -> String {
        NumberText::plain(amount.decimal())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BankStoredFields {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee: Option<Money>,
}

impl BankStoredFields {
    pub fn new(mcc: Option<&str>, fee: Option<Money>) -> Self {
        BankStoredFields { mcc: MerchantCode::normalized(mcc), fee }
    }

    /// The fee in `currency`, when there is one above zero.
    pub fn commission(&self, currency: &CurrencyCode) -> Option<AmountE4> {
        let fee = self.fee.as_ref()?;
        (fee.amount > AmountE4::ZERO && fee.currency == *currency).then_some(fee.amount)
    }
}
