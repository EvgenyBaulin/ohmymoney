//! Small text and number helpers shared by the statement readers.

use core_kit::kit::{decimal_math, text as kit_text};
use core_kit::{AmountE4, CurrencyCode};
use unicode_segmentation::UnicodeSegmentation;

use crate::swift_text;

/// The parts of `text` between single-space characters, empty parts dropped
/// (`split(separator: " ")` of Swift, which compares whole characters).
pub(crate) fn words(text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    for g in text.graphemes(true) {
        if g == " " {
            if !current.is_empty() {
                result.push(std::mem::take(&mut current));
            }
        } else {
            current.push_str(g);
        }
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}

/// Collapses every run of whitespace (including no-break and narrow no-break spaces) into one
/// space and trims the ends. Bank texts carry stray double spaces, a leading space and line breaks
/// inside one field.
pub fn collapse(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut pending_space = false;
    for c in text.chars() {
        if is_space(c) {
            pending_space = !result.is_empty();
        } else {
            if pending_space {
                result.push(' ');
            }
            pending_space = false;
            result.push(c);
        }
    }
    result
}

pub fn is_space(c: char) -> bool {
    matches!(c as u32, 0x20 | 0x09 | 0x0A | 0x0B | 0x0C | 0x0D | 0xA0 | 0x202F | 0x2009 | 0x200A | 0x2007)
}

/// Folds a phrase repeated back to back into one copy: «КИОН Оплата услуг КИОН Оплата услуг»
/// becomes «КИОН Оплата услуг». Comparison ignores case; the first copy is kept.
pub fn collapsing_repeated_phrase(text: &str) -> String {
    let words = words(&collapse(text));
    if words.len() < 2 {
        return words.join(" ");
    }
    let folded: Vec<String> = words.iter().map(|w| kit_text::lowercased(w)).collect();
    // The longest repeated block wins, so «a b a b» folds to «a b».
    let mut length = words.len() / 2;
    while length >= 1 {
        let mut start = 0;
        while start + 2 * length <= words.len() {
            let same = (0..length).all(|i| swift_text::same(&folded[start + i], &folded[start + length + i]));
            if same {
                let mut kept = words.clone();
                kept.drain(start + length..start + 2 * length);
                return collapsing_repeated_phrase(&kept.join(" "));
            }
            start += 1;
        }
        length -= 1;
    }
    words.join(" ")
}

/// The ASCII digits of `text` only.
pub fn digits(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// A phone number reduced to its last ten digits, so «+7 937 914-45-50», «89379144550» and
/// «79379144550» are one number. Fewer than ten digits stay as they are.
pub fn phone_key(text: &str) -> String {
    let all = digits(text);
    if all.len() > 10 { all[all.len() - 10..].to_string() } else { all }
}

/// A stable 64-bit FNV-1a hash as sixteen hex digits — it only keeps raw bank text out of the
/// stored duplicate key.
pub fn fnv1a(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    format!("{hash:016x}")
}

/// Reads the money written in bank statements: «-3 014.00 ₽», «2 208,50», «-1786,0», «+ 4,88 ₽»,
/// «– 5 000 ₽», «162,5». Blanks of every kind and `₽ $ €` are ignored; the sign may be
/// `+ - − – —` with blanks after it. Anything else — letters, two numbers, no digits — is `None`.
pub fn parse_amount(text: &str) -> Option<AmountE4> {
    let mut negative = false;
    let mut saw_sign = false;
    let mut body = String::new();
    for c in text.chars() {
        if is_space(c) {
            continue;
        }
        let sign = match c {
            '+' => Some(false),
            '-' | '\u{2212}' | '\u{2013}' | '\u{2014}' => Some(true),
            _ => None,
        };
        if let Some(is_minus) = sign
            && body.is_empty()
            && !saw_sign
        {
            negative = is_minus;
            saw_sign = true;
            continue;
        }
        match c {
            '₽' | '$' | '€' => continue,
            '0'..='9' | '.' | ',' => body.push(c),
            _ => return None,
        }
    }
    if body.is_empty() {
        return None;
    }
    let decimal = decimal_math::parse(&body)?;
    AmountE4::from_decimal(if negative { -decimal } else { decimal }).ok()
}

/// The currency a mark stands for; `None` for text that is not a known mark.
pub fn currency_for_mark(mark: &str) -> Option<CurrencyCode> {
    match kit_text::trimmed_spaces(mark) {
        "₽" | "руб" | "руб." | "RUB" => Some(CurrencyCode::new("RUB")),
        "$" | "USD" => Some(CurrencyCode::new("USD")),
        "€" | "EUR" => Some(CurrencyCode::new("EUR")),
        _ => None,
    }
}

/// Repairs the typical slips of character recognition inside one amount field and returns the
/// amount only if the repaired text reads as a number: `O`/`о` for 0, `l`/`I`/`|` for 1, `S` for 5,
/// a trailing `Р`/`P` for the rouble sign, and a blank torn in front of the decimal point
/// («3 014 .00»). A lost minus sign is not guessed.
pub fn parse_repairing_recognition(text: &str) -> Option<AmountE4> {
    if let Some(direct) = parse_amount(text) {
        return Some(direct);
    }
    let repaired: String = text
        .chars()
        .map(|c| match c {
            'O' | 'o' | 'О' | 'о' => '0',
            'l' | 'I' | '|' => '1',
            'S' => '5',
            'Р' | 'P' => '₽',
            other => other,
        })
        .collect();
    // Blanks in front of a separator are noise, blanks between digit groups are thousands.
    let mut tight = String::new();
    let mut pending = String::new();
    for g in repaired.graphemes(true) {
        if g == " " {
            pending.push_str(g);
        } else {
            if g != "." && g != "," {
                tight.push_str(&pending);
            }
            pending.clear();
            tight.push_str(g);
        }
    }
    parse_amount(&tight)
}

/// Calendar arithmetic that needs no calendar object: statements carry local dates and times of
/// the bank, and the time zone belongs to the bank profile, not to the machine.
pub mod civil {
    use core_kit::DateOnly;
    use core_kit::kit::date_only::civil as kit_civil;

    pub fn day_number(date: DateOnly) -> i64 {
        kit_civil::day_number(date)
    }

    pub fn date(day_number: i64) -> DateOnly {
        kit_civil::date(day_number)
    }

    pub fn is_valid(date: DateOnly) -> bool {
        if !(1..=12).contains(&date.month) || date.day < 1 || date.year < 1900 || date.year > 2200 {
            return false;
        }
        self::date(day_number(date)) == date
    }
}

/// The bytes of a statement file as text. Banks send UTF-8 (with or without a byte-order mark);
/// an older export may be windows-1251, tried only when the bytes are not valid UTF-8 and
/// reported so the preview can say so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    pub text: String,
    pub used_legacy_encoding: bool,
}

pub fn decode(data: &[u8]) -> Decoded {
    let bytes = data.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(data);
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Decoded { text: text.to_string(), used_legacy_encoding: false };
    }
    let text = bytes
        .iter()
        .map(|&byte| {
            if byte < 0x80 {
                char::from(byte)
            } else {
                char::from_u32(CP1251[usize::from(byte - 0x80)]).unwrap_or('\u{FFFD}')
            }
        })
        .collect();
    Decoded { text, used_legacy_encoding: true }
}

