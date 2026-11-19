//! A small backtracking regular expression engine with the syntax and meaning of ICU, the engine
//! behind `NSRegularExpression`, for every pattern the core keeps or writes: the statement
//! profiles, the bank message formats (built in and the owner's own), the printed receipt and the
//! product page. Matching is leftmost-first with backtracking, as ICU matches.
//!
//! What is understood: literals and escapes (`\t \n \r \f \e \a \uhhhh \Uhhhhhhhh \x{h…} \xhh`
//! and escaped punctuation), `.`, `^`, `$`, `\b`, `\B`, `\A`, `\z`, `\Z`, classes `[…]` with
//! ranges, negation and nested escapes, `\d \D \s \S \w \W`, `\p{…}`/`\P{…}` for
//! `L Lu Ll Lt Lm Lo N Nd Z Zs P S M`, groups `(…)`, `(?:…)`, named groups `(?<name>…)`,
//! look-ahead `(?=…)`/`(?!…)`, look-behind `(?<=…)`/`(?<!…)`, the inline flags `i`, `s`, `m`
//! and `x` as `(?ismx-ismx)` and `(?ismx-ismx:…)`, alternation and the quantifiers
//! `* + ? {n} {n,} {n,m}` with their lazy forms. A pattern outside this is refused as invalid,
//! as a pattern ICU cannot read is.
//!
//! ICU's meanings kept (checked against `NSRegularExpression` by the `CoreCSV/regex` vector topic):
//! `\s` is the White_Space property (it takes `\v` and U+0085 too), `\d` is any decimal digit
//! (`\p{Nd}`), `.` does not match a line terminator unless `s` is on, `$` matches at the end and
//! before a line terminator that ends the text (and before every one with `m`), and a
//! case-insensitive class also matches the other case of a character.
//!
//! Character categories come from the properties the standard library knows, less the characters
//! that carry a case without being letters of that category (Roman numerals, circled letters,
//! modifier letters): `\p{Lu}`, `\p{Ll}` and `\p{L}` agree with the general categories for every
//! letter of Latin, Cyrillic and Greek. A case-insensitive match compares characters one by one with
//! simple case folding; ICU's full folding also matches `ss` with `ß`, this engine does not.
//!
//! Positions are counted in Unicode scalars; matches come back as byte ranges of the text. A
//! match that backtracks deeper than `DEPTH_LIMIT` fails, as ICU gives up when its backtrack stack
//! is full, and a long text is matched on a thread of its own with a deep stack.
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::cell::Cell;
use std::fmt;
use std::ops::Range;

