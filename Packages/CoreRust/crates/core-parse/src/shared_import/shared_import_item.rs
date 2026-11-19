//! The transient handoff between a share extension and the app. Parsing a bank message or
//! reading a receipt still uses the same core readers as a paste or a photo chosen in the app.

use serde::{Deserialize, Serialize};

use core_kit::kit::text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SharedImportKind {
    Image,
    Pdf,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SharedImportFailure {
    Invalid,
    NewerVersion,
    /// The envelope is no JSON of the expected shape (Swift's `DecodingError`).
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SharedImportItem {
    kind: SharedImportKind,
    data: Vec<u8>,
    filename: String,
}

/// The JSON of the handoff: `data` in base64, as Foundation's `JSONEncoder` writes `Data`.
#[derive(Serialize, Deserialize)]
struct Envelope {
    version: i64,
    kind: SharedImportKind,
    data: String,
    filename: String,
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encoded(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let triple = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for (index, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if index <= chunk.len() {
                out.push(char::from(ALPHABET[((triple >> shift) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Strict base64 with padding, as `Data(base64Encoded:)` reads it; `None` for anything else.
fn base64_decoded(written: &str) -> Option<Vec<u8>> {
    let bytes = written.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let value = |b: u8| ALPHABET.iter().position(|a| *a == b).map(|p| p as u32);
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for (index, chunk) in bytes.chunks(4).enumerate() {
        let last = index == bytes.len() / 4 - 1;
        let padding = chunk.iter().rev().take_while(|b| **b == b'=').count();
        if padding > 2 || (padding > 0 && !last) {
            return None;
        }
        let mut triple = 0u32;
        for (position, byte) in chunk.iter().enumerate() {
            let digit = if position >= 4 - padding { 0 } else { value(*byte)? };
            triple = (triple << 6) | digit;
        }
        let decoded = [(triple >> 16) as u8, (triple >> 8) as u8, triple as u8];
        out.extend_from_slice(&decoded[..3 - padding]);
    }
    Some(out)
}

impl SharedImportItem {
    pub const DEFAULT_FILENAME: &'static str = "message.txt";

    pub fn new(kind: SharedImportKind, data: Vec<u8>, filename: &str) -> Result<Self, SharedImportFailure> {
        if data.is_empty()
            || filename.is_empty()
            || filename == "."
            || filename == ".."
            || filename.contains(['/', '\\', '\0'])
        {
            return Err(SharedImportFailure::Invalid);
        }
        if kind == SharedImportKind::Text {
            let readable = std::str::from_utf8(&data).ok().filter(|t| !text::trimmed(t).is_empty());
            if readable.is_none() {
                return Err(SharedImportFailure::Invalid);
            }
        }
        Ok(SharedImportItem { kind, data, filename: filename.to_string() })
    }

    pub fn kind(&self) -> SharedImportKind {
        self.kind
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn filename(&self) -> &str {
        &self.filename
    }

    pub fn text(&self) -> Option<String> {
        if self.kind != SharedImportKind::Text {
            return None;
        }
        String::from_utf8(self.data.clone()).ok()
    }

    pub fn encoded(&self) -> Vec<u8> {
        let envelope =
            Envelope { version: 1, kind: self.kind, data: base64_encoded(&self.data), filename: self.filename.clone() };
        serde_json::to_vec(&envelope).unwrap_or_default()
    }

    pub fn decode(bytes: &[u8]) -> Result<SharedImportItem, SharedImportFailure> {
        let envelope: Envelope = serde_json::from_slice(bytes).map_err(|_| SharedImportFailure::Unreadable)?;
        if envelope.version > 1 {
            return Err(SharedImportFailure::NewerVersion);
        }
        if envelope.version != 1 {
            return Err(SharedImportFailure::Invalid);
        }
        let data = base64_decoded(&envelope.data).ok_or(SharedImportFailure::Unreadable)?;
        SharedImportItem::new(envelope.kind, data, &envelope.filename)
    }
}
