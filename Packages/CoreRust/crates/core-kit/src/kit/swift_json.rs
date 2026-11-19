//! JSON as Swift's `JSONEncoder` with `.sortedKeys` writes it, for the settings the core keeps as
//! one text: keys sorted at every depth, no spaces, a slash escaped as `\/`. A missing optional
//! is left out, as Swift's synthesized `Codable` leaves it out.

use serde::Serialize;
use serde::de::DeserializeOwned;

/// The value as sorted, compact JSON with Swift's escaping; `None` when it cannot be written.
pub fn sorted_text<T: Serialize>(value: &T) -> Option<String> {
    // Through a `Value`: its maps are ordered by key, which is the order `.sortedKeys` gives
    // (keys are compared by their characters, and UTF-8 bytes order the same way).
    let tree = serde_json::to_value(value).ok()?;
    let text = serde_json::to_string(&tree).ok()?;
    // A slash only ever stands inside a string in JSON, so every one of them is escaped.
    Some(text.replace('/', "\\/"))
}

/// A value read back from such text; `None` for text that does not hold one.
pub fn read<T: DeserializeOwned>(text: &str) -> Option<T> {
    serde_json::from_str(text).ok()
}
