//! Port of CoreKit/Model/Transaction.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// One operation as a whole. Amounts live in its parts; `amountE4` is their total.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transaction {
    pub id: Uuid,
    pub kind: TransactionKind,
    pub occurred_at: Instant,
    pub currency: CurrencyCode,
    pub amount_e4: AmountE4,
    /// The expression the user typed, kept verbatim: "(1000+600)/2".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_expr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<Decimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_date: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_source: Option<RateSource>,
    pub rate_provisional: bool,
    pub amount_rub_e4: AmountE4,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_id: Option<Uuid>,
    /// The account the money moved on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_method_id: Option<Uuid>,
    /// What the account moved when it does not hold `currency`: its main currency and the
    /// amount the bank showed, never estimated. Both `nil` when the account holds `currency`
    /// and moved by `amountE4` itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_currency: Option<CurrencyCode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_amount_e4: Option<AmountE4>,
    /// Income only: which month the money is for. Defaults to the month of the date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_month: Option<MonthKey>,
    /// Payment against a debt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_id: Option<Uuid>,
    /// Purchase made on credit or in instalments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit_debt_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_batch_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,
    pub created_at: Instant,
    pub updated_at: Instant,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<Instant>,
    /// The card that paid: always a card of `paymentMethodId`, which is what moves the money.
    /// `nil`: the account itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<Uuid>,
    /// The cashback the owner typed for this operation, in the currency that moved on the
    /// account — an expectation, never income. `nil`: the card's rules say what to expect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cashback: Option<Money>,
    /// The identifier of the time zone the operation was recorded in (`Asia/Makassar`); `nil`
    /// reads as Moscow, where every operation of the earlier versions was recorded. The day and
    /// the time of day the operation is shown on are read in this zone (`TravelDay`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_zone_id: Option<String>,
    /// The owner marked the whole operation as a one-off (a laptop, a repair): it leaves the
    /// averages and the forecasts and stays in every total and every limit.
    pub is_one_off: bool,
    /// Where the operation came from: `manual`, `statement`, `screenshot` or `receipt`; `nil`
    /// reads as `manual`. Kept as the stored text so a value a newer build writes survives
    /// (`StatementOperationRecord` of `CoreCSV` has the typed form).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// What the bank said of the operation: `posted`, `pending`, `declined` or `unknown`; `nil`
    /// reads as `posted`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bank_status: Option<String>,
    /// The day the bank posted the operation, when it is not the day of the operation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posted_on: Option<DateOnly>,
    /// The versioned hash of a statement line, which finds the same line when the same period is
    /// loaded again; never the text of the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dedup_key: Option<String>,
    /// The last day of the warranty of what the operation bought; `nil`: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warranty_until: Option<DateOnly>,
    /// Where the original of the warranty or the receipt lies, in the owner's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warranty_where: Option<String>,
    /// The last day the goods can be returned; `nil`: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_until: Option<DateOnly>,
    /// How much the price fell for the owner (a coupon, points), in the currency of the operation;
    /// `nil`: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discount_e4: Option<AmountE4>,
    /// The owner's answer to «would you buy it again»; `nil`: not asked or not answered yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regret: Option<PurchaseRegret>,
    /// The day the question about regret was put.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regret_asked_on: Option<DateOnly>,
    /// A refund of the purchase is expected to reach the account by this day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refund_waiting_until: Option<DateOnly>,
    /// The mileage of the car at a fill-up, whole kilometres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub odometer_km: Option<i64>,
    /// The fiscal numbers of the cash receipt the operation was recorded or completed from;
    /// `nil`: none was read. The same receipt read again finds this operation instead of making
    /// another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<ReceiptNumbers>,
    /// The merchant category code the bank gave the shop, four digits (`MerchantCode`); `nil`: not
    /// known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcc: Option<String>,
    /// What the text of the bank says it took on top of the operation, in the currency of the
    /// operation. Informational: it is no operation of its own and moves no balance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee_e4: Option<AmountE4>,
}

impl Default for Transaction {
    fn default() -> Self {
        Transaction {
            id: Uuid::new_v4(),
            kind: Default::default(),
            occurred_at: Default::default(),
            currency: CurrencyCode::rub(),
            amount_e4: Default::default(),
            amount_expr: None,
            rate: None,
            rate_date: None,
            rate_source: None,
            rate_provisional: false,
            amount_rub_e4: Default::default(),
            note: None,
            place_id: None,
            payment_method_id: None,
            account_currency: None,
            account_amount_e4: None,
            period_month: None,
            debt_id: None,
            credit_debt_id: None,
            import_batch_id: None,
            external_id: None,
            created_at: Instant::now(),
            updated_at: Instant::now(),
            deleted_at: None,
            card_id: None,
            cashback: None,
            time_zone_id: None,
            is_one_off: false,
            source: None,
            bank_status: None,
            posted_on: None,
            dedup_key: None,
            warranty_until: None,
            warranty_where: None,
            return_until: None,
            discount_e4: None,
            regret: None,
            regret_asked_on: None,
            refund_waiting_until: None,
            odometer_km: None,
            receipt: None,
            mcc: None,
            fee_e4: None,
        }
    }
}

