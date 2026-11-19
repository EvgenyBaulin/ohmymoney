//! A number as a person types it as an amount of money: in the entry line, in a formula, in an
//! amount field. Rates, interest and shares are read by `decimal_math::parse`, where a lone
//! separator is always the decimal one; so is everything the Bank of Russia sends.
//!
//! Which of `,` and `.` is which:
//! - a single `,` groups thousands only when one to three digits stand before it, the first of
//!   them not a zero, and exactly three after it: «1,500» is 1 500. Any other single `,` is
//!   decimal: «1,5», «250,00», «1500,5» (1 500.5), «0,500» (0.5);
//! - a single `.` is always decimal: «1.500» is 1.5;
//! - a separator written twice or more groups thousands: «1,234,567», «1.234.567»;
//! - with both kinds, the rightmost is decimal and the other groups.
//!
//! A separator that groups thousands has a digit before it and exactly three digits after it;
//! «1,2.3» is refused. A space groups thousands on the same terms and only before the decimal
//! part. Spaces around the number are trimmed. A leading sign is read.
//!
//! In front of the `k` of thousands a lone comma is always the decimal one — «1,500к» is 1.5
//! thousand (`read_with(text, true)`).

use rust_decimal::Decimal;

use crate::kit::decimal_math;
use crate::kit::number_text::NumberText;
use crate::kit::text;

/// What a typed number says, and how the app writes it back.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Reading {
    pub is_negative: bool,
    /// The digits before the decimal separator, grouping and leading zeros dropped: "0" at least.
    pub integer_digits: String,
    /// The digits after the decimal separator exactly as typed, trailing zeros included.
    pub fraction_digits: String,
    /// The number itself.
    pub value: Decimal,
}

impl Reading {
    /// The number written the one way the app writes numbers: a comma between the thousands, a
    /// point before the fraction, the digits of the fraction as typed. The sign is the ASCII
    /// hyphen-minus; a zero has none.
    pub fn canonical(&self) -> String {
        let grouped = NumberText::grouped(&self.integer_digits);
        let body =
            if self.fraction_digits.is_empty() { grouped } else { format!("{grouped}.{}", self.fraction_digits) };
        if self.is_negative && !self.value.is_zero() { format!("-{body}") } else { body }
    }
}

pub struct TypedNumber;

enum DecimalSeparator {
    NoDecimal,
    At(usize),
    Refused,
}

struct Digits {
    is_negative: bool,
    integer: String,
    fraction: String,
}

/// The `k` of thousands and its Russian twin, both cases, as the formula reads them.
const THOUSAND_SUFFIXES: [char; 4] = ['k', 'K', '\u{043A}', '\u{041A}'];

impl TypedNumber {
    /// The value of a typed number, or `None` for text that is not one number.
    pub fn parse(text: &str) -> Option<Decimal> {
        Self::read(text).map(|reading| reading.value)
    }

    pub fn read(text: &str) -> Option<Reading> {
        Self::read_with(text, false)
    }

    /// A typed number taken apart, or `None` for text that is not one number. Digits a decimal
    /// does not hold are not a number either (`is_too_large` tells which of the two it is).
    pub fn read_with(text: &str, lone_comma_is_decimal: bool) -> Option<Reading> {
        let digits = Self::taken_apart(text, lone_comma_is_decimal)?;
        let plain = if digits.fraction.is_empty() {
            digits.integer.clone()
        } else {
            format!("{}.{}", digits.integer, digits.fraction)
        };
        let magnitude = decimal_math::decimal_from_plain(&plain)?;
        Some(Reading {
            is_negative: digits.is_negative,
            integer_digits: digits.integer,
            fraction_digits: digits.fraction,
            value: decimal_math::normalized_zero(if digits.is_negative { -magnitude } else { magnitude }),
        })
    }

    /// The sign, the whole digits and the fraction digits of a typed number however many there
    /// are — what `read` takes apart before a decimal is asked to hold them. A reader with a
    /// wider decimal than this one (the formula's) starts from here.
    pub fn digits(text: &str, lone_comma_is_decimal: bool) -> Option<(bool, String, String)> {
        Self::taken_apart(text, lone_comma_is_decimal).map(|d| (d.is_negative, d.integer, d.fraction))
    }

    /// Whether the text is written as one number, but one with more whole digits than a decimal
    /// holds. `read` refuses it; this tells it from a typo, so the entry line can say the amount
    /// is too large rather than that it does not read.
    pub fn is_too_large(text: &str) -> bool {
        Self::is_too_large_with(text, false)
    }

    pub fn is_too_large_with(text: &str, lone_comma_is_decimal: bool) -> bool {
        match Self::taken_apart(text, lone_comma_is_decimal) {
            Some(digits) => decimal_math::decimal_from_plain(&digits.integer).is_none(),
            None => false,
        }
    }