/// A pattern that does not compile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub message: String,
    pub position: usize,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at {}", self.message, self.position)
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Category {
    Letter,
    Upper,
    Lower,
    Title,
    Modifier,
    OtherLetter,
    Number,
    Digit,
    Separator,
    SpaceSeparator,
    Punctuation,
    Symbol,
    Mark,
    Space,
    Word,
    Any,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Item {
    Char(char),
    Range(char, char),
    Category(Category, bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Class {
    items: Vec<Item>,
    negated: bool,
    insensitive: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Node {
    Empty,
    Char(char, bool),
    /// `.`; `true` with the `s` flag: it takes line terminators too.
    Any(bool),
    Class(Class),
    /// `^`; `true` with the `m` flag: after every line terminator too.
    Start(bool),
    /// `$`; `true` with the `m` flag: before every line terminator too.
    End(bool),
    TextStart,
    TextEnd,
    TextEndBeforeTerminator,
    WordBoundary(bool),
    Seq(Vec<Node>),
    Alt(Vec<Node>),
    Group(Option<usize>, Box<Node>),
    Repeat {
        node: Box<Node>,
        min: usize,
        max: Option<usize>,
        greedy: bool,
    },
    Look {
        node: Box<Node>,
        ahead: bool,
        negate: bool,
    },
}

/// The inline flags in force at a point of the pattern.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Flags {
    insensitive: bool,
    dot_all: bool,
    multiline: bool,
    extended: bool,
}

/// A compiled expression.
#[derive(Debug, Clone)]
pub struct Regex {
    root: Node,
    groups: usize,
    names: Vec<(String, usize)>,
}

/// One match: the byte range of the whole match and of every group, `None` for a group that took
/// no part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub groups: Vec<Option<Range<usize>>>,
}

impl Match {
    /// How many ranges the match has: the whole and every group (`numberOfRanges`).
    pub fn len(&self) -> usize {
        self.groups.len()
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// The byte range of the whole match.
    pub fn range(&self) -> Range<usize> {
        self.groups.first().cloned().flatten().unwrap_or(0..0)
    }

    /// The text of range `index` (0 — the whole match) in `text`, the text matched; `None` when
    /// that group took no part.
    pub fn group<'t>(&self, index: usize, text: &'t str) -> Option<&'t str> {
        let range = self.groups.get(index)?.clone()?;
        text.get(range)
    }
}

/// How deep the backtracking may go before a match gives up.
const DEPTH_LIMIT: usize = 200_000;

/// Texts longer than this are matched on a thread of their own with a deep stack: every
/// repetition of a group backtracks through a frame, and a long text would not fit the stack of
/// the calling thread.
const INLINE_CHARS: usize = 256;

const DEEP_STACK: usize = 1 << 30;

fn on_deep_stack<T: Send>(long: bool, work: impl FnOnce() -> T + Send) -> Option<T> {
    if !long {
        return Some(work());
    }
    std::thread::scope(|scope| {
        let handle = std::thread::Builder::new().stack_size(DEEP_STACK).spawn_scoped(scope, work).ok()?;
        handle.join().ok()
    })
}

impl Regex {
    /// Compiles `pattern`; `case_insensitive` is the `.caseInsensitive` option.
    pub fn new(pattern: &str, case_insensitive: bool) -> Result<Regex, Error> {
        let mut parser = Parser { chars: pattern.chars().collect(), position: 0, groups: 0, names: Vec::new() };
        let root = parser.alternation(Flags { insensitive: case_insensitive, ..Flags::default() })?;
        if parser.position < parser.chars.len() {
            return Err(parser.error("unmatched )"));
        }
        Ok(Regex { root, groups: parser.groups, names: parser.names })
    }

    /// A pattern written into the core itself: one that does not compile (a mistake a test
    /// catches) matches nothing instead of stopping the app.
    pub fn known(pattern: &str) -> Regex {
        Self::new(pattern, false).unwrap_or(Regex {
            root: Node::Class(Class { items: Vec::new(), negated: false, insensitive: false }),
            groups: 0,
            names: Vec::new(),
        })
    }

    /// The number of capturing groups, the whole match not counted.
    pub fn group_count(&self) -> usize {
        self.groups
    }

    /// The number of the group called `name`.
    pub fn group_index(&self, name: &str) -> Option<usize> {
        self.names.iter().find(|(n, _)| n == name).map(|(_, i)| *i)
    }

    fn match_at(&self, chars: &[char], start: usize) -> Option<Caps> {
        let matcher = Matcher { text: chars, depth: Cell::new(0) };
        let mut caps = vec![None; self.groups + 1];
        let mut end_at = None;
        // On success the continuation chain leaves the captures of the matching path in place.
        let found = matcher.node(&self.root, start, &mut caps, &mut |end, _| {
            end_at = Some(end);
            true
        });
        if found && let Some(end) = end_at {
            caps[0] = Some((start, end));
            return Some(caps);
        }
        None
    }

    fn scalars(text: &str) -> (Vec<char>, Vec<usize>) {
        let chars: Vec<char> = text.chars().collect();
        let mut offsets: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        offsets.push(text.len());
        (chars, offsets)
    }

    fn to_bytes(offsets: &[usize], caps: Caps) -> Match {
        Match { groups: caps.into_iter().map(|c| c.map(|(s, e)| offsets[s]..offsets[e])).collect() }
    }

    /// The first (leftmost) match in `text`.
    pub fn first_match(&self, text: &str) -> Option<Match> {
        let (chars, offsets) = Self::scalars(text);
        let found = on_deep_stack(chars.len() > INLINE_CHARS, || {
            (0..=chars.len()).find_map(|start| self.match_at(&chars, start))
        })??;
        Some(Self::to_bytes(&offsets, found))
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.first_match(text).is_some()
    }

    /// Every match, left to right, none overlapping; an empty match moves one scalar on.
    pub fn matches(&self, text: &str) -> Vec<Match> {
        let (chars, offsets) = Self::scalars(text);
        let all = on_deep_stack(chars.len() > INLINE_CHARS, || {
            let mut found = Vec::new();
            let mut start = 0;
            while start <= chars.len() {
                match self.match_at(&chars, start) {
                    Some(caps) => {
                        let to = caps[0].map_or(start, |c| c.1);
                        start = if to > start { to } else { start + 1 };
                        found.push(caps);
                    }
                    None => start += 1,
                }
            }
            found
        })
        .unwrap_or_default();
        all.into_iter().map(|c| Self::to_bytes(&offsets, c)).collect()
    }

    /// The text with every match replaced by `with` (taken as it is: no `$1`).
    pub fn replace_all(&self, text: &str, with: &str) -> String {
        let mut result = String::with_capacity(text.len());
        let mut last = 0;
        for found in self.matches(text) {
            let range = found.range();
            result.push_str(&text[last..range.start]);
            result.push_str(with);
            last = range.end;
        }
        result.push_str(&text[last..]);
        result
    }

    /// `NSRegularExpression.escapedPattern(for:)`: every character with a meaning in a pattern
    /// behind a backslash.
    pub fn escaped(text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        for c in text.chars() {
            if "\\*?+[(){}^$|./".contains(c) {
                result.push('\\');
            }
            result.push(c);
        }
        result
    }
}

struct Parser {
    chars: Vec<char>,
    position: usize,
    groups: usize,
    names: Vec<(String, usize)>,
}

impl Parser {
    fn error(&self, message: &str) -> Error {
        Error { message: message.to_string(), position: self.position }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.position).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    /// With the `x` flag, white space and `#` comments to the end of the line are no part of the
    /// pattern (outside classes).
    fn skip_extended(&mut self, flags: Flags) {
        if !flags.extended {
            return;
        }
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => self.position += 1,
                Some('#') => {
                    while let Some(c) = self.peek() {
                        self.position += 1;
                        if c == '\n' {
                            break;
                        }
                    }
                }
                _ => return,
            }
        }
    }

    fn alternation(&mut self, flags: Flags) -> Result<Node, Error> {
        let mut flags = flags;
        let mut branches = vec![self.sequence(&mut flags)?];
        while self.eat('|') {
            branches.push(self.sequence(&mut flags)?);
        }
        Ok(if branches.len() == 1 { branches.remove(0) } else { Node::Alt(branches) })
    }

    /// A run of quantified atoms up to `|` or `)`. An inline `(?i)` changes the flag for the rest
    /// of the enclosing group, the branches after a `|` included.
    fn sequence(&mut self, flags: &mut Flags) -> Result<Node, Error> {
        let mut items = Vec::new();
        loop {
            self.skip_extended(*flags);
            match self.peek() {
                None | Some('|') | Some(')') => break,
                _ => {}
            }
            if let Some(atom) = self.atom(flags)? {
                self.skip_extended(*flags);
                let quantified = self.quantifier(atom)?;
                items.push(quantified);
            }
        }
        Ok(match items.len() {
            0 => Node::Empty,
            1 => items.remove(0),
            _ => Node::Seq(items),
        })
    }
    fn quantifier(&mut self, atom: Node) -> Result<Node, Error> {
        let (min, max) = match self.peek() {
            Some('*') => {
                self.position += 1;
                (0, None)
            }
            Some('+') => {
                self.position += 1;
                (1, None)
            }
            Some('?') => {
                self.position += 1;
                (0, Some(1))
            }
            Some('{') => match self.counted()? {
                Some(bounds) => bounds,
                None => return Ok(atom),
            },
            _ => return Ok(atom),
        };
        if matches!(atom, Node::Start(_) | Node::End(_) | Node::Empty) {
            return Err(self.error("nothing to repeat"));
        }
        let greedy = !self.eat('?');
        // A possessive `+` is read as greedy: no pattern of the core relies on the difference.
        if greedy {
            self.eat('+');
        }
        Ok(Node::Repeat { node: Box::new(atom), min, max, greedy })
    }

    /// `{n}`, `{n,}`, `{n,m}`; `None` (and nothing consumed) when the brace is no quantifier.
    fn counted(&mut self) -> Result<Option<(usize, Option<usize>)>, Error> {
        let start = self.position;
        self.position += 1;
        let number = |p: &mut Parser| -> Option<usize> {
            let from = p.position;
            while p.peek().is_some_and(|c| c.is_ascii_digit()) {
                p.position += 1;
            }
            if p.position == from { None } else { p.chars[from..p.position].iter().collect::<String>().parse().ok() }
        };
        let Some(min) = number(self) else {
            self.position = start;
            return Err(self.error("bad quantifier"));
        };
        let max = if self.eat(',') { number(self) } else { Some(min) };
        if !self.eat('}') {
            self.position = start;
            return Err(self.error("bad quantifier"));
        }
        if let Some(max) = max
            && max < min
        {
            return Err(self.error("bad quantifier range"));
        }
        Ok(Some((min, max)))
    }

    fn atom(&mut self, flags: &mut Flags) -> Result<Option<Node>, Error> {
        let Some(c) = self.peek() else { return Ok(None) };
        self.position += 1;
        let insensitive = flags.insensitive;
        Ok(Some(match c {
            '.' => Node::Any(flags.dot_all),
            '^' => Node::Start(flags.multiline),
            '$' => Node::End(flags.multiline),
            '[' => Node::Class(self.class(insensitive)?),
            '(' => return self.group(flags),
            '\\' => self.escape(insensitive)?,
            '*' | '+' | '?' => return Err(self.error("nothing to repeat")),
            other => Node::Char(other, insensitive),
        }))
    }

    fn group(&mut self, flags: &mut Flags) -> Result<Option<Node>, Error> {
        if self.eat('?') {
            match self.peek() {
                Some(':') => {
                    self.position += 1;
                    let inner = self.alternation(*flags)?;
                    self.close()?;
                    return Ok(Some(Node::Group(None, Box::new(inner))));
                }
                Some('=') | Some('!') => {
                    let negate = self.peek() == Some('!');
                    self.position += 1;
                    let inner = self.alternation(*flags)?;
                    self.close()?;
                    return Ok(Some(Node::Look { node: Box::new(inner), ahead: true, negate }));
                }
                Some('<') if matches!(self.chars.get(self.position + 1), Some('=') | Some('!')) => {
                    let negate = self.chars.get(self.position + 1) == Some(&'!');
                    self.position += 2;
                    let inner = self.alternation(*flags)?;
                    self.close()?;
                    return Ok(Some(Node::Look { node: Box::new(inner), ahead: false, negate }));
                }
                Some('<') => {
                    self.position += 1;
                    let from = self.position;
                    while self.peek().is_some_and(|c| c != '>') {
                        self.position += 1;
                    }
                    let name: String = self.chars[from..self.position].iter().collect();
                    if !self.eat('>') {
                        return Err(self.error("bad group name"));
                    }
                    self.groups += 1;
                    let index = self.groups;
                    self.names.push((name, index));
                    let inner = self.alternation(*flags)?;
                    self.close()?;
                    return Ok(Some(Node::Group(Some(index), Box::new(inner))));
                }
                _ => {}
            }
            // Flags: `(?ismx-ismx)` for the rest of the group, `(?ismx-ismx:…)` for a group of
            // their own; any other letter (`w`, …) is refused.
            let mut on = true;
            let mut changed = *flags;
            loop {
                match self.peek() {
                    Some('-') => on = false,
                    Some('i') => changed.insensitive = on,
                    Some('s') => changed.dot_all = on,
                    Some('m') => changed.multiline = on,
                    Some('x') => changed.extended = on,
                    Some(')') => {
                        self.position += 1;
                        *flags = changed;
                        return Ok(None);
                    }
                    Some(':') => {
                        self.position += 1;
                        let inner = self.alternation(changed)?;
                        self.close()?;
                        return Ok(Some(Node::Group(None, Box::new(inner))));
                    }
                    _ => return Err(self.error("unsupported group")),
                }
                self.position += 1;
            }
        }
        self.groups += 1;
        let index = self.groups;
        let inner = self.alternation(*flags)?;
        self.close()?;
        Ok(Some(Node::Group(Some(index), Box::new(inner))))
    }

    fn close(&mut self) -> Result<(), Error> {
        if self.eat(')') { Ok(()) } else { Err(self.error("missing )")) }
    }

    fn hex(&mut self, digits: usize) -> Result<char, Error> {
        let text: String = self.chars.get(self.position..self.position + digits).unwrap_or(&[]).iter().collect();
        if text.chars().count() != digits || !text.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(self.error("bad hex escape"));
        }
        self.position += digits;
        u32::from_str_radix(&text, 16).ok().and_then(char::from_u32).ok_or_else(|| self.error("bad code point"))
    }

    /// The character of a `\` escape that stands for one character, or a set of them.
    fn escaped(&mut self) -> Result<Escape, Error> {
        let Some(c) = self.peek() else { return Err(self.error("trailing backslash")) };
        self.position += 1;
        Ok(match c {
            't' => Escape::Char('\t'),
            'n' => Escape::Char('\n'),
            'r' => Escape::Char('\r'),
            'f' => Escape::Char('\u{0C}'),
            'a' => Escape::Char('\u{07}'),
            'e' => Escape::Char('\u{1B}'),
            'u' => Escape::Char(self.hex(4)?),
            'U' => Escape::Char(self.hex(8)?),
            'x' => {
                if self.eat('{') {
                    let from = self.position;
                    while self.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
                        self.position += 1;
                    }
                    let text: String = self.chars[from..self.position].iter().collect();
                    if !self.eat('}') {
                        return Err(self.error("bad hex escape"));
                    }
                    Escape::Char(
                        u32::from_str_radix(&text, 16)
                            .ok()
                            .and_then(char::from_u32)
                            .ok_or_else(|| self.error("bad code point"))?,
                    )
                } else {
                    Escape::Char(self.hex(2)?)
                }
            }
            'd' => Escape::Set(Category::Digit, false),
            'D' => Escape::Set(Category::Digit, true),
            's' => Escape::Set(Category::Space, false),
            'S' => Escape::Set(Category::Space, true),
            'w' => Escape::Set(Category::Word, false),
            'W' => Escape::Set(Category::Word, true),
            'p' | 'P' => {
                let negated = c == 'P';
                let name: String = if self.eat('{') {
                    let from = self.position;
                    while self.peek().is_some_and(|c| c != '}') {
                        self.position += 1;
                    }
                    let name = self.chars[from..self.position].iter().collect();
                    if !self.eat('}') {
                        return Err(self.error("bad property"));
                    }
                    name
                } else {
                    let Some(letter) = self.peek() else { return Err(self.error("bad property")) };
                    self.position += 1;
                    letter.to_string()
                };
                let category = match name.as_str() {
                    "L" | "Letter" => Category::Letter,
                    "Lu" | "Uppercase_Letter" => Category::Upper,
                    "Ll" | "Lowercase_Letter" => Category::Lower,
                    "Lt" | "Titlecase_Letter" => Category::Title,
                    "Lm" | "Modifier_Letter" => Category::Modifier,
                    "Lo" | "Other_Letter" => Category::OtherLetter,
                    "N" | "Number" => Category::Number,
                    "Nd" | "Decimal_Number" => Category::Digit,
                    "Z" | "Separator" => Category::Separator,
                    "Zs" | "Space_Separator" => Category::SpaceSeparator,
                    "P" | "Punctuation" => Category::Punctuation,
                    "S" | "Symbol" => Category::Symbol,
                    "M" | "Mark" => Category::Mark,
                    "Any" => Category::Any,
                    _ => return Err(self.error("unknown property")),
                };
                Escape::Set(category, negated)
            }
            c if c.is_ascii_alphanumeric() => return Err(self.error("unknown escape")),
            other => Escape::Char(other),
        })
    }

    fn escape(&mut self, insensitive: bool) -> Result<Node, Error> {
        match self.peek() {
            Some('b') => {
                self.position += 1;
                return Ok(Node::WordBoundary(true));
            }
            Some('B') => {
                self.position += 1;
                return Ok(Node::WordBoundary(false));
            }
            Some('A') => {
                self.position += 1;
                return Ok(Node::TextStart);
            }
            Some('z') => {
                self.position += 1;
                return Ok(Node::TextEnd);
            }
            Some('Z') => {
                self.position += 1;
                return Ok(Node::TextEndBeforeTerminator);
            }
            _ => {}
        }
        Ok(match self.escaped()? {
            Escape::Char(c) => Node::Char(c, insensitive),
            Escape::Set(category, negated) => {
                Node::Class(Class { items: vec![Item::Category(category, false)], negated, insensitive })
            }
        })
    }

    fn class(&mut self, insensitive: bool) -> Result<Class, Error> {
        let negated = self.eat('^');
        let mut items = Vec::new();
        let mut first = true;
        loop {
            let Some(c) = self.peek() else { return Err(self.error("missing ]")) };
            if c == ']' && !first {
                self.position += 1;
                break;
            }
            first = false;
            self.position += 1;
            let low = match c {
                '\\' => match self.escaped()? {
                    Escape::Char(c) => c,
                    Escape::Set(category, negated) => {
                        items.push(Item::Category(category, negated));
                        continue;
                    }
                },
                '[' => {
                    let nested = self.class(insensitive)?;
                    if nested.negated {
                        return Err(self.error("negated nested class"));
                    }
                    items.extend(nested.items);
                    continue;
                }
                other => other,
            };
            if self.peek() == Some('-') && self.chars.get(self.position + 1).is_some_and(|n| *n != ']') {
                self.position += 1;
                let Some(high) = self.peek() else { return Err(self.error("missing ]")) };
                self.position += 1;
                let high = if high == '\\' {
                    match self.escaped()? {
                        Escape::Char(c) => c,
                        Escape::Set(..) => return Err(self.error("bad range")),
                    }
                } else {
                    high
                };
                if high < low {
                    return Err(self.error("bad range"));
                }
                items.push(Item::Range(low, high));
            } else {
                items.push(Item::Char(low));
            }
        }
        Ok(Class { items, negated, insensitive })
    }
}

