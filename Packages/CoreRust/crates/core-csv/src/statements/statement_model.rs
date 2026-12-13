//! What a statement reader makes of a file: the operations in one shape whatever the bank, the
//! lines it could not read, the facts of the head and foot, and the checks against them.

use core_kit::kit::name_key::NameKey;
use core_kit::{AmountE4, CurrencyCode, DateOnly};
use serde::{Deserialize, Serialize};

use super::statement_text::{civil, digits};

/// A local moment of the bank: a day and, when the file gives one, the minute of that day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementMoment {
    pub day: DateOnly,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minute_of_day: Option<i64>,
}

impl StatementMoment {
    pub fn new(day: DateOnly, minute_of_day: Option<i64>) -> Self {
        StatementMoment { day, minute_of_day }
    }

    pub fn day(day: DateOnly) -> Self {
        StatementMoment { day, minute_of_day: None }
    }

    /// Minutes since 1970-01-01 00:00 of the bank's clock; `None` without a time.
    pub fn absolute_minutes(&self) -> Option<i64> {
        self.minute_of_day.map(|minute| civil::day_number(self.day) * 1440 + minute)
    }

    pub fn minutes(from: &StatementMoment, to: &StatementMoment) -> Option<i64> {
        Some(to.absolute_minutes()? - from.absolute_minutes()?)
    }

    pub fn days(from: DateOnly, to: DateOnly) -> i64 {
        civil::day_number(to) - civil::day_number(from)
    }
}

impl PartialOrd for StatementMoment {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// By day, then by minute; a moment without a time comes before every time of its day.
impl Ord for StatementMoment {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.day.cmp(&other.day).then((self.minute_of_day.unwrap_or(-1)).cmp(&other.minute_of_day.unwrap_or(-1)))
    }
}

core_kit::string_enum! {
    /// What the bank said of a line.
    pub enum StatementStatus {
        Posted = "posted",
        Pending = "pending",
        Declined = "declined",
        Unknown = "unknown",
    }
}

core_kit::string_enum! {
    /// What a line is, read from its wording.
    pub enum StatementOperationKind {
        Purchase = "purchase",
        PurchaseRefund = "purchaseRefund",
        CardCredit = "cardCredit",
        ServicePayment = "servicePayment",
        MobileTopUp = "mobileTopUp",
        SbpTransferOut = "sbpTransferOut",
        SbpTransferIn = "sbpTransferIn",
        PersonTransferOut = "personTransferOut",
        PersonTransferIn = "personTransferIn",
        OwnContractTransferOut = "ownContractTransferOut",
        OwnContractTransferIn = "ownContractTransferIn",
        CardTransferOut = "cardTransferOut",
        UnnamedTransferIn = "unnamedTransferIn",
        TransferFee = "transferFee",
        BankFee = "bankFee",
        BankInterestCharge = "bankInterestCharge",
        DepositInterest = "depositInterest",
        CashbackPayout = "cashbackPayout",
        CashbackCompensation = "cashbackCompensation",
        LoanProceeds = "loanProceeds",
        LoanRepayment = "loanRepayment",
        ContractIncome = "contractIncome",
        CashDeposit = "cashDeposit",
        SavingsDeposit = "savingsDeposit",
        SavingsWithdrawal = "savingsWithdrawal",
        RawCardLine = "rawCardLine",
        Unknown = "unknown",
    }
}

/// Who is on the other side of a line, as far as its text names them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementCounterparty {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_mask: Option<String>,
}

impl StatementCounterparty {
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.phone.is_none()
            && self.bank_name.is_none()
            && self.contract_ref.is_none()
            && self.card_mask.is_none()
    }
}

/// One line of a statement, whatever the bank: the amount is signed (money in is positive).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedOperation {
    #[serde(rename = "profileID")]
    pub profile_id: String,
    pub source_index: i64,
    pub account_ref: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_tail: Option<String>,
    pub moment: StatementMoment,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posted_on: Option<DateOnly>,
    pub status: StatementStatus,
    pub amount: AmountE4,
    pub currency: CurrencyCode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_amount: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_currency: Option<CurrencyCode>,
    pub kind: StatementOperationKind,
    pub description: String,
    pub counterparty: StatementCounterparty,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merchant: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "documentID")]
    pub document_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cashback_accrued: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cashback_month: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee_amount: Option<AmountE4>,
}

