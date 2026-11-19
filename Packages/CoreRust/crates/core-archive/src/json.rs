//! JSON exactly as Foundation reads and writes it for the files of the archive and the model.
//!
//! Writing is `JSONEncoder` with `.sortedKeys` and `.withoutEscapingSlashes`, compact or with
//! `.prettyPrinted`: keys in the order of their bytes, two spaces a level, `" : "` between a key
//! and its value, an empty container as an open line, control characters as `\b`, `\t`, `\n`,
//! `\f`, `\r` or `\u00xx`.
//!
//! Reading is `JSONDecoder`'s grammar, which is a little wider than the RFC: a UTF-8 or UTF-16
//! byte-order mark at the start, a comma after the last member or element, and nesting up to 512
//! levels; a key repeated in one object keeps its first value. Numbers are kept as text and
//! turned into integers by `JSONDecoder`'s rules (`int`), so a file reads to the same values,
//! and fails on the same ones, as it does in the Swift core.

/// A JSON value. Objects keep their members in the order of the text, repeats included;
/// `get` finds the first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    /// The number as written in the text (or as it is to be written).
    Number(String),
    String(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    /// The value of the first member named `key` of an object.
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        match self {
            JsonValue::Object(members) => members.iter().find(|(name, _)| name == key).map(|(_, value)| value),
            _ => None,
        }
    }

    pub fn int(value: i64) -> JsonValue {
        JsonValue::Number(value.to_string())
    }

    pub fn string(text: &str) -> JsonValue {
        JsonValue::String(text.to_string())
    }

    /// An object from members in any order; the writer sorts them.
    pub fn object(members: Vec<(&str, JsonValue)>) -> JsonValue {
        JsonValue::Object(members.into_iter().map(|(key, value)| (key.to_string(), value)).collect())
    }
}

// MARK: - Writing

/// `JSONEncoder` with `.sortedKeys`, `.withoutEscapingSlashes`.
pub fn compact(value: &JsonValue) -> String {
    let mut out = String::new();
    write(value, None, &mut out);
    out
}

/// `JSONEncoder` with `.sortedKeys`, `.prettyPrinted`, `.withoutEscapingSlashes`.
pub fn pretty(value: &JsonValue) -> String {
    let mut out = String::new();
    write(value, Some(0), &mut out);
    out
}

fn pad(depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn write(value: &JsonValue, depth: Option<usize>, out: &mut String) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
        JsonValue::Number(text) => out.push_str(text),
        JsonValue::String(text) => write_string(text, out),
        JsonValue::Array(items) => {
            out.push('[');
            match depth {
                None => {
                    for (index, item) in items.iter().enumerate() {
                        if index > 0 {
                            out.push(',');
                        }
                        write(item, None, out);
                    }
                }
                Some(level) => {
                    out.push('\n');
                    if items.is_empty() {
                        out.push('\n');
                    }
                    for (index, item) in items.iter().enumerate() {
                        pad(level + 1, out);
                        write(item, Some(level + 1), out);
                        out.push_str(if index + 1 < items.len() { ",\n" } else { "\n" });
                    }
                    pad(level, out);
                }
            }
            out.push(']');
        }
        JsonValue::Object(members) => {
            let mut sorted: Vec<&(String, JsonValue)> = members.iter().collect();
            sorted.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
            out.push('{');
            match depth {
                None => {
                    for (index, (key, item)) in sorted.iter().enumerate() {
                        if index > 0 {
                            out.push(',');
                        }
                        write_string(key, out);
                        out.push(':');
                        write(item, None, out);
                    }
                }
                Some(level) => {
                    out.push('\n');
                    if sorted.is_empty() {
                        out.push('\n');
                    }
                    for (index, (key, item)) in sorted.iter().enumerate() {
                        pad(level + 1, out);
                        write_string(key, out);
                        out.push_str(" : ");
                        write(item, Some(level + 1), out);
                        out.push_str(if index + 1 < sorted.len() { ",\n" } else { "\n" });
                    }
                    pad(level, out);
                }
            }
            out.push('}');
        }
    }
}

