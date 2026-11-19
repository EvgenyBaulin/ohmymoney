//! Numbers as the app writes them, in every language: a comma between the thousands and a point
//! before the fraction — «1,234,567.89». Built here by hand rather than by a locale formatter,
//! so every device and every platform writes exactly the same text. The words around a number —
//! a currency, «млн», the space before «%» — belong to the interface; this only writes the
//! number.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU8, Ordering};

use rust_decimal::Decimal;

use crate::kit::amount_e4::AmountE4;
use crate::kit::decimal_math;
use crate::kit::text;

/// The two ways to write a number. «1,234.56» is the default; «1 234,56» puts a no-break space
/// between the thousands and a comma before the fraction. Nothing stored or exchanged follows
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NumberStyle {
    Point,
    Space,
}

impl NumberStyle {
    pub const ALL: [NumberStyle; 2] = [NumberStyle::Point, NumberStyle::Space];

    pub fn raw_value(self) -> &'static str {
        match self {
            Self::Point => "point",
            Self::Space => "space",
        }
    }

    pub fn from_raw_value(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|style| style.raw_value() == raw)
    }

    pub fn group_separator(self) -> char {
        match self {
            Self::Point => ',',
            Self::Space => '\u{00A0}',
        }
    }

    pub fn decimal_separator(self) -> &'static str {
        match self {
            Self::Point => ".",
            Self::Space => ",",
        }
    }
}

/// The current style, safe to read from any thread.
static STYLE: AtomicU8 = AtomicU8::new(0);

pub struct NumberText;

/// What `amount`, `integer` and `decimal` write before a negative number unless told otherwise.
pub const MINUS: &str = "\u{2212}";

impl NumberText {
    /// The typographic minus (U+2212) the interface writes before a negative number.
    pub const MINUS: &'static str = MINUS;

    /// How the interface writes a number: the owner's choice in Settings → «Запись чисел». Only
    /// what a person reads follows it; text a field is typed in, CSV and the archive always keep
    /// the point.
    pub fn style() -> NumberStyle {
        if STYLE.load(Ordering::Relaxed) == 1 { NumberStyle::Space } else { NumberStyle::Point }
    }

    pub fn set_style(style: NumberStyle) {
        STYLE.store(if style == NumberStyle::Space { 1 } else { 0 }, Ordering::Relaxed);
    }

    /// Digits with a comma between every three from the right: "1234567" becomes "1,234,567".
    /// Anything but ASCII digits is returned as it is.
    pub fn grouped(digits: &str) -> String {
        Self::grouped_with(digits, ',')
    }

