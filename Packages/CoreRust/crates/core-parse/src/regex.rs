//! A small backtracking regular expression engine for the patterns this core reads: the bank
//! message formats (built in and the owner's own), the printed receipt and the product page.
//! It follows ICU's syntax, which is what `NSRegularExpression` reads on the Swift side, for the
//! subset those patterns use: literals and escapes (`\d \D \s \S \w \W \b \B \n \t \r`,
//! `\x{hhhh}`, `\xhh`, `\uhhhh`, `\p{…}` and `\P{…}` for letters and numbers), classes with
//! ranges and negation, `.`, capturing and non-capturing groups, named groups, alternation,
//! greedy and lazy quantifiers (`* + ? {n} {n,} {n,m}`), anchors (`^ $ \A \z \Z`), lookahead and
//! lookbehind, and the inline flags `i`, `s`, `m` and `x`. A pattern outside the subset is
//! refused as invalid, as a pattern ICU cannot read is.
//!
//! Positions are counted in Unicode scalars; matches come back as byte ranges of the text.

use core_kit::kit::character;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegexError;

#[derive(Debug, Clone, PartialEq, Eq)]
enum ClassItem {
    Range(char, char),
    Digit(bool),
    Space(bool),
    Word(bool),
    Property(Property, bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Property {
    Letter,
    Uppercase,
    Lowercase,
    Number,
    DecimalNumber,
    Punctuation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Node {
    Char(char, bool),
    Any(bool),
    Class(Vec<ClassItem>, bool, bool),
    Start(bool),
    End(bool),
    InputStart,
    InputEnd,
    InputEndBeforeNewline,
    WordBoundary(bool),
    Group(Box<Node>, Option<usize>),
    Concat(Vec<Node>),
    Alt(Vec<Node>),
    Repeat { node: Box<Node>, min: usize, max: Option<usize>, greedy: bool },
    Look { node: Box<Node>, ahead: bool, negate: bool },
}

#[derive(Debug, Clone, Copy, Default)]
struct Flags {
    case_insensitive: bool,
    dot_all: bool,
    multiline: bool,
    extended: bool,
}

struct Parser<'a> {
    chars: Vec<char>,
    index: usize,
    groups: usize,
    names: &'a mut Vec<(String, usize)>,
}

fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

fn is_decimal_digit(c: char) -> bool {
    if c.is_ascii_digit() {
        return true;
    }
    if c.is_ascii() {
        return false;
    }
    // A decimal digit is one of ten consecutive scalars valued 0…9.
    let mut buffer = [0u8; 4];
    let Some(value) = character::whole_number_value(c.encode_utf8(&mut buffer)) else { return false };
    if !(0..=9).contains(&value) {
        return false;
    }
    let Some(zero) = char::from_u32(c as u32 - value as u32) else { return false };
    character::whole_number_value(zero.encode_utf8(&mut buffer)) == Some(0)
}

fn is_word(c: char) -> bool {
    let mut buffer = [0u8; 4];
    let text = c.encode_utf8(&mut buffer);
    c == '_'
        || character::is_letter(text)
        || is_decimal_digit(c)
        || c.is_alphanumeric()
        || c == '\u{200C}'
        || c == '\u{200D}'
}

/// ICU's `\s`: `[\t\n\f\r\p{Z}]` — the vertical tab and U+0085 are not spaces there.
fn is_space(c: char) -> bool {
    c.is_whitespace() && c != '\u{0B}' && c != '\u{85}'
}

fn has_property(c: char, property: Property) -> bool {
    let mut buffer = [0u8; 4];
    let text = c.encode_utf8(&mut buffer);
    match property {
        Property::Letter => character::is_letter(text),
        Property::Uppercase => character::is_uppercase(text),
        Property::Lowercase => character::is_lowercase(text),
        Property::Number => character::is_number(text),
        Property::DecimalNumber => is_decimal_digit(c),
        Property::Punctuation => character::is_punctuation(text),
    }
}

fn simple_fold(c: char) -> char {
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(single), None) => single,
        _ => c,
    }
}