fn write_string(text: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            control if (control as u32) < 0x20 => {
                let code = control as u32 as usize;
                out.push_str("\\u00");
                out.push(char::from(HEX[code >> 4]));
                out.push(char::from(HEX[code & 0x0F]));
            }
            other => out.push(other),
        }
    }
    out.push('"');
}

// MARK: - Reading

/// Nesting deeper than this is refused, as `JSONDecoder` refuses it.
const MAXIMUM_DEPTH: usize = 512;

/// The value of a whole JSON text, or `None` for text `JSONDecoder` would not read.
pub fn parse(bytes: &[u8]) -> Option<JsonValue> {
    let text = decode_text(bytes)?;
    let mut reader = Reader { chars: text.chars().collect(), position: 0 };
    reader.skip_whitespace();
    let value = reader.value(0)?;
    reader.skip_whitespace();
    if reader.position != reader.chars.len() {
        return None;
    }
    Some(value)
}

/// The text of the bytes: UTF-8, with or without its mark; UTF-16 when a mark says so.
fn decode_text(bytes: &[u8]) -> Option<String> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8(rest.to_vec()).ok();
    }
    let utf16 = |rest: &[u8], little: bool| -> Option<String> {
        if !rest.len().is_multiple_of(2) {
            return None;
        }
        let units: Vec<u16> =
            rest.chunks(2)
                .map(|pair| {
                    if little { u16::from_le_bytes([pair[0], pair[1]]) } else { u16::from_be_bytes([pair[0], pair[1]]) }
                })
                .collect();
        String::from_utf16(&units).ok()
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, true);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, false);
    }
    String::from_utf8(bytes.to_vec()).ok()
}

struct Reader {
    chars: Vec<char>,
    position: usize,
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.position).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.position += 1;
        }
    }

    fn literal(&mut self, word: &str, value: JsonValue) -> Option<JsonValue> {
        for expected in word.chars() {
            if self.peek() != Some(expected) {
                return None;
            }
            self.position += 1;
        }
        Some(value)
    }

    fn value(&mut self, depth: usize) -> Option<JsonValue> {
        match self.peek()? {
            '{' => self.object(depth + 1),
            '[' => self.array(depth + 1),
            '"' => self.string().map(JsonValue::String),
            't' => self.literal("true", JsonValue::Bool(true)),
            'f' => self.literal("false", JsonValue::Bool(false)),
            'n' => self.literal("null", JsonValue::Null),
            '-' | '0'..='9' => self.number().map(JsonValue::Number),
            _ => None,
        }
    }

    fn object(&mut self, depth: usize) -> Option<JsonValue> {
        if depth > MAXIMUM_DEPTH {
            return None;
        }
        self.position += 1;
        let mut members = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some('}') {
            self.position += 1;
            return Some(JsonValue::Object(members));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some('"') {
                return None;
            }
            let key = self.string()?;
            self.skip_whitespace();
            if self.peek() != Some(':') {
                return None;
            }
            self.position += 1;
            self.skip_whitespace();
            let value = self.value(depth)?;
            members.push((key, value));
            self.skip_whitespace();
            match self.peek()? {
                ',' => {
                    self.position += 1;
                    self.skip_whitespace();
                    // A comma after the last member is taken, as Foundation takes it.
                    if self.peek() == Some('}') {
                        self.position += 1;
                        return Some(JsonValue::Object(members));
                    }
                }
                '}' => {
                    self.position += 1;
                    return Some(JsonValue::Object(members));
                }
                _ => return None,
            }
        }
    }

    fn array(&mut self, depth: usize) -> Option<JsonValue> {
        if depth > MAXIMUM_DEPTH {
            return None;
        }
        self.position += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(']') {
            self.position += 1;
            return Some(JsonValue::Array(items));
        }
        loop {
            self.skip_whitespace();
            items.push(self.value(depth)?);
            self.skip_whitespace();
            match self.peek()? {
                ',' => {
                    self.position += 1;
                    self.skip_whitespace();
                    if self.peek() == Some(']') {
                        self.position += 1;
                        return Some(JsonValue::Array(items));
                    }
                }
                ']' => {
                    self.position += 1;
                    return Some(JsonValue::Array(items));
                }
                _ => return None,
            }
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let mut value = 0u32;
        for _ in 0..4 {
            let digit = self.peek()?.to_digit(16)?;
            value = value * 16 + digit;
            self.position += 1;
        }
        Some(value)
    }

    fn string(&mut self) -> Option<String> {
        self.position += 1;
        let mut text = String::new();
        loop {
            let character = self.peek()?;
            self.position += 1;
            match character {
                '"' => return Some(text),
                '\\' => {
                    let escape = self.peek()?;
                    self.position += 1;
                    match escape {
                        '"' => text.push('"'),
                        '\\' => text.push('\\'),
                        '/' => text.push('/'),
                        'b' => text.push('\u{8}'),
                        'f' => text.push('\u{c}'),
                        'n' => text.push('\n'),
                        'r' => text.push('\r'),
                        't' => text.push('\t'),
                        'u' => {
                            let unit = self.hex4()?;
                            if (0xD800..0xDC00).contains(&unit) {
                                if self.peek() != Some('\\') {
                                    return None;
                                }
                                self.position += 1;
                                if self.peek() != Some('u') {
                                    return None;
                                }
                                self.position += 1;
                                let low = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&low) {
                                    return None;
                                }
                                text.push(char::from_u32(0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00))?);
                            } else {
                                text.push(char::from_u32(unit)?);
                            }
                        }
                        _ => return None,
                    }
                }
                control if (control as u32) < 0x20 => return None,
                other => text.push(other),
            }
        }
    }

    fn digits(&mut self) -> usize {
        let start = self.position;
        while matches!(self.peek(), Some('0'..='9')) {
            self.position += 1;
        }
        self.position - start
    }

    fn number(&mut self) -> Option<String> {
        let start = self.position;
        if self.peek() == Some('-') {
            self.position += 1;
        }
        match self.peek()? {
            '0' => {
                self.position += 1;
                if matches!(self.peek(), Some('0'..='9')) {
                    return None;
                }
            }
            '1'..='9' => {
                self.digits();
            }
            _ => return None,
        }
        if self.peek() == Some('.') {
            self.position += 1;
            if self.digits() == 0 {
                return None;
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.position += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.position += 1;
            }
            if self.digits() == 0 {
                return None;
            }
        }
        Some(self.chars[start..self.position].iter().collect())
    }
}

