//! A UUID as the Swift core writes one: the canonical 36-character form in capitals (Swift's
//! `uuidString`), read back in either case — and only in that form, as `UUID(uuidString:)` reads.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Uuid(uuid::Uuid);

impl Uuid {
    pub const NIL: Uuid = Uuid(uuid::Uuid::nil());

    /// A new random identifier.
    pub fn new_v4() -> Self {
        Uuid(uuid::Uuid::new_v4())
    }

    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Uuid(uuid::Uuid::from_bytes(bytes))
    }

    pub fn as_bytes(&self) -> &[u8; 16] {
        self.0.as_bytes()
    }

    /// `UUID(uuidString:)`: 8-4-4-4-12 hexadecimal digits, either case; anything else is `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        if bytes.len() != 36 {
            return None;
        }
        for (index, byte) in bytes.iter().enumerate() {
            let dash = matches!(index, 8 | 13 | 18 | 23);
            if dash != (*byte == b'-') || (!dash && !byte.is_ascii_hexdigit()) {
                return None;
            }
        }
        uuid::Uuid::parse_str(text).ok().map(Uuid)
    }

    /// The canonical form in capitals, `uuidString`.
    pub fn uuid_string(&self) -> String {
        self.0.hyphenated().encode_upper(&mut uuid::Uuid::encode_buffer()).to_string()
    }
}

impl fmt::Display for Uuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.uuid_string())
    }
}

impl Serialize for Uuid {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.uuid_string())
    }
}

impl<'de> Deserialize<'de> for Uuid {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Uuid::parse(&text).ok_or_else(|| serde::de::Error::custom("invalid UUID"))
    }
}