/// A part of an operation. Every operation has at least one; parts add up to the total.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionPart {
    pub id: Uuid,
    pub transaction_id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Uuid>,
    pub category_source: CategorySource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<Quality>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality_source: Option<QualitySource>,
    pub amount_e4: AmountE4,
    pub amount_rub_e4: AmountE4,
    pub for_whom: ForWhom,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_person_id: Option<Uuid>,
    /// Paid for somebody else and expected back. Such a part is not my spending.
    pub reimbursable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debtor_person_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reimbursement_status: Option<ReimbursementStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// A refund part: the part of a purchase it takes money back from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refund_of_part_id: Option<Uuid>,
    /// The tax deduction the money of this part counts towards; `nil` — none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_deduction: Option<TaxDeductionKind>,
}

impl Default for TransactionPart {
    fn default() -> Self {
        TransactionPart {
            id: Uuid::new_v4(),
            transaction_id: Default::default(),
            category_id: None,
            category_source: CategorySource::Manual,
            quality: None,
            quality_source: None,
            amount_e4: Default::default(),
            amount_rub_e4: Default::default(),
            for_whom: ForWhom::Me,
            for_person_id: None,
            reimbursable: false,
            debtor_person_id: None,
            reimbursement_status: None,
            event_id: None,
            goal_id: None,
            note: None,
            refund_of_part_id: None,
            tax_deduction: None,
        }
    }
}

/// An operation with its parts, as the app and the reports work with it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionEntry {
    pub transaction: Transaction,
    pub parts: Vec<TransactionPart>,
}

impl Default for TransactionEntry {
    fn default() -> Self {
        TransactionEntry { transaction: Default::default(), parts: Default::default() }
    }
}

impl Transaction {
    /// An operation as the Swift initializer makes one: its rubles are its amount until a rate
    /// says otherwise, and a merchant code is kept as four digits or not at all.
    pub fn new(kind: TransactionKind, occurred_at: Instant, currency: CurrencyCode, amount_e4: AmountE4) -> Self {
        Transaction { kind, occurred_at, currency, amount_e4, amount_rub_e4: amount_e4, ..Default::default() }
    }

    /// What the Swift initializer does to what it is given: the merchant code normalized.
    pub fn normalized(mut self) -> Self {
        self.mcc = MerchantCode::normalized(self.mcc.as_deref());
        self
    }

    pub fn is_deleted(&self) -> bool {
        self.deleted_at.is_some()
    }

    /// What moved on the account: the amount the bank showed in the account's currency when
    /// there is one, else the amount of the operation.
    pub fn moved_money(&self) -> Money {
        match (&self.account_currency, self.account_amount_e4) {
            (Some(currency), Some(amount)) => Money::new(amount, currency.clone()),
            _ => Money::new(self.amount_e4, self.currency.clone()),
        }
    }
}

impl TransactionPart {
    /// A part whose rubles are its amount until a rate says otherwise.
    pub fn new(transaction_id: Uuid, amount_e4: AmountE4) -> Self {
        TransactionPart { transaction_id, amount_e4, amount_rub_e4: amount_e4, ..Default::default() }
    }
}

impl TransactionEntry {
    pub fn id(&self) -> Uuid {
        self.transaction.id
    }

    pub fn is_split(&self) -> bool {
        self.parts.len() > 1
    }

    pub fn parts_balance(&self) -> AmountE4 {
        self.transaction.amount_e4 - AmountE4::sum(self.parts.iter().map(|p| p.amount_e4))
    }

    pub fn is_balanced(&self) -> bool {
        !self.parts.is_empty() && self.parts_balance().is_zero()
    }

    /// The edit put over the record it edits: what belongs to the record and not to the form —
    /// when it was made, where it came from, the zone of an unmoved moment, the status of a part
    /// paid for somebody else — is taken from `current`.
    pub fn rebased(&self, current: &TransactionEntry) -> TransactionEntry {
        let mut rebased = self.clone();
        let (t, c) = (&mut rebased.transaction, &current.transaction);
        t.created_at = c.created_at;
        t.import_batch_id = c.import_batch_id;
        t.external_id = c.external_id.clone();
        t.deleted_at = c.deleted_at;
        t.source = c.source.clone();
        t.bank_status = c.bank_status.clone();
        t.posted_on = c.posted_on;
        t.dedup_key = c.dedup_key.clone();
        if t.occurred_at == c.occurred_at {
            t.time_zone_id = c.time_zone_id.clone();
        }
        let mut statuses: BTreeMap<Uuid, ReimbursementStatus> = BTreeMap::new();
        for part in &current.parts {
            if let Some(status) = part.reimbursement_status {
                statuses.entry(part.id).or_insert(status);
            }
        }
        for part in rebased.parts.iter_mut().filter(|p| p.reimbursable) {
            if let Some(status) = statuses.get(&part.id) {
                part.reimbursement_status = Some(*status);
            }
        }
        rebased
    }
}
