//! What may stand on the right of `key=` in a log line.
//!
//! There is no case for money, for a person, for a category, a place or a description — and
//! that is the whole point. The log may hold none of them, and a rule that lives only in a
//! reviewer's memory is a rule that is broken the first tired evening. Here it is the type: to
//! write an amount into the log somebody would have to add a case for it first.
//!
//! `Token` is the one case that carries words, and it takes only short ones of our own
//! vocabulary — `cbr`, `mirror`, `ok`. A note, a name or a category would fail its rule and be
//! written as `<not-a-token>` instead.

use core_kit::Uuid;
use core_kit::kit::character;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LogValue {
    Id(Uuid),
    Count(i64),
    Bytes(i64),
    Milliseconds(i64),
    /// A version of something: `1.0.0`, `macOS 26.0`, a schema number.
    Version(String),
    /// A short word of our own: a source, an outcome, a step name.
    Token(String),
    /// A source file of ours — `OhMyMoney/TransactionsRootView.swift`.
    File(String),
    /// The name of a type — above all the type of a caught error, which every logged error has
    /// to name. Made by `error` from the error's type, so only a name from code can reach it.
    TypeName(String),
    Flag(bool),
}

/// Every character of `text` is ASCII and passes `allowed`, and there are 1…`limit` of them.
fn shaped(text: &str, limit: usize, allowed: impl Fn(u8) -> bool) -> bool {
    let characters: Vec<&str> = text.graphemes(true).collect();
    if characters.is_empty() || characters.len() > limit {
        return false;
    }
    characters.iter().all(|c| character::ascii_value(c).is_some_and(&allowed))
}

impl LogValue {
    /// Up to this many characters: a word of ours is short and ASCII.
    pub const TOKEN_LIMIT: usize = 24;
    pub const FILE_LIMIT: usize = 64;
    /// A type name: an identifier, dotted when nested, with its generic arguments.
    pub const TYPE_NAME_LIMIT: usize = 64;
    /// A frame is longer than any word of ours: a symbol, mangled or not, runs to hundreds.
    pub const FRAME_LIMIT: usize = 512;

    /// The type of a caught error, by name — never its description. The module path is left
    /// out, as Swift's `String(describing: type(of:))` leaves it out.
    pub fn error<E: ?Sized>(_error: &E) -> LogValue {
        LogValue::TypeName(short_type_name(std::any::type_name::<E>()))
    }

    pub fn is_token(text: &str) -> bool {
        // Digits with a dot and nothing else read as an amount («12345.67»); a version goes
        // through `Version`. A bare integer such as an HTTP status stays a token.
        let looks_like_amount = text.contains('.') && text.bytes().all(|c| c.is_ascii_digit() || c == b'.');
        !looks_like_amount
            && shaped(text, Self::TOKEN_LIMIT, |c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_' | b'/'))
    }

    pub fn is_type_name(text: &str) -> bool {
        shaped(text, Self::TYPE_NAME_LIMIT, |c| {
            c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'<' | b'>' | b',')
        })
    }

    pub fn is_file(text: &str) -> bool {
        shaped(text, Self::FILE_LIMIT, |c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_' | b'/' | b'+'))
    }

    /// A version is a token with digits and dots, and may hold one space: `macOS 26.0`.
    pub fn is_version(text: &str) -> bool {
        shaped(text, Self::TOKEN_LIMIT, |c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b' '))
    }

    /// One frame of a call stack — a number, a module, an address, then the symbol:
    ///
    /// ```text
    /// 3   OhMyMoney.debug.dylib   0x0000000104c2f1a8 $s5OhMyMoney9AppLaunchO5start… + 1234
    /// ```
    ///
    /// Printable ASCII and no quote. A description of an error is not a frame: it may quote a
    /// statement, its arguments or a path, and the owner's note with them.
    pub fn is_frame(text: &str) -> bool {
        let characters: Vec<&str> = text.graphemes(true).collect();
        if characters.is_empty() || characters.len() > Self::FRAME_LIMIT {
            return false;
        }
        let printable = characters
            .iter()
            .all(|c| character::ascii_value(c).is_some_and(|code| (0x20..0x7F).contains(&code) && code != b'"'));
        if !printable {
            return false;
        }
        let fields = core_kit::kit::text::split_where(text, |c| c == " ", 3, true);
        if fields.len() != 4 || !fields[0].chars().all(|c| c.is_ascii_digit()) || !fields[2].starts_with("0x") {
            return false;
        }
        let address = &fields[2][2..];
        !address.is_empty() && address.chars().all(|c| c.is_ascii_hexdigit())
    }

    pub fn text(&self) -> String {
        match self {
            LogValue::Id(value) => value.uuid_string(),
            LogValue::Count(value) => value.to_string(),
            LogValue::Bytes(value) => format!("{value}b"),
            LogValue::Milliseconds(value) => format!("{value}ms"),
            LogValue::Version(value) => {
                if Self::is_version(value) {
                    value.clone()
                } else {
                    "<not-a-version>".into()
                }
            }
            LogValue::Token(value) => {
                if Self::is_token(value) {
                    value.clone()
                } else {
                    "<not-a-token>".into()
                }
            }
            LogValue::File(value) => {
                if Self::is_file(value) {
                    value.clone()
                } else {
                    "<not-a-file>".into()
                }
            }
            LogValue::TypeName(value) => {
                let joined = value.replace(", ", ",");
                if Self::is_type_name(&joined) { joined } else { "<not-a-type>".into() }
            }
            LogValue::Flag(value) => (if *value { "yes" } else { "no" }).into(),
        }
    }
}

/// `a::b::Thing<c::D, e::F>` → `Thing<D, F>`: every path inside the name is cut to its last
/// part.
fn short_type_name(full: &str) -> String {
    let mut out = String::new();
    let mut segment = String::new();
    let flush = |segment: &mut String, out: &mut String| {
        let last = segment.rsplit("::").next().unwrap_or_default().to_string();
        out.push_str(&last);
        segment.clear();
    };
    for c in full.chars() {
        if c.is_alphanumeric() || c == '_' || c == ':' {
            segment.push(c);
        } else {
            flush(&mut segment, &mut out);
            out.push(c);
        }
    }
    flush(&mut segment, &mut out);
    out
}

/// One `key=value` of a line. The key is written in code and is a token too.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LogPair {
    pub key: String,
    pub value: LogValue,
}

impl LogPair {
    pub fn new(key: &str, value: LogValue) -> Self {
        LogPair { key: key.to_string(), value }
    }

    pub fn text(&self) -> String {
        let key = if LogValue::is_token(&self.key) { self.key.as_str() } else { "<not-a-key>" };
        format!("{key}={}", self.value.text())
    }
}
