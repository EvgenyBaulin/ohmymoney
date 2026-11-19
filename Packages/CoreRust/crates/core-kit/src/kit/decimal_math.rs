//! Decimal helpers shared by every platform. Kept in one place so rounding behaves identically
//! in the app, in the reports and in every port.

use rust_decimal::{Decimal, RoundingStrategy};

use crate::kit::core_error::CoreError;
use crate::kit::text;

/// How a value is rounded to a number of fraction digits — the modes of `NSDecimalRound`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoundingMode {
    /// Half away from zero: the rounding of money.
    Plain,
    /// Toward negative infinity.
    Down,
    /// Toward positive infinity.
    Up,
    /// Half to the even neighbour.
    Bankers,
}

impl RoundingMode {
    fn strategy(self) -> RoundingStrategy {
        match self {
            Self::Plain => RoundingStrategy::MidpointAwayFromZero,
            Self::Down => RoundingStrategy::ToNegativeInfinity,
            Self::Up => RoundingStrategy::ToPositiveInfinity,
            Self::Bankers => RoundingStrategy::MidpointNearestEven,
        }
    }
}

/// The largest number of fraction digits a decimal keeps.
const MAX_SCALE: usize = 28;
/// The deepest a first significant digit may lie behind the point for a number to be read at
/// all: Foundation's decimal refuses a smaller one rather than reading it as zero.
const SMALLEST_EXPONENT: usize = 128;

/// Rounds half away from zero and converts to `i64`, refusing anything out of range.
pub fn int64_rounding(value: Decimal) -> Result<i64, CoreError> {
    let rounded = value.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    i64::try_from(rounded).map_err(|_| CoreError::AmountOutOfRange)
}

/// Rounds to a number of fraction digits, half away from zero.
pub fn round(value: Decimal, scale: i64) -> Decimal {
    round_with(value, scale, RoundingMode::Plain)
}

/// Rounds to a number of fraction digits the way `mode` says. A negative scale rounds to tens,
/// hundreds and so on. For `Down` and `Up` the value should not be below zero: they mean toward
/// and away from zero only there, and the caller rounds a magnitude and keeps the sign.
pub fn round_with(value: Decimal, scale: i64, mode: RoundingMode) -> Decimal {
    if scale >= 0 {
        let digits = u32::try_from(scale.min(MAX_SCALE as i64)).unwrap_or(0);
        return normalized_zero(value.round_dp_with_strategy(digits, mode.strategy()));
    }
    let Some(factor) = power_of_ten(scale.unsigned_abs()) else { return Decimal::ZERO };
    let Some(shrunk) = value.checked_div(factor) else { return value };
    let rounded = shrunk.round_dp_with_strategy(0, mode.strategy());
    normalized_zero(rounded.checked_mul(factor).unwrap_or(value))
}

/// Ten to the power `exponent`, while a decimal holds it.
pub fn power_of_ten(exponent: u64) -> Option<Decimal> {
    let mut value = Decimal::ONE;
    for _ in 0..exponent {
        value = value.checked_mul(Decimal::TEN)?;
    }
    Some(value)
}

/// A zero has no sign: Foundation writes «0», never «-0».
pub fn normalized_zero(value: Decimal) -> Decimal {
    if value.is_zero() { Decimal::ZERO } else { value }
}

/// Parses a decimal written with either decimal separator, ignoring spaces used as thousand
/// separators: "1 250,50" and "1,250.50" both mean 1250.5. This is the reading of rates,
/// interest, shares and of what the Bank of Russia sends; an amount of money typed by hand is
/// read by `TypedNumber`, where «1,500» is 1 500.
///
/// A space inside the number is a thousand separator only: a digit before it, exactly three
/// digits after it, and the decimal part not started yet. Any other space is a typo and the
/// text is refused: "1 5" typed into a field is not 15, and "1,5 120" is not 1.512. Spaces
/// around the number are trimmed.
///
/// Which of `.` and `,` is the decimal separator: when both are written, the rightmost; a
/// separator written twice or more groups thousands ("1,250,000"); a lone one is decimal,
/// whichever it is — "1,250" is 1.25, as "1,25" is. A separator that groups thousands obeys the
/// space's rule: a digit before it, exactly three digits after it, so "1,2.3" is refused.
pub fn parse(text: &str) -> Option<Decimal> {
    let characters = text::characters(text::trimmed(text));
    let last_separator = characters.iter().rposition(|c| is_separator(c));
    let mut cleaned: Vec<&str> = Vec::with_capacity(characters.len());
    for (index, character) in characters.iter().enumerate() {
        if !text::is_whitespace_character(character) {
            cleaned.push(character);
            continue;
        }
        let before_is_digit = index > 0 && text::is_ascii_digit_character(characters[index - 1]);
        let before_decimal = last_separator.is_none_or(|last| index < last);
        if !(before_is_digit && starts_group_of_three(&characters, index) && before_decimal) {
            return None;
        }
    }
    if cleaned.is_empty() {
        return None;
    }
    let pointed = pointed(&cleaned)?;
    // Only the ten ASCII digits count: superscripts, fractions and the digits of other scripts
    // ("1²", "2٢", "½") are refused rather than read up to the first of them.
    let pointed_characters = text::characters(&pointed);
    let mut digits = 0;
    let mut dots = 0;
    for (index, character) in pointed_characters.iter().enumerate() {
        if text::is_ascii_number_character(character) {
            digits += 1;
        } else if *character == "." {
            dots += 1;
        } else if (*character == "-" || *character == "+") && index == 0 {
            continue;
        } else {
            return None;
        }
    }
    if digits == 0 || dots > 1 {
        return None;
    }
    decimal_from_plain(&pointed)
}

