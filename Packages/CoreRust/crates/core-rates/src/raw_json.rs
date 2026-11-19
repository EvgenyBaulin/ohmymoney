//! A JSON tree in which numbers keep the exact text the document carried.
//!
//! A general JSON reader hands numbers back as binary floating point, which would put a
//! rounding error between the published rate and the decimal the ledger stores — money in this
//! project never passes through floating point. Keeping the digits verbatim lets the decimal
//! reader take the published value with no intermediate step.

use std::collections::BTreeMap;

use core_kit::kit::decimal_math;
use core_kit::{CoreError, Decimal};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RawJSON {
    Object(BTreeMap<String, RawJSON>),
    Array(Vec<RawJSON>),
    String(String),
    /// The number exactly as written, converted by the caller.
    Number(String),
    Bool(bool),
    Null,
}

fn malformed(position: usize) -> CoreError {
    CoreError::MalformedExpression { position: i64::try_from(position).unwrap_or(i64::MAX) }
}

impl RawJSON {
    /// How deep objects and arrays may nest. Both are read by recursion, so without a ceiling a
    /// document of a few hundred thousand brackets — the mirror is somebody else's server, and
    /// a captive portal can answer in its place — runs the stack out instead of raising an
    /// error. The mirror's own document nests three levels.
    pub const MAX_DEPTH: usize = 64;

    pub fn object_value(&self) -> Option<&BTreeMap<String, RawJSON>> {
        if let RawJSON::Object(members) = self { Some(members) } else { None }
    }

    pub fn string_value(&self) -> Option<&str> {
        if let RawJSON::String(text) = self { Some(text) } else { None }
    }

    /// Digits of a number, or of a string that holds one: some mirrors quote their values.
    pub fn number_text(&self) -> Option<&str> {
        match self {
            RawJSON::Number(digits) => Some(digits),
            RawJSON::String(text) => Some(text),
            _ => None,
        }
    }

    /// Reads the number as a decimal, accepting the exponent form JSON allows.
    pub fn decimal_value(&self) -> Option<Decimal> {
        let text = self.number_text()?;
        if text.contains('e') || text.contains('E') {
            return decimal_math::foundation_decimal(text);
        }
        decimal_math::parse(text)
    }

    pub fn int_value(&self) -> Option<i64> {
        self.number_text()?.parse().ok()
    }

    /// Minimal reader for the subset of JSON the rate mirrors emit: objects, arrays, strings
    /// with escapes, numbers as text, the three literals.
    pub fn parse(data: &[u8]) -> Result<RawJSON, CoreError> {
        let mut reader = Reader { bytes: data, offset: 0, depth: 0 };
        let value = reader.value()?;
        reader.skip_whitespace();
        if reader.offset < data.len() {
            return Err(malformed(reader.offset));
        }
        Ok(value)
    }

    pub fn parse_text(text: &str) -> Result<RawJSON, CoreError> {
        Self::parse(text.as_bytes())
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
    /// Objects and arrays open around the current position.
    depth: usize,
}

impl Reader<'_> {
    fn skip_whitespace(&mut self) {
        while self.offset < self.bytes.len() && matches!(self.bytes[self.offset], b' ' | b'\t' | b'\n' | b'\r') {
            self.offset += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.offset).copied()
    }

    fn value(&mut self) -> Result<RawJSON, CoreError> {
        self.skip_whitespace();
        let Some(byte) = self.peek() else { return Err(malformed(self.offset)) };
        match byte {
            b'{' | b'[' => {
                if self.depth >= RawJSON::MAX_DEPTH {
                    return Err(malformed(self.offset));
                }
                self.depth += 1;
                let result = if byte == b'{' { self.object() } else { self.array() };
                self.depth -= 1;
                result
            }
            b'"' => Ok(RawJSON::String(self.string()?)),
            b't' => self.literal("true").map(|_| RawJSON::Bool(true)),
            b'f' => self.literal("false").map(|_| RawJSON::Bool(false)),
            b'n' => self.literal("null").map(|_| RawJSON::Null),
            _ => Ok(RawJSON::Number(self.number()?)),
        }
    }

    fn literal(&mut self, text: &str) -> Result<(), CoreError> {
        let wanted = text.as_bytes();
        if self.offset + wanted.len() > self.bytes.len()
            || &self.bytes[self.offset..self.offset + wanted.len()] != wanted
        {
            return Err(malformed(self.offset));
        }
        self.offset += wanted.len();
        Ok(())
    }