enum Escape {
    Char(char),
    Set(Category, bool),
}

fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

fn is_separator(c: char) -> bool {
    c == '\u{2028}' || c == '\u{2029}' || is_space_separator(c)
}

fn is_space_separator(c: char) -> bool {
    matches!(c, ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}')
}

fn is_mark(c: char) -> bool {
    // The combining marks of the scripts the core reads, and the general combining blocks.
    matches!(c as u32,
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x0610..=0x061A | 0x064B..=0x065F
        | 0x0900..=0x0903 | 0x093A..=0x094F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF
        | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F)
}

/// Characters with the Uppercase property that are no `Lu`: Roman numerals and circled and
/// squared letters.
fn is_other_uppercase(c: char) -> bool {
    matches!(c as u32, 0x2160..=0x216F | 0x24B6..=0x24CF | 0x1F130..=0x1F149 | 0x1F150..=0x1F169 | 0x1F170..=0x1F189)
}

/// Characters with the Lowercase property that are no `Ll`: ordinal indicators, modifier and
/// subscript letters, Roman numerals, circled letters.
fn is_other_lowercase(c: char) -> bool {
    matches!(c as u32,
        0x00AA | 0x00BA | 0x02B0..=0x02B8 | 0x02C0..=0x02C1 | 0x02E0..=0x02E4 | 0x0345 | 0x037A
        | 0x10FC | 0x1D2C..=0x1D6A | 0x1D78 | 0x1D9B..=0x1DBF | 0x2071 | 0x207F | 0x2090..=0x209C
        | 0x2170..=0x217F | 0x24D0..=0x24E9 | 0x2C7C..=0x2C7D | 0xA69C..=0xA69D | 0xA770
        | 0xA7F2..=0xA7F4 | 0xA7F8..=0xA7F9 | 0xAB5C..=0xAB5F | 0xAB69)
}

