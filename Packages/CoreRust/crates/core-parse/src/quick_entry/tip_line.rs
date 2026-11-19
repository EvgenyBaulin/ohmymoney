//! A bill with a tip in one line: «ресторан 3000 чаевые 10%» is the bill and a tip part.

use core_kit::kit::decimal_math;
use core_kit::kit::name_key::NameKey;
use core_kit::model::TransactionKind;
use core_kit::{AmountE4, DateOnly, Decimal};

use super::bank_scan::BankScan;
use crate::input_line_parser::InputLineParser;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TipAmount {
    Fixed(Decimal),
    Percent(Decimal),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TipKind {
    Tip,
    ServiceCharge,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TipReading {
    pub base_line: String,
    pub amount: TipAmount,
    pub kind: TipKind,
    pub phrase: String,
}

impl TipReading {
    pub const SUBCATEGORY_NAME: &'static str = "Чаевые";

    /// The bill and the tip; a percent is of the bill, to the kopeck.
    pub fn parts(&self, base: AmountE4) -> Option<(AmountE4, AmountE4)> {
        let tip = match self.amount {
            TipAmount::Fixed(value) => AmountE4::from_decimal(value).ok()?,
            TipAmount::Percent(percent) => {
                let exact = base.decimal().checked_mul(percent)?.checked_div(Decimal::from(100))?;
                AmountE4::from_decimal(decimal_math::round(exact, 2)).ok()?
            }
        };
        if base <= AmountE4::ZERO || tip <= AmountE4::ZERO {
            return None;
        }
        Some((base, tip))
    }
}

struct Phrase {
    words: &'static [&'static str],
    kind: TipKind,
}

const PHRASES: &[Phrase] = &[
    Phrase { words: &["сервисный", "сбор"], kind: TipKind::ServiceCharge },
    Phrase { words: &["service", "charge"], kind: TipKind::ServiceCharge },
    Phrase { words: &["service", "fee"], kind: TipKind::ServiceCharge },
    Phrase { words: &["на", "чай"], kind: TipKind::Tip },
    Phrase { words: &["чаевые"], kind: TipKind::Tip },
    Phrase { words: &["чаевых"], kind: TipKind::Tip },
    Phrase { words: &["tips"], kind: TipKind::Tip },
    Phrase { words: &["tip"], kind: TipKind::Tip },
    Phrase { words: &["gratuity"], kind: TipKind::Tip },
    Phrase { words: &["обслуживание"], kind: TipKind::ServiceCharge },
    Phrase { words: &["сервис"], kind: TipKind::ServiceCharge },
    Phrase { words: &["чай"], kind: TipKind::Tip },
];

pub struct TipLine;

impl TipLine {
    pub fn read(line: &str, parser: &InputLineParser, today: DateOnly) -> Option<TipReading> {
        let words: Vec<&str> = line.split(' ').filter(|w| !w.is_empty()).collect();
        let keys: Vec<String> =
            words.iter().map(|w| NameKey::fold(w.trim_matches(|c: char| ",.:;".contains(c)))).collect();
        // The last tip phrase of the line wins: the amount of a bill comes before it.
        for index in (0..words.len()).rev() {
            for phrase in PHRASES {
                let end = index + phrase.words.len();
                if end > words.len() || keys[index..end].iter().zip(phrase.words).any(|(k, w)| k != w) {
                    continue;
                }
                // «на чай» is read at its own first word, not as a «чай» with a stray «на» before.
                if phrase.words == ["чай"] && index > 0 && keys[index - 1] == "на" {
                    continue;
                }
                let Some((amount, used)) = Self::amount(&words, end) else { continue };
                let mut rest: Vec<&str> = words[..index].to_vec();
                rest.extend_from_slice(&words[end + used..]);
                let base_line = rest.join(" ");
                if base_line.is_empty() {
                    continue;
                }
                let parsed = parser.parse(&base_line, today, None);
                if parsed.amount.is_none() || !parsed.is_saveable() || parsed.kind != TransactionKind::Expense {
                    continue;
                }
                return Some(TipReading {
                    base_line,
                    amount,
                    kind: phrase.kind,
                    phrase: words[index..end + used].join(" "),
                });
            }
        }
        None
    }

    fn amount(words: &[&str], start: usize) -> Option<(TipAmount, usize)> {
        if start >= words.len() {
            return None;
        }
        let scan = BankScan::new(words[start]);
        let (value, end) = scan.number(0)?;
        if value <= Decimal::ZERO {
            return None;
        }
        let rest = scan.chars[end..].concat();
        if rest == "%" {
            return Some((TipAmount::Percent(value), 1));
        }
        if rest.is_empty() {
            if start + 1 < words.len() {
                let next = NameKey::fold(words[start + 1]);
                if next == "%" || ["процент", "процента", "процентов", "percent"].contains(&next.as_str())
                {
                    return Some((TipAmount::Percent(value), 2));
                }
            }
            return Some((TipAmount::Fixed(value), 1));
        }
        // A currency glued to the number: «200р», «200₽».
        if let Some((_, currency_end)) = scan.currency(end)
            && currency_end == scan.count()
        {
            return Some((TipAmount::Fixed(value), 1));
        }
        None
    }
}