    /// `grouped` with the separator of a style between the thousands.
    pub fn grouped_with(digits: &str, separator: char) -> String {
        let count = text::count(digits);
        if count <= 3 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return digits.to_string();
        }
        let mut result = String::with_capacity(digits.len() + digits.len() / 3 * 2);
        for (offset, digit) in digits.chars().enumerate() {
            if offset > 0 && (count - offset).is_multiple_of(3) {
                result.push(separator);
            }
            result.push(digit);
        }
        result
    }

    /// An amount the way every list writes it: a whole amount without a fraction, anything else
    /// with at least the two digits of kopecks and up to the four the amount is stored with —
    /// «250», «1,234.50», «4.625», «0.0001». Exact: nothing is rounded.
    pub fn amount(amount: AmountE4) -> String {
        Self::amount_with(amount, true, MINUS, Self::style())
    }

    pub fn amount_with(amount: AmountE4, grouping: bool, minus: &str, style: NumberStyle) -> String {
        let magnitude = amount.raw.unsigned_abs();
        let units = AmountE4::UNITS_PER_WHOLE.unsigned_abs();
        let whole = (magnitude / units).to_string();
        let mut written = if grouping { Self::grouped_with(&whole, style.group_separator()) } else { whole };
        let fraction = magnitude % units;
        if fraction != 0 {
            let padded = format!("{fraction:04}");
            written.push_str(if grouping { style.decimal_separator() } else { "." });
            written.push_str(&trimming_zeros(&padded, 2));
        }
        if amount.raw < 0 { format!("{minus}{written}") } else { written }
    }

    /// A whole number with its thousands grouped: «1,250», «−3,400».
    pub fn integer(value: i64) -> String {
        Self::integer_with(value, true, MINUS, Self::style())
    }

    pub fn integer_with(value: i64, grouping: bool, minus: &str, style: NumberStyle) -> String {
        let digits = value.unsigned_abs().to_string();
        let written = if grouping { Self::grouped_with(&digits, style.group_separator()) } else { digits };
        if value < 0 { format!("{minus}{written}") } else { written }
    }

    /// A number rounded half away from zero to at most `max_fraction` digits and written with at
    /// least `min_fraction`: 33.333 with 1…1 is «33.3», 83.1250 with 0…4 is «83.125», 12 with 2…2
    /// is «12.00». The sign is that of the rounded number, so −0.04 with one digit is «0.0».
    pub fn decimal(value: Decimal, min_fraction: usize, max_fraction: usize) -> String {
        Self::decimal_with(value, min_fraction, max_fraction, true, MINUS, Self::style())
    }

    pub fn decimal_with(
        value: Decimal,
        min_fraction: usize,
        max_fraction: usize,
        grouping: bool,
        minus: &str,
        style: NumberStyle,
    ) -> String {
        let rounded = decimal_math::round(value, i64::try_from(max_fraction).unwrap_or(28));
        written(rounded, min_fraction, grouping, minus, style)
    }

    /// Every digit of the number, nothing rounded: the text a field shows for a rate, so that
    /// reading it back gives the very same rate. «81.4321», «0.1854».
    pub fn plain(value: Decimal) -> String {
        Self::plain_with(value, false, "-")
    }

    pub fn plain_with(value: Decimal, grouping: bool, minus: &str) -> String {
        written(value, 0, grouping, minus, NumberStyle::Point)
    }

    /// A sentence with counts written into it by a format — «Удалить 1 250 операций?» — with
    /// each of those counts written the way the app writes numbers: «Удалить 1,250 операций?».
    /// A run of digits that is not one of the counts, or that is part of a longer number
    /// («12.1250», «1250,5»), stays as it is.
    pub fn grouping_counts(counts: &[i64], sentence: &str) -> String {
        Self::grouping_counts_with(counts, sentence, Self::style())
    }

    pub fn grouping_counts_with(counts: &[i64], sentence: &str, style: NumberStyle) -> String {
        let wanted: HashSet<String> = counts
            .iter()
            .filter(|count| count.unsigned_abs() >= 1_000)
            .map(|count| count.unsigned_abs().to_string())
            .collect();
        if wanted.is_empty() {
            return sentence.to_string();
        }
        let characters = text::characters(sentence);
        let len = characters.len() as i64;
        let at = |index: i64| -> Option<&str> {
            if (0..len).contains(&index) { Some(characters[index as usize]) } else { None }
        };
        let is_digit = |index: i64| at(index).is_some_and(text::is_ascii_digit_character);
        let is_separator = |index: i64| at(index).is_some_and(|c| c == "." || c == ",");
        let groups_thousands = |index: i64| {
            at(index).is_some_and(|c| c == "," || c == "\u{00A0}" || c == "\u{202F}")
                && is_digit(index + 1)
                && is_digit(index + 2)
                && is_digit(index + 3)
                && !is_digit(index + 4)
        };
        let mut result = String::with_capacity(sentence.len() + 4);
        let mut index: i64 = 0;
        while index < len {
            if !is_digit(index) {
                result.push_str(characters[index as usize]);
                index += 1;
                continue;
            }
            let mut end = index;
            let mut digits = String::new();
            while is_digit(end) {
                digits.push_str(characters[end as usize]);
                end += 1;
            }
            while groups_thousands(end) {
                for offset in 1..=3 {
                    digits.push_str(characters[(end + offset) as usize]);
                }
                end += 4;
            }
            let part_of_a_number =
                (is_separator(index - 1) && is_digit(index - 2)) || (is_separator(end) && is_digit(end + 1));
            if wanted.contains(&digits) && !part_of_a_number {
                result.push_str(&Self::grouped_with(&digits, style.group_separator()));
            } else {
                for character in &characters[index as usize..end as usize] {
                    result.push_str(character);
                }
            }
            index = end;
        }
        result
    }
}

fn written(value: Decimal, minimum_fraction: usize, grouping: bool, minus: &str, style: NumberStyle) -> String {
    let negative = value.is_sign_negative() && !value.is_zero();
    let digits = decimal_math::plain_description(value.abs());
    let (whole, fraction) = match digits.split_once('.') {
        Some((whole, fraction)) => (whole.to_string(), fraction.to_string()),
        None => (digits.clone(), String::new()),
    };
    let whole = if whole.is_empty() { "0".to_string() } else { whole };
    let mut fraction = fraction;
    while fraction.len() < minimum_fraction {
        fraction.push('0');
    }
    let fraction = trimming_zeros(&fraction, minimum_fraction);
    let mut result = if grouping { NumberText::grouped_with(&whole, style.group_separator()) } else { whole.clone() };
    if !fraction.is_empty() {
        result.push_str(if grouping { style.decimal_separator() } else { "." });
        result.push_str(&fraction);
    }
    let is_zero = whole.bytes().all(|b| b == b'0') && fraction.bytes().all(|b| b == b'0');
    if negative && !is_zero { format!("{minus}{result}") } else { result }
}

/// Trailing zeros of a fraction dropped, down to `keeping` digits.
fn trimming_zeros(fraction: &str, keeping: usize) -> String {
    let mut characters: Vec<char> = fraction.chars().collect();
    while characters.len() > keeping && characters.last() == Some(&'0') {
        characters.pop();
    }
    characters.into_iter().collect()
}