fn category_contains(category: Category, c: char) -> bool {
    match category {
        Category::Letter => c.is_alphabetic() && !is_mark(c) && !c.is_numeric(),
        Category::Upper => c.is_uppercase() && !is_other_uppercase(c),
        Category::Lower => c.is_lowercase() && !is_other_lowercase(c),
        Category::Title => matches!(c, 'ǅ' | 'ǈ' | 'ǋ' | 'ǲ'),
        Category::Modifier => matches!(c as u32, 0x02B0..=0x02C1 | 0x02C6..=0x02D1 | 0x02E0..=0x02E4),
        Category::OtherLetter => c.is_alphabetic() && !c.is_uppercase() && !c.is_lowercase() && !is_mark(c),
        Category::Number => c.is_numeric(),
        Category::Digit => c.is_ascii_digit() || (c.is_numeric() && is_decimal_digit(c)),
        Category::Separator => is_separator(c),
        Category::SpaceSeparator => is_space_separator(c),
        Category::Punctuation => c.is_ascii_punctuation() && !"$+<=>^`|~".contains(c) || is_general_punctuation(c),
        Category::Symbol => {
            "$+<=>^`|~".contains(c) || matches!(c as u32, 0x20A0..=0x20CF | 0x2100..=0x214F | 0x2190..=0x23FF)
        }
        Category::Mark => is_mark(c),
        Category::Space => c.is_whitespace(),
        Category::Word => c.is_alphanumeric() || is_mark(c) || c == '_' || c == '\u{200C}' || c == '\u{200D}',
        Category::Any => true,
    }
}

