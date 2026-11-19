//! A forward scanner over the tags of a small, flat XML document.
//!
//! The scanner understands exactly what the Bank of Russia feed uses — a prolog, elements,
//! attributes and character data — plus comments, CDATA and the five predefined entities, and
//! it is indifferent to line breaks and to extra whitespace inside tags. Anything it cannot
//! make sense of raises `CoreError::MalformedExpression` with the scalar offset of the problem.

use std::collections::BTreeMap;

use core_kit::CoreError;

/// The pieces a document is cut into: an opening tag with its attributes, a closing tag, or a
/// run of character data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XMLEvent {
    Start { name: String, attributes: BTreeMap<String, String>, is_self_closing: bool },
    End { name: String },
    Text(String),
}

fn malformed(position: usize) -> CoreError {
    CoreError::MalformedExpression { position: i64::try_from(position).unwrap_or(i64::MAX) }
}

pub struct XMLTagScanner {
    scalars: Vec<char>,
    index: usize,
}

impl XMLTagScanner {
    pub fn new(text: &str) -> Self {
        XMLTagScanner { scalars: text.chars().collect(), index: 0 }
    }

    /// Offset the scanner stopped at, used for error reporting by the caller.
    pub fn position(&self) -> usize {
        self.index
    }

    pub fn is_at_end(&self) -> bool {
        self.index >= self.scalars.len()
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Result<Option<XMLEvent>, CoreError> {
        while self.index < self.scalars.len() {
            if self.scalars[self.index] == '<' {
                if self.matches("<?") {
                    self.skip_until("?>", self.index)?;
                    continue;
                }
                if self.matches("<!--") {
                    self.skip_until("-->", self.index)?;
                    continue;
                }
                if self.matches("<![CDATA[") {
                    let start = self.index + 9;
                    let end = self.find("]]>", start)?;
                    self.index = end + 3;
                    return Ok(Some(XMLEvent::Text(self.string(start, end))));
                }
                if self.matches("<!") {
                    let end = self.find(">", self.index)?;
                    self.index = end + 1;
                    continue;
                }
                if self.matches("</") {
                    return self.read_closing_tag().map(Some);
                }
                return self.read_opening_tag().map(Some);
            }
            let start = self.index;
            while self.index < self.scalars.len() && self.scalars[self.index] != '<' {
                self.index += 1;
            }
            return self.decode_entities(start, self.index).map(|t| Some(XMLEvent::Text(t)));
        }
        Ok(None)
    }

    fn at(&self, index: usize) -> Option<char> {
        self.scalars.get(index).copied()
    }

    fn read_closing_tag(&mut self) -> Result<XMLEvent, CoreError> {
        let origin = self.index;
        self.index += 2;
        let name = self.read_name();
        if name.is_empty() {
            return Err(malformed(origin));
        }
        self.skip_whitespace();
        if self.at(self.index) != Some('>') {
            return Err(malformed(self.index));
        }
        self.index += 1;
        Ok(XMLEvent::End { name })
    }

    fn read_opening_tag(&mut self) -> Result<XMLEvent, CoreError> {
        let origin = self.index;
        self.index += 1;
        let name = self.read_name();
        if name.is_empty() {
            return Err(malformed(origin));
        }
        let mut attributes = BTreeMap::new();
        loop {
            self.skip_whitespace();
            let Some(c) = self.at(self.index) else { return Err(malformed(origin)) };
            if c == '>' {
                self.index += 1;
                return Ok(XMLEvent::Start { name, attributes, is_self_closing: false });
            }
            if c == '/' {
                self.index += 1;
                if self.at(self.index) != Some('>') {
                    return Err(malformed(self.index));
                }
                self.index += 1;
                return Ok(XMLEvent::Start { name, attributes, is_self_closing: true });
            }
            let attribute_start = self.index;
            let key = self.read_name();
            if key.is_empty() {
                return Err(malformed(attribute_start));
            }
            self.skip_whitespace();
            if self.at(self.index) != Some('=') {
                return Err(malformed(self.index));
            }
            self.index += 1;
            self.skip_whitespace();
            let quote = match self.at(self.index) {
                Some(q @ ('"' | '\'')) => q,
                _ => return Err(malformed(self.index)),
            };
            self.index += 1;
            let value_start = self.index;
            while self.index < self.scalars.len() && self.scalars[self.index] != quote {
                self.index += 1;
            }
            if self.index >= self.scalars.len() {
                return Err(malformed(attribute_start));
            }
            let value = self.decode_entities(value_start, self.index)?;
            self.index += 1;
            attributes.insert(key, value);
        }
    }

    fn read_name(&mut self) -> String {
        let start = self.index;
        while self.index < self.scalars.len() && is_name_scalar(self.scalars[self.index]) {
            self.index += 1;
        }
        self.string(start, self.index)
    }

    fn skip_whitespace(&mut self) {
        while self.index < self.scalars.len() && matches!(self.scalars[self.index], ' ' | '\n' | '\r' | '\t') {
            self.index += 1;
        }
    }

    fn matches(&self, literal: &str) -> bool {
        let wanted: Vec<char> = literal.chars().collect();
        self.index + wanted.len() <= self.scalars.len()
            && self.scalars[self.index..self.index + wanted.len()] == wanted[..]
    }

    fn find(&self, literal: &str, start: usize) -> Result<usize, CoreError> {
        let wanted: Vec<char> = literal.chars().collect();
        if wanted.is_empty() || self.scalars.len() < wanted.len() {
            return Err(malformed(start));
        }
        let mut cursor = start;
        while cursor + wanted.len() <= self.scalars.len() {
            if self.scalars[cursor..cursor + wanted.len()] == wanted[..] {
                return Ok(cursor);
            }
            cursor += 1;
        }
        Err(malformed(start))
    }

    fn skip_until(&mut self, literal: &str, start: usize) -> Result<(), CoreError> {
        self.index = self.find(literal, start)? + literal.chars().count();
        Ok(())
    }

    fn string(&self, start: usize, end: usize) -> String {
        self.scalars[start..end].iter().collect()
    }

    /// Expands the five predefined entities and numeric character references.
    fn decode_entities(&self, start: usize, end: usize) -> Result<String, CoreError> {
        let mut out = String::with_capacity(end - start);
        let mut cursor = start;
        while cursor < end {
            if self.scalars[cursor] != '&' {
                out.push(self.scalars[cursor]);
                cursor += 1;
                continue;
            }
            let mut terminator = cursor + 1;
            while terminator < end && self.scalars[terminator] != ';' && terminator - cursor <= 10 {
                terminator += 1;
            }
            if terminator >= end || self.scalars[terminator] != ';' {
                return Err(malformed(cursor));
            }
            let name = self.string(cursor + 1, terminator);
            match name.as_str() {
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                _ => {
                    let Some(digits) = name.strip_prefix('#') else { return Err(malformed(cursor)) };
                    let code = match digits.strip_prefix(['x', 'X']) {
                        Some(hex) => swift_u32(hex, 16),
                        None => swift_u32(digits, 10),
                    };
                    let scalar = code.and_then(char::from_u32).ok_or_else(|| malformed(cursor))?;
                    out.push(scalar);
                }
            }
            cursor = terminator + 1;
        }
        Ok(out)
    }
}

/// `UInt32(text, radix:)`: an optional `+`, then digits of the radix, nothing else.
fn swift_u32(text: &str, radix: u32) -> Option<u32> {
    let body = text.strip_prefix('+').unwrap_or(text);
    if body.is_empty() || !body.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    u32::from_str_radix(body, radix).ok()
}

fn is_name_scalar(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':') || c as u32 > 0x7F
}
