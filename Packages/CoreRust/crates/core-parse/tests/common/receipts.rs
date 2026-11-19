//! The receipt and the operations the receipt tests look at.

use core_kit::kit::zone::Zone;
use core_kit::model::TransactionKind;
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly};
use core_parse::receipt::{ReceiptCandidate, ReceiptQR, ReceiptQRParser};

pub fn calendar() -> CalendarContext {
    CalendarContext::in_zone(Zone::from_identifier("Europe/Moscow").expect("a zone"))
}

pub fn zone_calendar(identifier: &str) -> CalendarContext {
    CalendarContext::in_zone(Zone::from_identifier(identifier).expect("a zone"))
}

/// 1 250.50 on 29 October 18:32.
pub fn receipt() -> ReceiptQR {
    ReceiptQRParser::parse("t=20261029T183200&s=1250.50&n=1").expect("a receipt")
}

pub struct Candidate {
    pub id: &'static str,
    pub day: i64,
    pub hour: i64,
    pub month: i64,
    pub amount: i64,
    pub kind: TransactionKind,
    pub currency: CurrencyCode,
    pub zone: Option<&'static str>,
}

pub fn spec(id: &'static str, day: i64) -> Candidate {
    Candidate {
        id,
        day,
        hour: 12,
        month: 10,
        amount: 12_505_000,
        kind: TransactionKind::Expense,
        currency: CurrencyCode::rub(),
        zone: None,
    }
}

impl Candidate {
    pub fn hour(mut self, hour: i64) -> Self {
        self.hour = hour;
        self
    }
    pub fn amount(mut self, amount: i64) -> Self {
        self.amount = amount;
        self
    }
    pub fn kind(mut self, kind: TransactionKind) -> Self {
        self.kind = kind;
        self
    }
    pub fn currency(mut self, currency: CurrencyCode) -> Self {
        self.currency = currency;
        self
    }
    pub fn build(self) -> ReceiptCandidate {
        ReceiptCandidate {
            time_zone_id: self.zone.map(String::from),
            currency: self.currency,
            ..ReceiptCandidate::new(
                super::id(self.id),
                self.kind,
                calendar().moment(DateOnly::new(2026, self.month, self.day), self.hour, 0),
                AmountE4::new(self.amount),
            )
        }
    }
}

pub fn candidate(id: &'static str, day: i64) -> ReceiptCandidate {
    spec(id, day).build()
}