fn is_general_punctuation(c: char) -> bool {
    matches!(c as u32, 0x2010..=0x2027 | 0x2030..=0x205E | 0x00A1 | 0x00A7 | 0x00AB | 0x00B6 | 0x00B7 | 0x00BB | 0x00BF)
}

/// Decimal digits beyond ASCII: the zero of each block of ten consecutive digits.
fn is_decimal_digit(c: char) -> bool {
    const ZEROS: &[u32] = &[
        0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6, 0x0D66, 0x0DE6, 0x0E50,
        0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50,
        0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10, 0x104A0, 0x11066, 0x1D7CE, 0x1D7D8, 0x1D7E2,
        0x1D7EC, 0x1D7F6, 0x1E950,
    ];
    let value = c as u32;
    ZEROS.iter().any(|zero| (*zero..zero + 10).contains(&value))
}

/// Simple case folding: the one-character lower case of the one-character upper case.
fn fold(c: char) -> char {
    let mut upper = c.to_uppercase();
    let up = match (upper.next(), upper.next()) {
        (Some(u), None) => u,
        _ => c,
    };
    let mut lower = up.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

/// The characters a case-insensitive comparison treats as `c`.
fn case_variants(c: char) -> [char; 3] {
    let single = |mut it: std::iter::Peekable<std::vec::IntoIter<char>>| -> char {
        match (it.next(), it.peek()) {
            (Some(x), None) => x,
            _ => c,
        }
    };
    let lower = single(c.to_lowercase().collect::<Vec<_>>().into_iter().peekable());
    let upper = single(c.to_uppercase().collect::<Vec<_>>().into_iter().peekable());
    [c, lower, upper]
}

impl Class {
    fn contains_exactly(&self, c: char) -> bool {
        self.items.iter().any(|item| match item {
            Item::Char(x) => *x == c,
            Item::Range(low, high) => (*low..=*high).contains(&c),
            Item::Category(category, negated) => category_contains(*category, c) != *negated,
        })
    }

    fn matches(&self, c: char) -> bool {
        let inside = if self.insensitive {
            case_variants(c).iter().any(|v| self.contains_exactly(*v)) || self.contains_exactly(fold(c))
        } else {
            self.contains_exactly(c)
        };
        inside != self.negated
    }
}

type Caps = Vec<Option<(usize, usize)>>;

struct Matcher<'t> {
    text: &'t [char],
    /// How deep the backtracking goes now.
    depth: Cell<usize>,
}