impl ClassItem {
    fn contains(&self, c: char, case_insensitive: bool) -> bool {
        match self {
            ClassItem::Range(low, high) => {
                if (*low..=*high).contains(&c) {
                    return true;
                }
                if case_insensitive {
                    let folded = simple_fold(c);
                    let upper: Vec<char> = c.to_uppercase().collect();
                    return (*low..=*high).contains(&folded)
                        || (upper.len() == 1 && (*low..=*high).contains(&upper[0]));
                }
                false
            }
            ClassItem::Digit(negate) => is_decimal_digit(c) != *negate,
            ClassItem::Space(negate) => is_space(c) != *negate,
            ClassItem::Word(negate) => is_word(c) != *negate,
            ClassItem::Property(property, negate) => has_property(c, *property) != *negate,
        }
    }
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.index).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.index += 1;
            true
        } else {
            false
        }
    }

    fn skip_extended(&mut self, flags: Flags) {
        if !flags.extended {
            return;
        }
        loop {
            match self.peek() {
                Some(c) if c.is_whitespace() => self.index += 1,
                Some('#') => {
                    while let Some(c) = self.peek() {
                        self.index += 1;
                        if c == '\n' {
                            break;
                        }
                    }
                }
                _ => return,
            }
        }
    }

    fn alternation(&mut self, flags: &mut Flags) -> Result<Node, RegexError> {
        let mut branches = vec![self.sequence(flags)?];
        while self.eat('|') {
            branches.push(self.sequence(flags)?);
        }
        Ok(if branches.len() == 1 { branches.remove(0) } else { Node::Alt(branches) })
    }

    fn sequence(&mut self, flags: &mut Flags) -> Result<Node, RegexError> {
        let mut items = Vec::new();
        loop {
            self.skip_extended(*flags);
            match self.peek() {
                None | Some('|') | Some(')') => break,
                _ => {}
            }
            let Some(atom) = self.atom(flags)? else { continue };
            self.skip_extended(*flags);
            let atom = self.quantified(atom)?;
            items.push(atom);
        }
        Ok(if items.len() == 1 { items.remove(0) } else { Node::Concat(items) })
    }

    fn number(&mut self) -> Option<usize> {
        let start = self.index;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.index += 1;
        }
        if start == self.index {
            return None;
        }
        self.chars[start..self.index].iter().collect::<String>().parse().ok()
    }

    fn quantified(&mut self, atom: Node) -> Result<Node, RegexError> {
        let (min, max) = match self.peek() {
            Some('*') => {
                self.index += 1;
                (0, None)
            }
            Some('+') => {
                self.index += 1;
                (1, None)
            }
            Some('?') => {
                self.index += 1;
                (0, Some(1))
            }
            Some('{') => {
                let saved = self.index;
                self.index += 1;
                let Some(min) = self.number() else {
                    self.index = saved;
                    return Ok(atom);
                };
                let max = if self.eat(',') { self.number() } else { Some(min) };
                if !self.eat('}') || max.is_some_and(|m| m < min) {
                    return Err(RegexError);
                }
                (min, max)
            }
            _ => return Ok(atom),
        };
        if matches!(atom, Node::Start(_) | Node::End(_) | Node::Look { .. } | Node::WordBoundary(_)) {
            return Err(RegexError);
        }
        let greedy = !self.eat('?');
        if self.eat('+') {
            // Possessive quantifiers are past this engine.
            return Err(RegexError);
        }
        if matches!(self.peek(), Some('*' | '+' | '?')) {
            return Err(RegexError);
        }
        Ok(Node::Repeat { node: Box::new(atom), min, max, greedy })
    }

    fn atom(&mut self, flags: &mut Flags) -> Result<Option<Node>, RegexError> {
        let Some(c) = self.peek() else { return Err(RegexError) };
        self.index += 1;
        let node = match c {
            '.' => Node::Any(flags.dot_all),
            '^' => Node::Start(flags.multiline),
            '$' => Node::End(flags.multiline),
            '[' => self.class(*flags)?,
            '(' => return self.group(flags),
            '\\' => self.escape(*flags, false)?,
            '*' | '+' | '?' | '{' => return Err(RegexError),
            other => Node::Char(other, flags.case_insensitive),
        };
        Ok(Some(node))
    }

    fn group(&mut self, flags: &mut Flags) -> Result<Option<Node>, RegexError> {
        let mut inner_flags = *flags;
        let mut capture = None;
        let mut look = None;
        if self.eat('?') {
            match self.peek() {
                Some(':') => self.index += 1,
                Some('=') => {
                    self.index += 1;
                    look = Some((true, false));
                }
                Some('!') => {
                    self.index += 1;
                    look = Some((true, true));
                }
                Some('<') => {
                    self.index += 1;
                    if self.eat('=') {
                        look = Some((false, false));
                    } else if self.eat('!') {
                        look = Some((false, true));
                    } else {
                        let start = self.index;
                        while self.peek().is_some_and(|c| c.is_ascii_alphanumeric()) {
                            self.index += 1;
                        }
                        let name: String = self.chars[start..self.index].iter().collect();
                        if name.is_empty() || !self.eat('>') {
                            return Err(RegexError);
                        }
                        self.groups += 1;
                        capture = Some(self.groups);
                        self.names.push((name, self.groups));
                    }
                }
                _ => {
                    // Inline flags: «(?is)» for the rest of the group, «(?i:…)» for a group.
                    let mut on = true;
                    let mut changed = *flags;
                    loop {
                        match self.peek() {
                            Some('i') => changed.case_insensitive = on,
                            Some('s') => changed.dot_all = on,
                            Some('m') => changed.multiline = on,
                            Some('x') => changed.extended = on,
                            Some('-') if on => on = false,
                            Some(')') => {
                                self.index += 1;
                                *flags = changed;
                                return Ok(None);
                            }
                            Some(':') => {
                                self.index += 1;
                                inner_flags = changed;
                                break;
                            }
                            _ => return Err(RegexError),
                        }
                        self.index += 1;
                    }
                }
            }
        } else {
            self.groups += 1;
            capture = Some(self.groups);
        }
        let body = self.alternation(&mut inner_flags)?;
        if !self.eat(')') {
            return Err(RegexError);
        }
        Ok(Some(match look {
            Some((ahead, negate)) => Node::Look { node: Box::new(body), ahead, negate },
            None => Node::Group(Box::new(body), capture),
        }))
    }

    fn hex(&mut self, digits: Option<usize>) -> Result<char, RegexError> {
        let braced = digits.is_none() && self.eat('{');
        let start = self.index;
        let limit = digits.unwrap_or(8);
        while self.index - start < limit && self.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
            self.index += 1;
        }
        let text: String = self.chars[start..self.index].iter().collect();
        if text.is_empty() || (digits.is_some_and(|d| text.len() != d)) || (braced && !self.eat('}')) {
            return Err(RegexError);
        }
        u32::from_str_radix(&text, 16).ok().and_then(char::from_u32).ok_or(RegexError)
    }

    fn property(&mut self, negate: bool) -> Result<ClassItem, RegexError> {
        let name: String = if self.eat('{') {
            let start = self.index;
            while self.peek().is_some_and(|c| c != '}') {
                self.index += 1;
            }
            let name = self.chars[start..self.index].iter().collect();
            if !self.eat('}') {
                return Err(RegexError);
            }
            name
        } else {
            self.peek().map(String::from).inspect(|_| self.index += 1).ok_or(RegexError)?
        };
        let property = match name.as_str() {
            "L" | "Letter" | "IsLetter" | "Alphabetic" => Property::Letter,
            "Lu" | "Uppercase_Letter" | "Uppercase" => Property::Uppercase,
            "Ll" | "Lowercase_Letter" | "Lowercase" => Property::Lowercase,
            "N" | "Number" => Property::Number,
            "Nd" | "Decimal_Number" | "Digit" => Property::DecimalNumber,
            "P" | "Punctuation" => Property::Punctuation,
            _ => return Err(RegexError),
        };
        Ok(ClassItem::Property(property, negate))
    }

    /// One escape; inside a class the shorthands and properties come back as class items.
    fn escape(&mut self, flags: Flags, in_class: bool) -> Result<Node, RegexError> {
        let Some(c) = self.peek() else { return Err(RegexError) };
        self.index += 1;
        let class = |item: ClassItem| Node::Class(vec![item], false, flags.case_insensitive);
        Ok(match c {
            'd' => class(ClassItem::Digit(false)),
            'D' => class(ClassItem::Digit(true)),
            's' => class(ClassItem::Space(false)),
            'S' => class(ClassItem::Space(true)),
            'w' => class(ClassItem::Word(false)),
            'W' => class(ClassItem::Word(true)),
            'p' => class(self.property(false)?),
            'P' => class(self.property(true)?),
            'b' if !in_class => Node::WordBoundary(true),
            'B' if !in_class => Node::WordBoundary(false),
            'A' if !in_class => Node::InputStart,
            'z' if !in_class => Node::InputEnd,
            'Z' if !in_class => Node::InputEndBeforeNewline,
            'n' => Node::Char('\n', false),
            't' => Node::Char('\t', false),
            'r' => Node::Char('\r', false),
            'f' => Node::Char('\u{0C}', false),
            'e' => Node::Char('\u{1B}', false),
            'a' => Node::Char('\u{07}', false),
            'x' => Node::Char(self.hex(if self.peek() == Some('{') { None } else { Some(2) })?, flags.case_insensitive),
            'u' => Node::Char(self.hex(Some(4))?, flags.case_insensitive),
            'U' => Node::Char(self.hex(Some(8))?, flags.case_insensitive),
            '0' => Node::Char('\0', false),
            other if other.is_ascii_alphanumeric() => return Err(RegexError),
            other => Node::Char(other, flags.case_insensitive),
        })
    }

    fn class(&mut self, flags: Flags) -> Result<Node, RegexError> {
        let negate = self.eat('^');
        let mut items = Vec::new();
        let mut first = true;
        loop {
            let Some(c) = self.peek() else { return Err(RegexError) };
            if c == ']' && !first {
                self.index += 1;
                break;
            }
            if c == '[' {
                // Nested classes and set operations are past this engine.
                return Err(RegexError);
            }
            first = false;
            self.index += 1;
            let low = if c == '\\' {
                match self.escape(flags, true)? {
                    Node::Char(single, _) => single,
                    Node::Class(mut inner, _, _) => {
                        items.append(&mut inner);
                        continue;
                    }
                    _ => return Err(RegexError),
                }
            } else {
                c
            };
            if self.peek() == Some('-') && self.chars.get(self.index + 1).is_some_and(|n| *n != ']') {
                self.index += 1;
                let Some(next) = self.peek() else { return Err(RegexError) };
                self.index += 1;
                let high = if next == '\\' {
                    match self.escape(flags, true)? {
                        Node::Char(single, _) => single,
                        _ => return Err(RegexError),
                    }
                } else {
                    next
                };
                if high < low {
                    return Err(RegexError);
                }
                items.push(ClassItem::Range(low, high));
            } else {
                items.push(ClassItem::Range(low, low));
            }
        }
        Ok(Node::Class(items, negate, flags.case_insensitive))
    }
}