/// `Int` (and `Int64`) from a JSON number as `JSONDecoder` makes one: plain digits are read
/// exactly and must fit; a number with a fraction or an exponent is taken through `Double` while
/// it is below 2^53, and through its exact decimal value beyond, and must be a whole number that
/// fits. `None` where `JSONDecoder` fails — which it reports with no field named.
pub fn int(text: &str) -> Option<i64> {
    if !text.contains(['.', 'e', 'E']) {
        return text.parse::<i64>().ok();
    }
    let double: f64 = text.parse().ok()?;
    if !double.is_finite() {
        return None;
    }
    if double.abs() < 9_007_199_254_740_992.0 {
        if double.fract() != 0.0 {
            return None;
        }
        #[allow(clippy::cast_possible_truncation)]
        return Some(double as i64);
    }
    exact_integer(text)
}

/// The exact value of a decimal number that is a whole number fitting in `i64`.
fn exact_integer(text: &str) -> Option<i64> {
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(index) => (&body[..index], body[index + 1..].parse::<i64>().ok()?),
        None => (body, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let mut digits: String = format!("{whole}{fraction}");
    let mut scale = exponent - fraction.len() as i64;
    while scale < 0 {
        if !digits.ends_with('0') {
            return None;
        }
        digits.pop();
        scale += 1;
    }
    if scale > 40 {
        return None;
    }
    for _ in 0..scale {
        digits.push('0');
    }
    let trimmed = digits.trim_start_matches('0');
    let magnitude: i128 = if trimmed.is_empty() { 0 } else { trimmed.parse::<i128>().ok()? };
    let value = if negative { -magnitude } else { magnitude };
    i64::try_from(value).ok()
}
