//! Synthetic statement lines and what the book already holds of them.

use core_csv::statements::statement_duplicates::{StatementDedupKey, StatementExisting};
use core_csv::statements::statement_model::{
    ImportedOperation, StatementCounterparty, StatementMoment, StatementOperationKind, StatementStatus,
};
use core_kit::{AmountE4, CurrencyCode, DateOnly};

pub fn day(d: i64) -> DateOnly {
    DateOnly::new(2026, 9, d)
}

/// A line of a statement; the defaults are those of the Swift tests' `op(…)`.
#[derive(Clone)]
pub struct Op {
    pub whole: i64,
    pub d: i64,
    pub minute: Option<i64>,
    pub text: String,
    pub status: StatementStatus,
    pub kind: StatementOperationKind,
    pub doc: Option<String>,
    pub merchant: Option<String>,
    pub counterparty: StatementCounterparty,
    pub index: usize,
}

pub fn op(whole: i64) -> Op {
    Op {
        whole,
        d: 14,
        minute: Some(615),
        text: "SAMPLE CAFE".into(),
        status: StatementStatus::Posted,
        kind: StatementOperationKind::Purchase,
        doc: None,
        merchant: None,
        counterparty: StatementCounterparty::default(),
        index: 0,
    }
}

impl Op {
    pub fn d(mut self, d: i64) -> Self {
        self.d = d;
        self
    }
    pub fn minute(mut self, minute: Option<i64>) -> Self {
        self.minute = minute;
        self
    }
    pub fn text(mut self, text: &str) -> Self {
        self.text = text.into();
        self
    }
    pub fn status(mut self, status: StatementStatus) -> Self {
        self.status = status;
        self
    }
    pub fn kind(mut self, kind: StatementOperationKind) -> Self {
        self.kind = kind;
        self
    }
    pub fn doc(mut self, doc: &str) -> Self {
        self.doc = Some(doc.into());
        self
    }
    pub fn merchant(mut self, merchant: &str) -> Self {
        self.merchant = Some(merchant.into());
        self
    }
    pub fn counterparty(mut self, counterparty: StatementCounterparty) -> Self {
        self.counterparty = counterparty;
        self
    }
    pub fn index(mut self, index: usize) -> Self {
        self.index = index;
        self
    }
    pub fn build(self) -> ImportedOperation {
        ImportedOperation {
            profile_id: "p".into(),
            source_index: self.index as i64,
            moment: StatementMoment::new(day(self.d), self.minute),
            status: self.status,
            amount: AmountE4::whole(self.whole),
            currency: CurrencyCode::new("RUB"),
            kind: self.kind,
            merchant: Some(self.merchant.unwrap_or_else(|| self.text.clone())),
            description: self.text,
            counterparty: self.counterparty,
            document_id: self.doc,
            ..ImportedOperation::default()
        }
    }
}

pub fn existing(operation: &ImportedOperation, id: &str, account: &str) -> StatementExisting {
    StatementExisting {
        id: id.into(),
        key: StatementDedupKey::of(account, operation),
        status: operation.status,
        day: operation.moment.day,
        amount: operation.amount,
        place_key: operation.place_key(),
    }
}