    fn object(&mut self) -> Result<RawJSON, CoreError> {
        self.offset += 1;
        let mut members = BTreeMap::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.offset += 1;
            return Ok(RawJSON::Object(members));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(malformed(self.offset));
            }
            let key = self.string()?;
            self.skip_whitespace();
            if self.peek() != Some(b':') {
                return Err(malformed(self.offset));
            }
            self.offset += 1;
            let value = self.value()?;
            members.insert(key, value);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.offset += 1,
                Some(b'}') => {
                    self.offset += 1;
                    return Ok(RawJSON::Object(members));
                }
                _ => return Err(malformed(self.offset)),
            }
        }
    }

    fn array(&mut self) -> Result<RawJSON, CoreError> {
        self.offset += 1;
        let mut items = Vec::new();
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.offset += 1;
            return Ok(RawJSON::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.skip_whitespace();
            match self.peek() {
                Some(b',') => self.offset += 1,
                Some(b']') => {
                    self.offset += 1;
                    return Ok(RawJSON::Array(items));
                }
                _ => return Err(malformed(self.offset)),
            }
        }
    }

    fn number(&mut self) -> Result<String, CoreError> {
        let start = self.offset;
        if self.peek() == Some(b'-') {
            self.offset += 1;
        }
        let mut digits = 0;
        while let Some(byte) = self.peek() {
            match byte {
                b'0'..=b'9' => {
                    digits += 1;
                    self.offset += 1;
                }
                b'.' | b'e' | b'E' | b'+' | b'-' => self.offset += 1,
                _ => break,
            }
        }
        if digits == 0 {
            return Err(malformed(start));
        }
        Ok(String::from_utf8_lossy(&self.bytes[start..self.offset]).into_owned())
    }

    fn string(&mut self) -> Result<String, CoreError> {
        let start = self.offset;
        self.offset += 1;
        let mut text = String::new();
        let mut utf8: Vec<u8> = Vec::new();
        let flush = |utf8: &mut Vec<u8>, text: &mut String| {
            if !utf8.is_empty() {
                text.push_str(&String::from_utf8_lossy(utf8));
                utf8.clear();
            }
        };
        while let Some(byte) = self.peek() {
            if byte == b'"' {
                self.offset += 1;
                flush(&mut utf8, &mut text);
                return Ok(text);
            }
            if byte != b'\\' {
                utf8.push(byte);
                self.offset += 1;
                continue;
            }
            flush(&mut utf8, &mut text);
            self.offset += 1;
            let Some(escape) = self.peek() else { return Err(malformed(start)) };
            self.offset += 1;
            match escape {
                b'"' => text.push('"'),
                b'\\' => text.push('\\'),
                b'/' => text.push('/'),
                b'b' => text.push('\u{08}'),
                b'f' => text.push('\u{0C}'),
                b'n' => text.push('\n'),
                b'r' => text.push('\r'),
                b't' => text.push('\t'),
                b'u' => text.push(self.escaped_scalar(start)?),
                _ => return Err(malformed(self.offset - 1)),
            }
        }
        Err(malformed(start))
    }

    /// Reads `\uXXXX`, joining a surrogate pair when one follows.
    fn escaped_scalar(&mut self, start: usize) -> Result<char, CoreError> {
        let first = self.hex_quad(start)?;
        if !(0xD800..=0xDBFF).contains(&first) {
            return char::from_u32(first).ok_or_else(|| malformed(start));
        }
        if self.offset + 1 >= self.bytes.len()
            || self.bytes[self.offset] != b'\\'
            || self.bytes[self.offset + 1] != b'u'
        {
            return Err(malformed(start));
        }
        self.offset += 2;
        let second = self.hex_quad(start)?;
        if !(0xDC00..=0xDFFF).contains(&second) {
            return Err(malformed(start));
        }
        char::from_u32(0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)).ok_or_else(|| malformed(start))
    }

    fn hex_quad(&mut self, start: usize) -> Result<u32, CoreError> {
        if self.offset + 4 > self.bytes.len() {
            return Err(malformed(start));
        }
        let mut code = 0u32;
        for _ in 0..4 {
            let digit = (self.bytes[self.offset] as char).to_digit(16).ok_or_else(|| malformed(start))?;
            code = code << 4 | digit;
            self.offset += 1;
        }
        Ok(code)
    }
}