/// The number with its thousand separators dropped and its decimal separator turned into a
/// point, or `None` when a separator that must group thousands does not.
fn pointed(characters: &[&str]) -> Option<String> {
    let commas = characters.iter().filter(|c| **c == ",").count();
    let dots = characters.iter().filter(|c| **c == ".").count();
    let decimal: Option<&str> = if commas > 0 && dots > 0 {
        characters.iter().rev().find(|c| is_separator(c)).copied()
    } else if commas + dots == 1 {
        characters.iter().find(|c| is_separator(c)).copied()
    } else {
        None
    };
    if let Some(decimal) = decimal
        && characters.iter().filter(|c| **c == decimal).count() > 1
    {
        return None;
    }
    let mut pointed = String::with_capacity(characters.len());
    for (index, character) in characters.iter().enumerate() {
        if Some(*character) == decimal {
            pointed.push('.');
        } else if is_separator(character) {
            let before_is_digit = index > 0 && text::is_ascii_digit_character(characters[index - 1]);
            if !(before_is_digit && starts_group_of_three(characters, index)) {
                return None;
            }
        } else {
            pointed.push_str(character);
        }
    }
    Some(pointed)
}

fn is_separator(character: &str) -> bool {
    character == "." || character == ","
}

/// Exactly three digits follow the separator at `index`, and no fourth.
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

/// A decimal from text already checked to be an optional sign, ASCII digits and at most one
/// point — what Foundation's `Decimal(string:)` reads such text as. Digits past what a decimal
/// holds behind the point are cut off, not rounded, as Foundation cuts them; a number with
/// more whole digits than a decimal holds, or one whose first significant digit lies deeper
/// than Foundation reads, is `None`. A lone sign, like Foundation, reads as zero.
pub fn decimal_from_plain(text: &str) -> Option<Decimal> {
    let (negative, body) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let (whole, fraction) = match body.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (body, ""),
    };
    if !whole.bytes().all(|b| b.is_ascii_digit()) || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let whole = whole.trim_start_matches('0');
    if whole.is_empty() {
        let leading_zeros = fraction.bytes().take_while(|b| *b == b'0').count();
        if leading_zeros < fraction.len() && leading_zeros + 1 > SMALLEST_EXPONENT {
            return None;
        }
    }
    // 2^96 − 1, the largest mantissa a decimal holds.
    const MAX_MANTISSA: u128 = 79_228_162_514_264_337_593_543_950_335;
    if whole.len() > 29 {
        return None;
    }
    let mut kept = fraction.len().min(MAX_SCALE);
    loop {
        let digits = format!("{whole}{}", &fraction[..kept]);
        let mantissa: u128 = if digits.is_empty() { 0 } else { digits.parse().ok()? };
        if mantissa <= MAX_MANTISSA {
            let scale = u32::try_from(kept).ok()?;
            let signed = i128::try_from(mantissa).ok()?;
            let value = Decimal::try_from_i128_with_scale(if negative { -signed } else { signed }, scale).ok()?;
            return Some(normalized_zero(value));
        }
        if kept == 0 {
            return None;
        }
        kept -= 1;
    }
}

/// Every digit of a decimal with a point, never in exponent notation and with no trailing
/// zeros of the fraction — what Foundation's `Decimal.description` writes.
pub fn plain_description(value: Decimal) -> String {
    normalized_zero(value).normalize().to_string()
}

/// What Foundation's `Decimal(string:locale:)` makes of text it is handed unchecked: spaces in
/// front are skipped, then an optional sign, digits, a point and digits, an exponent; reading
/// stops at the first character that fits none of them. Text that starts with none of them is
/// `None`; a start with no digits («+», «-x», «e5») reads as zero. «12abc» is 12, «1,5» is 1.
pub fn foundation_decimal(text: &str) -> Option<Decimal> {
    let trimmed = text.trim_start_matches(text::is_whitespace_or_newline);
    let bytes = trimmed.as_bytes();
    let mut index = 0;
    let mut mantissa = String::new();
    if let Some(sign @ (b'+' | b'-')) = bytes.first() {
        if *sign == b'-' {
            mantissa.push('-');
        }
        index += 1;
    }
    let start_digits = index;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        mantissa.push(bytes[index] as char);
        index += 1;
    }
    let mut point = false;
    if index < bytes.len() && bytes[index] == b'.' {
        point = true;
        mantissa.push('.');
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            mantissa.push(bytes[index] as char);
            index += 1;
        }
    }
    let mut exponent: i64 = 0;
    let mut has_exponent = false;
    if index < bytes.len() && (bytes[index] == b'e' || bytes[index] == b'E') {
        has_exponent = true;
        index += 1;
        let mut negative = false;
        if index < bytes.len() && (bytes[index] == b'+' || bytes[index] == b'-') {
            negative = bytes[index] == b'-';
            index += 1;
        }
        let mut digits: i64 = 0;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            digits = digits.saturating_mul(10).saturating_add(i64::from(bytes[index] - b'0'));
            index += 1;
        }
        exponent = if negative { -digits } else { digits };
    }
    if index == 0 {
        return None;
    }
    let has_digits = mantissa.bytes().any(|b| b.is_ascii_digit());
    if !has_digits {
        return (point || has_exponent || start_digits > 0).then_some(Decimal::ZERO);
    }
    let value = decimal_from_plain(&mantissa)?;
    if exponent == 0 || value.is_zero() {
        return Some(value);
    }
    let factor = power_of_ten(exponent.unsigned_abs())?;
    let scaled = if exponent > 0 { value.checked_mul(factor)? } else { value.checked_div(factor)? };
    Some(normalized_zero(scaled))
}