/// A compiled pattern.
#[derive(Debug, Clone)]
pub struct Regex {
    root: Node,
    groups: usize,
    names: Vec<(String, usize)>,
}

/// One match: the byte range of the whole match and of every group, `None` for a group that
/// took no part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexMatch {
    pub groups: Vec<Option<std::ops::Range<usize>>>,
}

impl RegexMatch {
    pub fn range(&self) -> std::ops::Range<usize> {
        self.groups[0].clone().unwrap_or(0..0)
    }

    pub fn group<'t>(&self, index: usize, text: &'t str) -> Option<&'t str> {
        self.groups.get(index)?.clone().map(|range| &text[range])
    }
}

type Captures = Vec<Option<(usize, usize)>>;

struct Matcher<'a> {
    text: &'a [char],
    /// How deep the backtracking goes now. Past `DEPTH_LIMIT` a match fails instead of running
    /// out of stack, as ICU gives up when its backtrack stack is full.
    depth: std::cell::Cell<usize>,
}

const DEPTH_LIMIT: usize = 200_000;

/// Texts longer than this are matched on a thread of their own with a deep stack: every
/// repetition of a group backtracks through a frame, and a long tag would not fit the stack of
/// the calling thread.
const INLINE_CHARS: usize = 256;
const DEEP_STACK: usize = 1 << 30;

