//! Text compared the way a Swift `String` compares: two texts are equal when they are
//! canonically equivalent («é» precomposed and «e» with its combining accent are one text), and
//! the order is the order of their scalars once composed (NFC). The texts themselves are kept as
//! they were written; only comparisons look through their form.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

use unicode_normalization::UnicodeNormalization;

/// The composed form of `text`: the text itself when it is ASCII, which is already composed.
pub fn composed(text: &str) -> Cow<'_, str> {
    if text.is_ascii() { Cow::Borrowed(text) } else { Cow::Owned(text.nfc().collect()) }
}

/// `==` of two Swift strings.
pub fn equal(left: &str, right: &str) -> bool {
    left == right || (!(left.is_ascii() && right.is_ascii()) && composed(left) == composed(right))
}

/// `<` of two Swift strings, as an ordering.
pub fn order(left: &str, right: &str) -> Ordering {
    if left.is_ascii() && right.is_ascii() {
        return left.cmp(right);
    }
    composed(left).as_bytes().cmp(composed(right).as_bytes())
}

/// Hashes `text` so that canonically equivalent texts hash alike.
pub fn hash<H: Hasher>(text: &str, state: &mut H) {
    composed(text).hash(state);
}

/// A string key that compares, orders and hashes as a Swift `String` does, keeping the text as
/// it came.
#[derive(Debug, Clone, Default)]
pub struct Text(pub String);

impl Text {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Text {
    fn from(text: &str) -> Self {
        Text(text.to_string())
    }
}

impl From<String> for Text {
    fn from(text: String) -> Self {
        Text(text)
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Self) -> bool {
        equal(&self.0, &other.0)
    }
}

impl Eq for Text {}

impl PartialOrd for Text {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Text {
    fn cmp(&self, other: &Self) -> Ordering {
        order(&self.0, &other.0)
    }
}

impl Hash for Text {
    fn hash<H: Hasher>(&self, state: &mut H) {
        hash(&self.0, state);
    }
}

/// `hasPrefix` of a Swift string: the first characters of `text` are, one by one, the characters
/// of `prefix` — so a prefix whose last letter carries an accent in `text` is not one.
pub fn has_prefix(text: &str, prefix: &str) -> bool {
    use unicode_segmentation::UnicodeSegmentation;
    let wanted: Vec<&str> = prefix.graphemes(true).collect();
    let mut found = text.graphemes(true);
    wanted.iter().all(|character| found.next().is_some_and(|other| equal(character, other)))
}
