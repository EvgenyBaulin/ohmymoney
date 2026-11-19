//! The questions a Swift `Character` answers about itself — `isNumber`, `wholeNumberValue`,
//! `isLetter`, `isUppercase`, `isPunctuation`, `isASCII`, `isNewline`, `isHexDigit` — answered
//! the same way here. Rust's own `char` methods read other Unicode properties (`is_numeric` is
//! the general category N*, `isNumber` is the numeric type, which takes 五 and 万 as well), so
//! the answers come from tables dumped from the Swift side.
//!
//! A character is an extended grapheme cluster (`&str`); like Swift, most questions look at
//! its first scalar only.

#[path = "character_tables.rs"]
mod tables;

fn within(table: &[(u32, u32)], c: char) -> bool {
    let v = c as u32;
    table
        .binary_search_by(|&(low, high)| {
            if high < v {
                std::cmp::Ordering::Less
            } else if low > v {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

fn first(character: &str) -> Option<char> {
    character.chars().next()
}

fn single(character: &str) -> Option<char> {
    let mut chars = character.chars();
    let c = chars.next()?;
    chars.next().is_none().then_some(c)
}

/// `Unicode.Scalar.Properties.numericType != nil`.
pub fn scalar_is_number(c: char) -> bool {
    within(tables::NUMBER, c)
}

/// `Unicode.Scalar.Properties.isAlphabetic`, as Swift's tables have it.
pub fn scalar_is_letter(c: char) -> bool {
    within(tables::LETTER, c)
}

/// `Character(c).isUppercase`.
pub fn scalar_is_uppercase(c: char) -> bool {
    within(tables::UPPERCASE, c)
}

/// `Character(c).isLowercase`.
pub fn scalar_is_lowercase(c: char) -> bool {
    within(tables::LOWERCASE, c)
}

/// `Character(c).isPunctuation`: the general categories P*.
pub fn scalar_is_punctuation(c: char) -> bool {
    within(tables::PUNCTUATION, c)
}

/// `Character(c).wholeNumberValue`.
pub fn scalar_whole_number_value(c: char) -> Option<i64> {
    let v = c as u32;
    tables::WHOLE_NUMBER.binary_search_by_key(&v, |&(scalar, _)| scalar).ok().map(|i| tables::WHOLE_NUMBER[i].1)
}

/// `Character.isNumber`: the first scalar has a numeric type.
pub fn is_number(character: &str) -> bool {
    first(character).is_some_and(scalar_is_number)
}

/// `Character.wholeNumberValue`: only a character of one scalar has one.
pub fn whole_number_value(character: &str) -> Option<i64> {
    single(character).and_then(scalar_whole_number_value)
}

/// `Character.isLetter`: the first scalar is alphabetic.
pub fn is_letter(character: &str) -> bool {
    first(character).is_some_and(scalar_is_letter)
}

/// `Character.isUppercase`: one scalar by the table; several — the character is its own upper
/// case and has a case at all.
pub fn is_uppercase(character: &str) -> bool {
    match single(character) {
        Some(c) => scalar_is_uppercase(c),
        None => !character.is_empty() && character.to_uppercase() == character && character.to_lowercase() != character,
    }
}

/// `Character.isLowercase`, the mirror of `is_uppercase`.
pub fn is_lowercase(character: &str) -> bool {
    match single(character) {
        Some(c) => scalar_is_lowercase(c),
        None => !character.is_empty() && character.to_lowercase() == character && character.to_uppercase() != character,
    }
}

/// `Character.isPunctuation`: the first scalar is punctuation.
pub fn is_punctuation(character: &str) -> bool {
    first(character).is_some_and(scalar_is_punctuation)
}

/// `Character.isWhitespace`: the first scalar has the White_Space property.
pub fn is_whitespace(character: &str) -> bool {
    first(character).is_some_and(char::is_whitespace)
}

/// `Character.isNewline`: U+000A…U+000D, U+0085, U+2028, U+2029 first.
pub fn is_newline(character: &str) -> bool {
    first(character).is_some_and(scalar_is_newline)
}

/// The scalars `Character.isNewline` and `CharacterSet.newlines` share.
pub fn scalar_is_newline(c: char) -> bool {
    matches!(c, '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

/// `Character.asciiValue`: one ASCII scalar, or "\r\n" (which Swift reads as "\n").
pub fn ascii_value(character: &str) -> Option<u8> {
    if character == "\r\n" {
        return Some(b'\n');
    }
    single(character).filter(char::is_ascii).map(|c| c as u8)
}

/// `Character.isASCII`.
pub fn is_ascii(character: &str) -> bool {
    ascii_value(character).is_some()
}

/// `Character.hexDigitValue`: one scalar, ASCII or its full-width form.
pub fn hex_digit_value(character: &str) -> Option<u32> {
    let c = single(character)?;
    match c {
        '0'..='9' => Some(c as u32 - '0' as u32),
        'a'..='f' => Some(c as u32 - 'a' as u32 + 10),
        'A'..='F' => Some(c as u32 - 'A' as u32 + 10),
        '\u{FF10}'..='\u{FF19}' => Some(c as u32 - 0xFF10),
        '\u{FF21}'..='\u{FF26}' => Some(c as u32 - 0xFF21 + 10),
        '\u{FF41}'..='\u{FF46}' => Some(c as u32 - 0xFF41 + 10),
        _ => None,
    }
}

/// `Character.isHexDigit`.
pub fn is_hex_digit(character: &str) -> bool {
    hex_digit_value(character).is_some()
}