/// The work on a deep stack when the text is long; `None` if that thread could not run it.
fn on_deep_stack<T: Send>(long: bool, work: impl FnOnce() -> T + Send) -> Option<T> {
    if !long {
        return Some(work());
    }
    std::thread::scope(|scope| {
        let handle = std::thread::Builder::new().stack_size(DEEP_STACK).spawn_scoped(scope, work).ok()?;
        handle.join().ok()
    })
}

impl Matcher<'_> {
    fn single(&self, node: &Node, position: usize) -> Option<bool> {
        let c = *self.text.get(position)?;
        Some(match node {
            Node::Char(expected, case_insensitive) => {
                c == *expected || (*case_insensitive && simple_fold(c) == simple_fold(*expected))
            }
            Node::Any(dot_all) => *dot_all || !is_line_terminator(c),
            Node::Class(items, negate, case_insensitive) => {
                items.iter().any(|item| item.contains(c, *case_insensitive)) != *negate
            }
            _ => return None,
        })
    }

    fn is_single(node: &Node) -> bool {
        matches!(node, Node::Char(..) | Node::Any(_) | Node::Class(..))
    }

    fn at_word_boundary(&self, position: usize) -> bool {
        let before = position > 0 && is_word(self.text[position - 1]);
        let after = position < self.text.len() && is_word(self.text[position]);
        before != after
    }

    fn matches(
        &self,
        node: &Node,
        position: usize,
        captures: &mut Captures,
        next: &mut dyn FnMut(usize, &mut Captures) -> bool,
    ) -> bool {
        let depth = self.depth.get();
        if depth >= DEPTH_LIMIT {
            return false;
        }
        self.depth.set(depth + 1);
        let found = self.matches_node(node, position, captures, next);
        self.depth.set(depth);
        found
    }

    fn matches_node(
        &self,
        node: &Node,
        position: usize,
        captures: &mut Captures,
        next: &mut dyn FnMut(usize, &mut Captures) -> bool,
    ) -> bool {
        let length = self.text.len();
        match node {
            Node::Char(..) | Node::Any(_) | Node::Class(..) => {
                self.single(node, position) == Some(true) && next(position + 1, captures)
            }
            Node::Start(multiline) => {
                let at = position == 0 || (*multiline && is_line_terminator(self.text[position - 1]));
                at && next(position, captures)
            }
            Node::End(multiline) => {
                let at = position == length
                    || (*multiline && is_line_terminator(self.text[position]))
                    || (position + 1 == length && is_line_terminator(self.text[position]))
                    || (position + 2 == length && self.text[position] == '\r' && self.text[position + 1] == '\n');
                at && next(position, captures)
            }
            Node::InputStart => position == 0 && next(position, captures),
            Node::InputEnd => position == length && next(position, captures),
            Node::InputEndBeforeNewline => {
                let at = position == length || (position + 1 == length && is_line_terminator(self.text[position]));
                at && next(position, captures)
            }
            Node::WordBoundary(expected) => self.at_word_boundary(position) == *expected && next(position, captures),
            Node::Group(body, capture) => match capture {
                None => self.matches(body, position, captures, next),
                Some(index) => {
                    let index = *index;
                    self.matches(body, position, captures, &mut |end, captures: &mut Captures| {
                        let saved = captures[index];
                        captures[index] = Some((position, end));
                        if next(end, captures) {
                            return true;
                        }
                        captures[index] = saved;
                        false
                    })
                }
            },
            Node::Concat(items) => self.sequence(items, position, captures, next),
            Node::Alt(branches) => branches.iter().any(|branch| self.matches(branch, position, captures, next)),
            Node::Repeat { node, min, max, greedy } => {
                if Self::is_single(node) {
                    let mut count = 0;
                    let limit = max.unwrap_or(usize::MAX);
                    while count < limit && self.single(node, position + count) == Some(true) {
                        count += 1;
                    }
                    if count < *min {
                        return false;
                    }
                    if *greedy {
                        (*min..=count).rev().any(|n| next(position + n, captures))
                    } else {
                        (*min..=count).any(|n| next(position + n, captures))
                    }
                } else {
                    self.repeat(node, *min, *max, *greedy, 0, position, captures, next)
                }
            }
            Node::Look { node, ahead, negate } => {
                let mut scratch = captures.clone();
                let found = if *ahead {
                    self.matches(node, position, &mut scratch, &mut |_, _| true)
                } else {
                    (0..=position)
                        .rev()
                        .any(|start| self.matches(node, start, &mut scratch, &mut |end, _| end == position))
                };
                if found == *negate {
                    return false;
                }
                if !negate {
                    // A positive look keeps what its groups took.
                    let saved = captures.clone();
                    *captures = scratch;
                    if next(position, captures) {
                        return true;
                    }
                    *captures = saved;
                    return false;
                }
                next(position, captures)
            }
        }
    }

    fn sequence(
        &self,
        items: &[Node],
        position: usize,
        captures: &mut Captures,
        next: &mut dyn FnMut(usize, &mut Captures) -> bool,
    ) -> bool {
        match items.split_first() {
            None => next(position, captures),
            Some((first, rest)) => self.matches(first, position, captures, &mut |after, captures: &mut Captures| {
                self.sequence(rest, after, captures, next)
            }),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn repeat(
        &self,
        node: &Node,
        min: usize,
        max: Option<usize>,
        greedy: bool,
        count: usize,
        position: usize,
        captures: &mut Captures,
        next: &mut dyn FnMut(usize, &mut Captures) -> bool,
    ) -> bool {
        let can_more = max.is_none_or(|m| count < m);
        let more = |captures: &mut Captures, next: &mut dyn FnMut(usize, &mut Captures) -> bool| {
            can_more
                && self.matches(node, position, captures, &mut |after, captures: &mut Captures| {
                    // An empty iteration past the minimum would loop for ever.
                    if after == position && count >= min {
                        return false;
                    }
                    self.repeat(node, min, max, greedy, count + 1, after, captures, next)
                })
        };
        // Greedy: one more first, then stop here; lazy: the other way round.
        let may_stop = count >= min;
        if greedy {
            if more(captures, next) {
                return true;
            }
            may_stop && next(position, captures)
        } else {
            if may_stop && next(position, captures) {
                return true;
            }
            more(captures, next)
        }
    }
}

impl Regex {
    pub fn new(pattern: &str) -> Result<Regex, RegexError> {
        Self::with_options(pattern, false)
    }

    /// A pattern written into this core: a pattern that does not compile (a mistake a test
    /// catches) matches nothing instead of stopping the app.
    pub(crate) fn known(pattern: &str) -> Regex {
        Self::new(pattern).unwrap_or(Regex {
            root: Node::Class(Vec::new(), false, false),
            groups: 0,
            names: Vec::new(),
        })
    }

    pub fn with_options(pattern: &str, case_insensitive: bool) -> Result<Regex, RegexError> {
        let mut names = Vec::new();
        let mut parser = Parser { chars: pattern.chars().collect(), index: 0, groups: 0, names: &mut names };
        let mut flags = Flags { case_insensitive, ..Flags::default() };
        let root = parser.alternation(&mut flags)?;
        if parser.index != parser.chars.len() {
            return Err(RegexError);
        }
        let groups = parser.groups;
        Ok(Regex { root, groups, names })
    }

    /// Capture groups of the pattern, the whole match not counted.
    pub fn group_count(&self) -> usize {
        self.groups
    }

    pub fn group_index(&self, name: &str) -> Option<usize> {
        self.names.iter().find(|(n, _)| n == name).map(|(_, i)| *i)
    }

    fn match_at(&self, chars: &[char], start: usize) -> Option<Captures> {
        let matcher = Matcher { text: chars, depth: std::cell::Cell::new(0) };
        let mut captures: Captures = vec![None; self.groups + 1];
        let mut found = None;
        matcher.matches(&self.root, start, &mut captures, &mut |end, captures: &mut Captures| {
            let mut result = captures.clone();
            result[0] = Some((start, end));
            found = Some(result);
            true
        });
        found
    }

    fn to_bytes(offsets: &[usize], captures: Captures) -> RegexMatch {
        RegexMatch { groups: captures.into_iter().map(|c| c.map(|(s, e)| offsets[s]..offsets[e])).collect() }
    }

    fn offsets(text: &str) -> (Vec<char>, Vec<usize>) {
        let chars: Vec<char> = text.chars().collect();
        let mut offsets: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        offsets.push(text.len());
        (chars, offsets)
    }

    /// The first match from the start of the text.
    pub fn first_match(&self, text: &str) -> Option<RegexMatch> {
        let (chars, offsets) = Self::offsets(text);
        let found = on_deep_stack(chars.len() > INLINE_CHARS, || {
            (0..=chars.len()).find_map(|start| self.match_at(&chars, start))
        })??;
        Some(Self::to_bytes(&offsets, found))
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.first_match(text).is_some()
    }

    /// Every match, left to right, none overlapping; an empty match moves one scalar on.
    pub fn matches(&self, text: &str) -> Vec<RegexMatch> {
        let (chars, offsets) = Self::offsets(text);
        let all = on_deep_stack(chars.len() > INLINE_CHARS, || {
            let mut found = Vec::new();
            let mut start = 0;
            while start <= chars.len() {
                match self.match_at(&chars, start) {
                    Some(captures) => {
                        let to = captures[0].map_or(start, |c| c.1);
                        start = if to > start { to } else { start + 1 };
                        found.push(captures);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn groups(pattern: &str, text: &str) -> Option<Vec<Option<String>>> {
        let regex = Regex::new(pattern).unwrap();
        regex.first_match(text).map(|m| (0..=regex.group_count()).map(|i| m.group(i, text).map(String::from)).collect())
    }

    #[test]
    fn the_patterns_of_this_core_read() {
        let sber = r"^(?:MIR|VISA|MC|MASTERCARD|MAESTRO)-?(\d{4}) (\d{2}:\d{2}) (?:Покупка|Оплата) ([\d.]+)р (.+?) Баланс: ([\d.]+)р$";
        let found = groups(sber, "MIR-1111 07:55 Покупка 450р SAMPLE CAFE Баланс: 12300р").unwrap();
        assert_eq!(found[1].as_deref(), Some("1111"));
        assert_eq!(found[4].as_deref(), Some("SAMPLE CAFE"));
        assert_eq!(found[5].as_deref(), Some("12300"));
        let time = r"(?<![\d:])([01]?\d|2[0-3]):([0-5]\d)(?::([0-5]\d))?(?![\d])";
        assert_eq!(groups(time, "Время 18:32:05").unwrap()[1].as_deref(), Some("18"));
        assert_eq!(groups(time, "Время 18:32:05").unwrap()[3].as_deref(), Some("05"));
        assert!(groups(time, "123:45").is_none());
        let html = Regex::new(r"(?s)<!--.*?-->").unwrap();
        assert_eq!(html.replace_all("a<!-- x\ny -->b<!--z-->c", ""), "abc");
        let meta = Regex::new(r#"(?is)<meta\b((?:[^>"']|"[^"]*"|'[^']*')*)>"#).unwrap();
        assert_eq!(meta.matches("<META name='a'><meta content=\"b>c\">").len(), 2);
        let letters = Regex::new(r"(?:^|[^\p{L}])(?:ФН)[\s:№#.=-]*([0-9oо][0-9oо \x{00A0}]*)").unwrap();
        assert_eq!(letters.first_match("ФН: 9960 4403").unwrap().group(1, "ФН: 9960 4403"), Some("9960 4403"));
        assert!(Regex::new("(unclosed").is_err());
        assert!(Regex::new("[z-a]").is_err());
        assert_eq!(Regex::new("(a)(?:b)(?<name>c)").unwrap().group_count(), 2);
        assert_eq!(Regex::escaped("1.5$ (x)"), r"1\.5\$ \(x\)");
    }

    #[test]
    fn a_huge_text_fails_to_match_rather_than_overflowing_the_stack() {
        let tag = Regex::new(r#"(?is)<meta\b((?:[^>"']|"[^"]*"|'[^']*')*)>"#).unwrap();
        let short = format!("<meta {}>", "a".repeat(250));
        assert_eq!(tag.matches(&short).len(), 1);
        let long = format!("<meta {}>", "a".repeat(20_000));
        assert_eq!(tag.matches(&long).len(), 1);
        let huge = format!("<meta {}>", "a".repeat(400_000));
        let _ = tag.matches(&huge);
    }
}
