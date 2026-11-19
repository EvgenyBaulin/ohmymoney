//! «ой, 450» right after an entry: the amount of the last operation was wrong.

use core_kit::kit::name_key::NameKey;
use core_kit::kit::text;
use core_kit::model::TransactionKind;
use core_kit::{CurrencyCode, DateOnly, Decimal};

use crate::input_line_parser::InputLineParser;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AmountCorrection {
    pub amount: Decimal,
    pub currency: Option<CurrencyCode>,
    pub expression: Option<String>,
}

const TRIGGERS: &[&str] = &[
    "ой",
    "ай",
    "упс",
    "исправь",
    "исправить",
    "поправь",
    "поправить",
    "ошибся",
    "ошиблась",
    "oops",
    "fix",
    "correct",
    "whoops",
];
const FILLERS: &[&str] = &["на", "to", "—", "-", "это", "is"];

pub struct CorrectionLine;

impl CorrectionLine {
    /// The new amount when the line is a trigger word and an amount alone.
    pub fn read(line: &str, parser: &InputLineParser, today: DateOnly) -> Option<AmountCorrection> {
        let mut words: Vec<&str> = line.split(' ').filter(|w| !w.is_empty()).collect();
        let first = *words.first()?;
        let head = NameKey::fold(first.trim_matches(|c: char| ",.!:;".contains(c)));
        if !TRIGGERS.contains(&head.as_str()) {
            return None;
        }
        words.remove(0);
        while words.first().is_some_and(|w| FILLERS.contains(&text::lowercased(w).as_str())) {
            words.remove(0);
        }
        if words.is_empty() {
            return None;
        }
        let parsed = parser.parse(&words.join(" "), today, None);
        let amount = parsed.amount?;
        if !parsed.is_saveable()
            || !parsed.note.is_empty()
            || parsed.date.is_some()
            || parsed.kind != TransactionKind::Expense
            || parsed.place_id.is_some()
            || parsed.payment_method_id.is_some()
            || parsed.card_id.is_some()
            || parsed.event_id.is_some()
        {
            return None;
        }
        Some(AmountCorrection { amount, currency: parsed.currency, expression: parsed.amount_expression })
    }
}
