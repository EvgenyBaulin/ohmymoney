//! The few XML events a spreadsheet's parts need: an element opens (with its attributes), closes,
//! or text appears. Namespace prefixes are dropped (`x:row` is `row`). It is not a validating
//! parser and does not try to be one: a sheet is plain, machine-written XML.

use std::collections::BTreeMap;

use core_kit::kit::text;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XmlEvent {
    Open { name: String, attributes: BTreeMap<String, String>, self_closing: bool },
    Close { name: String },
    Text(String),
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Calls `handle` for every event of the document in order.
pub fn scan(bytes: &[u8], handle: &mut dyn FnMut(XmlEvent)) {
    let count = bytes.len();
    let mut index = 0;
    while index < count {
        if bytes[index] != b'<' {
            let start = index;
            while index < count && bytes[index] != b'<' {
                index += 1;
            }
            handle(XmlEvent::Text(decode_entities(&bytes[start..index])));
            continue;
        }
        // `<!-- … -->`, `<![CDATA[ … ]]>`, `<!DOCTYPE …>` and `<? … ?>`.
        if bytes[index..].starts_with(b"<!--") {
            index = find(bytes, index + 4, b"-->").map(|i| i + 3).unwrap_or(count);
            continue;
        }
        if bytes[index..].starts_with(b"<![CDATA[") {
            let end = find(bytes, index + 9, b"]]>").unwrap_or(count);
            handle(XmlEvent::Text(lossy(&bytes[index + 9..end])));
            index = count.min(end + 3);
            continue;
        }
        if index + 1 < count && (bytes[index + 1] == b'?' || bytes[index + 1] == b'!') {
            while index < count && bytes[index] != b'>' {
                index += 1;
            }
            index += 1;
            continue;
        }
        // A tag: find its end outside quoted attribute values.
        let mut end = index + 1;
        let mut quote = 0u8;
        while end < count {
            let byte = bytes[end];
            if quote != 0 {
                if byte == quote {
                    quote = 0;
                }
            } else if byte == b'"' || byte == b'\'' {
                quote = byte;
            } else if byte == b'>' {
                break;
            }
            end += 1;
        }
        if end >= count {
            return;
        }
        handle(tag(&bytes[index + 1..end]));
        index = end + 1;
    }
}

/// Every event of a document, in order.
pub fn events(bytes: &[u8]) -> Vec<XmlEvent> {
    let mut all = Vec::new();
    scan(bytes, &mut |event| all.push(event));
    all
}

fn tag(body: &[u8]) -> XmlEvent {
    let mut slice = body;
    if slice.first() == Some(&b'/') {
        slice = &slice[1..];
        let name = lossy(slice);
        return XmlEvent::Close { name: local_name(text::trimmed_spaces(&name)) };
    }
    let mut self_closing = false;
    if slice.last() == Some(&b'/') {
        self_closing = true;
        slice = &slice[..slice.len() - 1];
    }
    let end = slice.len();
    let mut cursor = 0;
    while cursor < end && !is_space(slice[cursor]) {
        cursor += 1;
    }
    let name = local_name(&lossy(&slice[..cursor]));
    let mut attributes = BTreeMap::new();
    while cursor < end {
        while cursor < end && is_space(slice[cursor]) {
            cursor += 1;
        }
        let key_start = cursor;
        while cursor < end && slice[cursor] != b'=' && !is_space(slice[cursor]) {
            cursor += 1;
        }
        let key = lossy(&slice[key_start..cursor]);
        while cursor < end && slice[cursor] != b'"' && slice[cursor] != b'\'' {
            cursor += 1;
        }
        if cursor >= end {
            break;
        }
        let quote = slice[cursor];
        cursor += 1;
        let value_start = cursor;
        while cursor < end && slice[cursor] != quote {
            cursor += 1;
        }
        if !key.is_empty() {
            attributes.insert(local_name(&key), decode_entities(&slice[value_start..cursor.min(end)]));
        }
        cursor += 1;
    }
    XmlEvent::Open { name, attributes, self_closing }
}

fn local_name(name: &str) -> String {
    match name.rfind(':') {
        Some(colon) => name[colon + 1..].to_string(),
        None => name.to_string(),
    }
}

fn is_space(byte: u8) -> bool {
    matches!(byte, 0x20 | 0x09 | 0x0A | 0x0D)
}

fn find(bytes: &[u8], from: usize, pattern: &[u8]) -> Option<usize> {
    let mut index = from;
    while index + pattern.len() <= bytes.len() {
        if bytes[index..index + pattern.len()] == *pattern {
            return Some(index);
        }
        index += 1;
    }
    None
}

/// `UInt32(text, radix:)` of Swift: an optional sign, then digits of the radix.
fn swift_u32(text: &str, radix: u32) -> Option<u32> {
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'+') => (false, &text[1..]),
        Some(b'-') => (true, &text[1..]),
        _ => (false, text),
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    let value = u32::from_str_radix(digits, radix).ok()?;
    if negative && value != 0 { None } else { Some(value) }
}

/// `&amp; &lt; &gt; &quot; &apos;` and numeric references, decimal and hexadecimal. The text is
/// walked by characters, as the Swift original walks it: a reference is at most ten characters
/// from its `&` to its `;`.
pub fn decode_entities(bytes: &[u8]) -> String {
    let text = lossy(bytes);
    if !text.contains('&') {
        return text;
    }
    let characters: Vec<&str> = text.graphemes(true).collect();
    let mut result = String::with_capacity(text.len());
    let mut position = 0;
    while position < characters.len() {
        if characters[position] != "&" {
            result.push_str(characters[position]);
            position += 1;
            continue;
        }
        let semicolon = characters[position..].iter().position(|c| *c == ";").map(|offset| position + offset);
        let replacement = match semicolon {
            Some(semicolon) if semicolon - position <= 10 => {
                let name: String = characters[position + 1..semicolon].concat();
                let found = match name.as_str() {
                    "amp" => Some("&".to_string()),
                    "lt" => Some("<".to_string()),
                    "gt" => Some(">".to_string()),
                    "quot" => Some("\"".to_string()),
                    "apos" => Some("'".to_string()),
                    _ => {
                        let number = if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
                            swift_u32(hex, 16)
                        } else if let Some(decimal) = name.strip_prefix('#') {
                            swift_u32(decimal, 10)
                        } else {
                            None
                        };
                        number.and_then(char::from_u32).map(String::from)
                    }
                };
                found.map(|r| (r, semicolon))
            }
            _ => None,
        };
        match replacement {
            Some((replacement, semicolon)) => {
                result.push_str(&replacement);
                position = semicolon + 1;
            }
            None => {
                result.push('&');
                position += 1;
            }
        }
    }
    result
}