/// windows-1251 beyond ASCII (bytes 0x80…0xFF); 0x98 has no character.
const CP1251: [u32; 128] = [
    0x0402, 0x0403, 0x201A, 0x0453, 0x201E, 0x2026, 0x2020, 0x2021, 0x20AC, 0x2030, 0x0409, 0x2039, 0x040A, 0x040C,
    0x040B, 0x040F, 0x0452, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0xFFFD, 0x2122, 0x0459, 0x203A,
    0x045A, 0x045C, 0x045B, 0x045F, 0x00A0, 0x040E, 0x045E, 0x0408, 0x00A4, 0x0490, 0x00A6, 0x00A7, 0x0401, 0x00A9,
    0x0404, 0x00AB, 0x00AC, 0x00AD, 0x00AE, 0x0407, 0x00B0, 0x00B1, 0x0406, 0x0456, 0x0491, 0x00B5, 0x00B6, 0x00B7,
    0x0451, 0x2116, 0x0454, 0x00BB, 0x0458, 0x0405, 0x0455, 0x0457, 0x0410, 0x0411, 0x0412, 0x0413, 0x0414, 0x0415,
    0x0416, 0x0417, 0x0418, 0x0419, 0x041A, 0x041B, 0x041C, 0x041D, 0x041E, 0x041F, 0x0420, 0x0421, 0x0422, 0x0423,
    0x0424, 0x0425, 0x0426, 0x0427, 0x0428, 0x0429, 0x042A, 0x042B, 0x042C, 0x042D, 0x042E, 0x042F, 0x0430, 0x0431,
    0x0432, 0x0433, 0x0434, 0x0435, 0x0436, 0x0437, 0x0438, 0x0439, 0x043A, 0x043B, 0x043C, 0x043D, 0x043E, 0x043F,
    0x0440, 0x0441, 0x0442, 0x0443, 0x0444, 0x0445, 0x0446, 0x0447, 0x0448, 0x0449, 0x044A, 0x044B, 0x044C, 0x044D,
    0x044E, 0x044F,
];

/// Splits delimited text (`;` for the banks seen so far) into rows of fields. Quotes open a quoted
/// field only at the start of a field, so a stray `"` inside an unquoted value stays text. `\n`,
/// `\r\n` and `\r` all end a row, blank rows are dropped, and a doubled quote inside a quoted field
/// is one quote.
#[allow(unused_assignments)]
pub fn delimited_rows(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut field_started = false;
    let mut was_quoted = false;
    let mut scalars = text.chars().peekable();

    macro_rules! end_field {
        () => {{
            row.push(std::mem::take(&mut field));
            field_started = false;
            was_quoted = false;
        }};
    }
    macro_rules! end_row {
        () => {{
            if !(row.is_empty() && field.is_empty() && !was_quoted) {
                end_field!();
                rows.push(std::mem::take(&mut row));
            }
        }};
    }

    while let Some(c) = scalars.next() {
        if in_quotes {
            if c == '"' {
                if scalars.peek() == Some(&'"') {
                    scalars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        if c == '"' && !field_started {
            in_quotes = true;
            was_quoted = true;
            field_started = true;
        } else if c == delimiter {
            end_field!();
        } else if c == '\n' {
            end_row!();
        } else if c == '\r' {
            if scalars.peek() == Some(&'\n') {
                scalars.next();
            }
            end_row!();
        } else {
            field_started = true;
            field.push(c);
        }
    }
    if !field.is_empty() || !row.is_empty() || was_quoted {
        end_row!();
    }
    rows
}