impl Default for ImportedOperation {
    fn default() -> Self {
        ImportedOperation {
            profile_id: String::new(),
            source_index: 0,
            account_ref: String::new(),
            card_tail: None,
            moment: StatementMoment::day(DateOnly::new(1970, 1, 1)),
            posted_on: None,
            status: StatementStatus::Posted,
            amount: AmountE4::ZERO,
            currency: CurrencyCode::new("RUB"),
            account_amount: None,
            account_currency: None,
            kind: StatementOperationKind::Unknown,
            description: String::new(),
            counterparty: StatementCounterparty::default(),
            merchant: None,
            message: None,
            mcc: None,
            bank_category: None,
            comment: None,
            document_id: None,
            cashback_accrued: None,
            cashback_month: None,
            fee_amount: None,
        }
    }
}

impl ImportedOperation {
    pub fn is_income(&self) -> bool {
        !self.amount.is_negative()
    }

    /// The key of the place the line is about: the merchant, else the person, else the phone,
    /// else the description, folded.
    pub fn place_key(&self) -> String {
        let source = self
            .merchant
            .as_deref()
            .or(self.counterparty.name.as_deref())
            .or(self.counterparty.phone.as_deref())
            .unwrap_or(&self.description);
        NameKey::fold(source)
    }
}

core_kit::string_enum! {
    /// Why a line was not read.
    pub enum StatementUnparsedReason {
        ColumnCountMismatch = "columnCountMismatch",
        BadDate = "badDate",
        BadAmount = "badAmount",
        AmountColumnsConflict = "amountColumnsConflict",
        SignContradictsDirection = "signContradictsDirection",
        UnreadableLine = "unreadableLine",
    }
}

/// A line that was not imported, with the sum it carries when that can be read.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementUnparsedLine {
    pub source_index: i64,
    pub reason: StatementUnparsedReason,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<AmountE4>,
}

/// The facts of the head and the foot of a statement.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementHeader {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contract_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened_on: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_from: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_to: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer_income: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer_expense: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closing_balance: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balance_currency: Option<CurrencyCode>,
}

impl StatementHeader {
    /// The last four digits of the account (else of the contract), `None` when neither has digits.
    pub fn account_tail(&self) -> Option<String> {
        let number = self.account_number.as_deref().or(self.contract_number.as_deref())?;
        let digits = digits(number);
        if digits.is_empty() { None } else { Some(digits[digits.len().saturating_sub(4)..].to_string()) }
    }
}

core_kit::string_enum! {
    pub enum StatementCheckKind {
        FooterTotals = "footerTotals",
        SignMatchesDirection = "signMatchesDirection",
        OneAmountPerRow = "oneAmountPerRow",
        DatesInPeriod = "datesInPeriod",
    }
}

/// One check of the read lines against the statement's own facts.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementCheck {
    pub kind: StatementCheckKind,
    pub passed: bool,
    pub blocking: bool,
    pub missing_income: AmountE4,
    pub missing_expense: AmountE4,
    pub violations: i64,
}

impl StatementCheck {
    pub fn new(kind: StatementCheckKind, passed: bool, blocking: bool) -> Self {
        StatementCheck {
            kind,
            passed,
            blocking,
            missing_income: AmountE4::ZERO,
            missing_expense: AmountE4::ZERO,
            violations: 0,
        }
    }
}

/// Everything read from one file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementParseResult {
    #[serde(rename = "profileID")]
    pub profile_id: String,
    pub header: StatementHeader,
    /// Operations to import, in file order. Declined ones are not here.
    pub operations: Vec<ImportedOperation>,
    pub declined: Vec<ImportedOperation>,
    pub unparsed: Vec<StatementUnparsedLine>,
    pub checks: Vec<StatementCheck>,
    pub used_legacy_encoding: bool,
}

impl StatementParseResult {
    /// Raiffeisen PDF totals must reconcile before import. Existing formats allow a totals
    /// discrepancy for review.
    pub fn is_importable(&self) -> bool {
        !self.checks.iter().any(|c| {
            c.blocking
                && !c.passed
                && (c.kind != StatementCheckKind::FooterTotals || self.profile_id == "raiffeisen-pdf-v1")
        })
    }

    pub fn unparsed_sum(&self) -> AmountE4 {
        AmountE4::sum(self.unparsed.iter().filter_map(|line| line.amount))
    }
}

/// What a file turned out to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatementOutcome {
    Parsed(Box<StatementParseResult>),
    UnknownFormat { header_hint: Vec<String> },
    Unreadable,
}