impl Matcher<'_> {
    fn is_word(&self, at: usize) -> bool {
        self.text.get(at).is_some_and(|c| category_contains(Category::Word, *c))
    }

    /// Where `$` may match: the end, or before a line terminator that ends the text (`\r\n` too).
    fn at_end(&self, pos: usize) -> bool {
        let len = self.text.len();
        if pos == len {
            return true;
        }
        if pos + 1 == len && is_line_terminator(self.text[pos]) {
            return true;
        }
        pos + 2 == len && self.text[pos] == '\r' && self.text[pos + 1] == '\n'
    }

    /// One character matched by a node that consumes exactly one, if the node is one.
    fn single(&self, node: &Node, pos: usize) -> Option<bool> {
        let c = self.text.get(pos).copied();
        Some(match node {
            Node::Char(x, insensitive) => c.is_some_and(|c| c == *x || (*insensitive && fold(c) == fold(*x))),
            Node::Any(dot_all) => c.is_some_and(|c| *dot_all || !is_line_terminator(c)),
            Node::Class(class) => c.is_some_and(|c| class.matches(c)),
            _ => return None,
        })
    }

    fn node(&self, node: &Node, pos: usize, caps: &mut Caps, k: &mut dyn FnMut(usize, &mut Caps) -> bool) -> bool {
        let depth = self.depth.get();
        if depth >= DEPTH_LIMIT {
            return false;
        }
        self.depth.set(depth + 1);
        let found = self.node_at(node, pos, caps, k);
        self.depth.set(depth);
        found
    }

    fn node_at(&self, node: &Node, pos: usize, caps: &mut Caps, k: &mut dyn FnMut(usize, &mut Caps) -> bool) -> bool {
        if let Some(matched) = self.single(node, pos) {
            return matched && k(pos + 1, caps);
        }
        match node {
            Node::Empty => k(pos, caps),
            Node::Start(multiline) => {
                let at = pos == 0 || (*multiline && is_line_terminator(self.text[pos - 1]));
                at && k(pos, caps)
            }
            Node::TextStart => pos == 0 && k(pos, caps),
            Node::End(multiline) => {
                let at =
                    self.at_end(pos) || (*multiline && pos < self.text.len() && is_line_terminator(self.text[pos]));
                at && k(pos, caps)
            }
            Node::TextEndBeforeTerminator => self.at_end(pos) && k(pos, caps),
            Node::TextEnd => pos == self.text.len() && k(pos, caps),
            Node::WordBoundary(wanted) => {
                let boundary = (pos > 0 && self.is_word(pos - 1)) != self.is_word(pos);
                boundary == *wanted && k(pos, caps)
            }
            Node::Seq(items) => self.seq(items, pos, caps, k),
            Node::Alt(branches) => {
                for branch in branches {
                    let saved = caps.clone();
                    if self.node(branch, pos, caps, k) {
                        return true;
                    }
                    *caps = saved;
                }
                false
            }
            Node::Group(index, inner) => match index {
                None => self.node(inner, pos, caps, k),
                Some(index) => {
                    let index = *index;
                    self.node(inner, pos, caps, &mut |end, caps: &mut Caps| {
                        let previous = caps[index];
                        caps[index] = Some((pos, end));
                        if k(end, caps) {
                            return true;
                        }
                        caps[index] = previous;
                        false
                    })
                }
            },
            Node::Look { node: inner, ahead, negate } => {
                let mut trial = caps.clone();
                let matched = if *ahead {
                    self.node(inner, pos, &mut trial, &mut |_, _| true)
                } else {
                    // Behind: some start before here from which the body ends exactly here.
                    (0..=pos).rev().any(|start| self.node(inner, start, &mut trial, &mut |end, _| end == pos))
                };
                if *negate {
                    !matched && k(pos, caps)
                } else if matched {
                    // A positive look keeps what its groups took.
                    let saved = std::mem::replace(caps, trial);
                    if k(pos, caps) {
                        return true;
                    }
                    *caps = saved;
                    false
                } else {
                    false
                }
            }
            Node::Repeat { node: inner, min, max, greedy } => {
                if self.single(inner, pos).is_some() {
                    self.repeat_single(inner, *min, *max, *greedy, pos, caps, k)
                } else {
                    self.repeat(inner, *min, *max, *greedy, 0, pos, caps, k)
                }
            }
            Node::Char(..) | Node::Any(_) | Node::Class(_) => false,
        }
    }

    fn seq(&self, items: &[Node], pos: usize, caps: &mut Caps, k: &mut dyn FnMut(usize, &mut Caps) -> bool) -> bool {
        match items.split_first() {
            None => k(pos, caps),
            Some((first, rest)) => {
                self.node(first, pos, caps, &mut |next, caps: &mut Caps| self.seq(rest, next, caps, k))
            }
        }
    }

    /// A repeated single character: count how far it reaches, then give back one at a time
    /// (greedy) or take one at a time (lazy), without recursion.
    #[allow(clippy::too_many_arguments)]
    fn repeat_single(
        &self,
        inner: &Node,
        min: usize,
        max: Option<usize>,
        greedy: bool,
        pos: usize,
        caps: &mut Caps,
        k: &mut dyn FnMut(usize, &mut Caps) -> bool,
    ) -> bool {
        let limit = max.unwrap_or(usize::MAX);
        let mut reach = 0;
        while reach < limit && self.single(inner, pos + reach) == Some(true) {
            reach += 1;
        }
        if reach < min {
            return false;
        }
        if greedy {
            let mut count = reach;
            loop {
                if k(pos + count, caps) {
                    return true;
                }
                if count == min {
                    return false;
                }
                count -= 1;
            }
        } else {
            for count in min..=reach {
                if k(pos + count, caps) {
                    return true;
                }
            }
            false
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn repeat(
        &self,
        inner: &Node,
        min: usize,
        max: Option<usize>,
        greedy: bool,
        count: usize,
        pos: usize,
        caps: &mut Caps,
        k: &mut dyn FnMut(usize, &mut Caps) -> bool,
    ) -> bool {
        let can_more = max.is_none_or(|max| count < max);
        let more = |caps: &mut Caps, k: &mut dyn FnMut(usize, &mut Caps) -> bool| -> bool {
            can_more
                && self.node(inner, pos, caps, &mut |end, caps: &mut Caps| {
                    // An iteration that matched nothing ends the loop: it would repeat forever.
                    // An iteration that matched nothing is taken once and ends the loop, as ICU
                    // does (it keeps the empty capture): repeating it would never end.
                    if end == pos {
                        return k(end, caps);
                    }
                    self.repeat(inner, min, max, greedy, count + 1, end, caps, k)
                })
        };
        if greedy {
            let saved = caps.clone();
            if more(caps, k) {
                return true;
            }
            *caps = saved;
            count >= min && k(pos, caps)
        } else {
            if count >= min && k(pos, caps) {
                return true;
            }
            more(caps, k)
        }
    }
}