    /// Whether the text is one number with a point before exactly three digits and one to three
    /// digits, the first not a zero, before it — «1.500», «15.000». It reads as 1.5 and 15,
    /// while a reader used to a point between the thousands sees 1 500 and 15 000.
    pub fn may_be_taken_for_thousands(text: &str) -> bool {
        let mut body: &str = text::trimmed(text);
        if let Some(last) = body.chars().last()
            && THOUSAND_SUFFIXES.contains(&last)
        {
            body = &body[..body.len() - last.len_utf8()];
        }
        let Some(reading) = Self::read(body) else { return false };
        if text::count(&reading.fraction_digits) != 3 {
            return false;
        }
        if let Some(sign) = body.chars().next()
            && (sign == '-' || sign == '+' || sign == '\u{2212}')
        {
            body = &body[sign.len_utf8()..];
        }
        let Some((before, after)) = body.split_once('.') else { return false };
        let before_count = text::count(before);
        (1..=3).contains(&before_count)
            && !before.starts_with('0')
            && before.bytes().all(|b| b.is_ascii_digit())
            && text::count(after) == 3
            && after.bytes().all(|b| b.is_ascii_digit())
    }

    fn taken_apart(text: &str, lone_comma_is_decimal: bool) -> Option<Digits> {
        let mut characters = text::characters(text::trimmed(text));
        let mut is_negative = false;
        if let Some(sign) = characters.first().copied()
            && (sign == "-" || sign == "+" || sign == "\u{2212}")
        {
            is_negative = sign != "+";
            characters.remove(0);
        }
        let unspaced = dropping_thousand_spaces(&characters)?;
        if unspaced.is_empty()
            || !unspaced.iter().all(|c| text::is_ascii_digit_character(c) || is_separator(c))
            || !unspaced.iter().any(|c| text::is_ascii_digit_character(c))
        {
            return None;
        }
        let decimal = match decimal_separator(&unspaced, lone_comma_is_decimal) {
            DecimalSeparator::NoDecimal => None,
            DecimalSeparator::At(index) => Some(index),
            DecimalSeparator::Refused => return None,
        };
        let mut integer = String::new();
        let mut fraction = String::new();
        for (index, character) in unspaced.iter().enumerate() {
            if Some(index) == decimal {
                continue;
            }
            if is_separator(character) {
                // Any other separator groups thousands, so it stands before the decimal one.
                let before_decimal = decimal.is_none_or(|decimal| index < decimal);
                let before_is_digit = index > 0 && text::is_ascii_digit_character(unspaced[index - 1]);
                if !(before_decimal && before_is_digit && starts_group_of_three(&unspaced, index)) {
                    return None;
                }
                continue;
            }
            match decimal {
                Some(decimal) if index > decimal => fraction.push_str(character),
                _ => integer.push_str(character),
            }
        }
        let trimmed = integer.trim_start_matches('0');
        Some(Digits {
            is_negative,
            integer: if trimmed.is_empty() { "0".to_string() } else { trimmed.to_string() },
            fraction,
        })
    }
}

/// The characters with the spaces that group thousands taken out, or `None` when a space does
/// not group them: it must follow a digit, stand before three digits and no fourth, and come
/// before any `,` or `.`.
fn dropping_thousand_spaces<'a>(characters: &[&'a str]) -> Option<Vec<&'a str>> {
    let mut kept = Vec::with_capacity(characters.len());
    let mut saw_separator = false;
    for (index, character) in characters.iter().enumerate() {
        if is_separator(character) {
            saw_separator = true;
        }
        if !text::is_whitespace_character(character) {
            kept.push(*character);
            continue;
        }
        let before_is_digit = index > 0 && text::is_ascii_digit_character(characters[index - 1]);
        if saw_separator || !before_is_digit || !starts_group_of_three(characters, index) {
            return None;
        }
    }
    Some(kept)
}

fn decimal_separator(characters: &[&str], lone_comma_is_decimal: bool) -> DecimalSeparator {
    let commas: Vec<usize> = (0..characters.len()).filter(|i| characters[*i] == ",").collect();
    let dots: Vec<usize> = (0..characters.len()).filter(|i| characters[*i] == ".").collect();
    if commas.is_empty() && dots.is_empty() {
        return DecimalSeparator::NoDecimal;
    }
    if dots.is_empty() {
        if commas.len() != 1 {
            return DecimalSeparator::NoDecimal;
        }
        if lone_comma_is_decimal {
            return DecimalSeparator::At(commas[0]);
        }
        return if comma_groups_thousands(characters, commas[0]) {
            DecimalSeparator::NoDecimal
        } else {
            DecimalSeparator::At(commas[0])
        };
    }
    if commas.is_empty() {
        return if dots.len() == 1 { DecimalSeparator::At(dots[0]) } else { DecimalSeparator::NoDecimal };
    }
    let last = commas[commas.len() - 1].max(dots[dots.len() - 1]);
    let same_kind = if characters[last] == "," { &commas } else { &dots };
    if same_kind.len() == 1 { DecimalSeparator::At(last) } else { DecimalSeparator::Refused }
}

/// A lone comma groups thousands when one to three digits, the first not a zero, stand before
/// it and exactly three after it.
fn comma_groups_thousands(characters: &[&str], index: usize) -> bool {
    let before = &characters[..index];
    if !(1..=3).contains(&before.len()) || before.first() == Some(&"0") {
        return false;
    }
    characters.len() == index + 4 && starts_group_of_three(characters, index)
}

fn is_separator(character: &str) -> bool {
    character == "." || character == ","
}

/// Exactly three digits follow the character at `index`, and no fourth.
fn starts_group_of_three(characters: &[&str], index: usize) -> bool {
    if index + 3 >= characters.len() {
        return false;
    }
    if !(1..=3).all(|offset| text::is_ascii_digit_character(characters[index + offset])) {
        return false;
    }
    let after = index + 4;
    after == characters.len() || !text::is_ascii_digit_character(characters[after])
}
