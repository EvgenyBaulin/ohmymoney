//! What `InputLineParser::read` makes of a line beyond what `parse` reads: the time of day, the
//! cashback, the terms of the warranty and the return, the discount.

use core_kit::model::ParsedInput;
use core_kit::{Decimal, TimeOfDay, string_enum};

/// The cashback a line names behind its word: «кэшбек 9.76» is money, in the currency of the
/// operation; «кэшбек 3%» is a share of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CashbackReading {
    /// Money, read by the rules of amounts typed by hand: «9,76», «1,5к». Above zero.
    Amount(Decimal),
    /// Percent, above zero and no more than a hundred: «3%», «1,5 %», "5 percent".
    Percent(Decimal),
}

string_enum! {
    pub enum TermUnit {
        Day = "day",
        Week = "week",
        Month = "month",
        Year = "year",
    }
}

/// A span of time the line names after its word: «гарантия 2г», "return 14d". The parser reads
/// the words; the day it ends on is the caller's to count from the day of the purchase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TermReading {
    /// Above zero.
    pub count: i64,
    pub unit: TermUnit,
}

/// What `InputLineParser::read` makes of a line: everything `parse` reads, and the time of day
/// and the cashback, which leave the note.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct InputLineReading {
    /// The line as `parse` reads it, without the words of the time and of the cashback.
    pub parsed: ParsedInput,
    /// «в 18:09», "at 6:09pm", «18:09»: the time on a clock.
    pub time_of_day: Option<TimeOfDay>,
    /// A word shaped as a time that no clock shows — «25:00», «18:61», "13pm" —, as typed.
    pub time_problem: Option<String>,
    /// The words that named the time or its problem, the marker included, as typed.
    pub time_phrase: Option<String>,
    pub cashback: Option<CashbackReading>,
    /// The words that named the cashback, as typed.
    pub cashback_phrase: Option<String>,
    /// «смз 15000»: income of the self-employed.
    pub self_employed: bool,
    pub warranty: Option<TermReading>,
    pub warranty_phrase: Option<String>,
    pub return_term: Option<TermReading>,
    pub return_phrase: Option<String>,
    /// «скидка 300», "discount 300": how much the price fell, in the currency of the operation.
    pub discount: Option<Decimal>,
    pub discount_phrase: Option<String>,
}

impl InputLineReading {
    /// Nothing is saved without an amount, on a day the calendar has not, or at a time no clock
    /// shows.
    pub fn is_saveable(&self) -> bool {
        self.parsed.is_saveable() && self.time_problem.is_none()
    }
}
