//! What the QR code of a cash receipt says, and nothing more: the sum, the day and the minute.
//! The lines of the receipt are not in the code (they are fetched from the tax service by a
//! request to the network, which this app does not make).

use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::kit::text;
use core_kit::model::{ReceiptNumbers, TransactionKind};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Instant};

/// The kind of settlement a Russian fiscal receipt reports (`n=` of its QR code).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReceiptOperation {
    /// Приход: the shop took money — an ordinary purchase.
    Sale = 1,
    /// Возврат прихода: the shop gave the money back — a refund of a purchase.
    SaleReturn = 2,
    /// Расход: the shop paid money out.
    Payout = 3,
    /// Возврат расхода.
    PayoutReturn = 4,
}

impl ReceiptOperation {
    pub fn from_raw_value(raw: i64) -> Option<Self> {
        match raw {
            1 => Some(Self::Sale),
            2 => Some(Self::SaleReturn),
            3 => Some(Self::Payout),
            4 => Some(Self::PayoutReturn),
            _ => None,
        }
    }

    pub fn raw_value(self) -> i64 {
        self as i64
    }

    /// The kind of operation the owner would have written down for it.
    pub fn transaction_kind(self) -> TransactionKind {
        match self {
            Self::Sale | Self::Payout => TransactionKind::Expense,
            Self::SaleReturn | Self::PayoutReturn => TransactionKind::Refund,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReceiptQR {
    /// The calendar day printed on the receipt: a clock reading of the shop, with no zone.
    pub day: DateOnly,
    pub time: TimeOfDay,
    pub second: Option<i64>,
    pub amount_e4: AmountE4,
    pub operation: ReceiptOperation,
    /// Fiscal drive number (`fn`), document number (`i`) and fiscal sign (`fp`) when present.
    pub fiscal_drive: Option<String>,
    pub document_number: Option<String>,
    pub fiscal_sign: Option<String>,
    /// The currency of the sum: roubles for a Russian receipt, whatever the paper names for a
    /// foreign one read from its printed text.
    pub currency: CurrencyCode,
}

impl ReceiptQR {
    pub fn new(day: DateOnly, time: TimeOfDay, amount_e4: AmountE4) -> Self {
        ReceiptQR {
            day,
            time,
            second: None,
            amount_e4,
            operation: ReceiptOperation::Sale,
            fiscal_drive: None,
            document_number: None,
            fiscal_sign: None,
            currency: CurrencyCode::rub(),
        }
    }

    pub fn is_refund(&self) -> bool {
        self.operation.transaction_kind() == TransactionKind::Refund
    }

    /// The numbers kept on the operation, `None` when the code has no drive or document number:
    /// such a receipt has no key and is never taken for one already recorded.
    pub fn numbers(&self) -> Option<ReceiptNumbers> {
        ReceiptNumbers::new(
            self.fiscal_drive.as_deref(),
            self.document_number.as_deref(),
            self.fiscal_sign.as_deref(),
            Some(self.operation.raw_value()),
        )
    }

    /// The moment the receipt names on the clock of `calendar` — the owner's zone, which is
    /// where a shop on a trip is read too: the receipt carries no zone of its own.
    pub fn moment(&self, calendar: &CalendarContext) -> Instant {
        calendar.moment(self.day, self.time.hour, self.time.minute).adding_seconds(self.second.unwrap_or(0))
    }
}

pub struct ReceiptQRParser;

fn is_ascii_digits(text: &str) -> bool {
    text.bytes().all(|b| b.is_ascii_digit())
}

impl ReceiptQRParser {
    /// Reads the text of a QR code. Anything that is not a receipt — a link to a site, a number,
    /// a half of a code — is `None`. The order of the parameters does not matter, extra ones are
    /// ignored, seconds in the time are optional, the sum may have a point or a comma.
    pub fn parse(written: &str) -> Option<ReceiptQR> {
        let mut body = text::trimmed(written);
        if let Some(question) = body.rfind('?') {
            body = &body[question + 1..];
        }
        if body.is_empty() || text::count(body) >= 1_000 {
            return None;
        }
        let values = super::query_values(body);
        let (day, time, second) = values.get("t").and_then(|t| Self::read_moment(t))?;
        let amount = values.get("s").and_then(|s| Self::read_sum(s))?;
        let mut operation = ReceiptOperation::Sale;
        if let Some(code) = values.get("n") {
            let number: i64 = if is_ascii_digits(code.trim_start_matches(['+', '-'])) && !code.is_empty() {
                code.parse().ok()?
            } else {
                return None;
            };
            operation = ReceiptOperation::from_raw_value(number)?;
        }
        let non_empty = |key: &str| values.get(key).filter(|v| !v.is_empty()).cloned();
        Some(ReceiptQR {
            second,
            operation,
            fiscal_drive: non_empty("fn"),
            document_number: non_empty("i"),
            fiscal_sign: non_empty("fp"),
            ..ReceiptQR::new(day, time, amount)
        })
    }

    /// `20261029T1832` or `20261029T183245`; `-` and `:` between the parts are tolerated.
    fn read_moment(written: &str) -> Option<(DateOnly, TimeOfDay, Option<i64>)> {
        let compact: String =
            crate::text_normalizer::uppercased(written).chars().filter(|c| *c != '-' && *c != ':').collect();
        let halves: Vec<&str> = compact.split('T').collect();
        if halves.len() != 2 || halves[0].len() != 8 || ![4, 6].contains(&halves[1].len()) {
            return None;
        }
        if !halves.iter().all(|h| is_ascii_digits(h)) {
            return None;
        }
        let number = |part: &str| part.parse::<i64>().unwrap_or(-1);
        let (date, clock) = (halves[0], halves[1]);
        let year = number(&date[..4]);
        let month = number(&date[4..6]);
        let day_of_month = number(&date[6..8]);
        let hour = number(&clock[..2]);
        let minute = number(&clock[2..4]);
        let second = (clock.len() == 6).then(|| number(&clock[4..6]));
        if !(2000..=2100).contains(&year)
            || !(1..=12).contains(&month)
            || !(0..=23).contains(&hour)
            || !(0..=59).contains(&minute)
            || !second.is_none_or(|s| (0..=59).contains(&s))
        {
            return None;
        }
        // A day that is not on the calendar (31 February) is no day.
        if !(1..=31).contains(&day_of_month)
            || day_of_month > CalendarContext::utc().days_in_month(core_kit::MonthKey::new(year, month))
        {
            return None;
        }
        Some((DateOnly::new(year, month, day_of_month), TimeOfDay::new(hour, minute), second))
    }

    /// A sum in roubles with at most four decimals, `1250.50` or `1250,5`; never a sign, never
    /// two separators, never zero.
    fn read_sum(written: &str) -> Option<AmountE4> {
        let unified = written.replace(',', ".");
        let parts: Vec<&str> = unified.split('.').collect();
        if !(1..=2).contains(&parts.len()) || parts[0].is_empty() || !parts.iter().all(|p| is_ascii_digits(p)) {
            return None;
        }
        if parts.len() == 2 && !(1..=4).contains(&parts[1].len()) {
            return None;
        }
        let decimal = core_kit::kit::decimal_math::foundation_decimal(&unified)?;
        let amount = AmountE4::from_decimal(decimal).ok()?;
        (amount.raw > 0 && amount <= AmountE4::INPUT_LIMIT).then_some(amount)
    }
}
