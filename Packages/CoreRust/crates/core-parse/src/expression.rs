//! The small arithmetic a person can type instead of an amount: `120+80.5+45`,
//! `(1000+600)/2`, `3000÷4`, `1500×3−2000`.
//!
//! Everything is computed exactly — as fractions while their terms fit 128 bits, in decimals
//! beyond that — and the result is rounded once, half away from zero, to the four fraction
//! digits the schema stores in its `*_e4` columns.

use core_kit::kit::number_text::NumberText;
use core_kit::kit::typed_number::{Reading, TypedNumber};
use core_kit::kit::{character, decimal_math, text};
use core_kit::{AmountE4, CoreError, Decimal};

use crate::exact_fraction::ExactFraction;
use crate::wide_decimal::WideDecimal;

fn malformed(position: usize) -> CoreError {
    CoreError::MalformedExpression { position: i64::try_from(position).unwrap_or(i64::MAX) }
}

/// What one token of an expression is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    /// A number, and the same number as an exact fraction when it fits one.
    Number(WideDecimal, Option<ExactFraction>),
    Plus,
    Minus,
    Times,
    Divide,
    OpenParen,
    CloseParen,
}

/// One token of an arithmetic expression together with the offset of its first character, the
/// offset `CoreError::MalformedExpression` reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpressionToken {
    pub kind: TokenKind,
    pub position: usize,
    /// The offset just past the token.
    pub end: usize,
    /// A number written the way the app writes numbers, its `k` kept as typed: «1500,5» is
    /// «1,500.5», «2,5к» is «2.5к». Empty for everything but a number.
    pub canonical: String,
}

/// How the numbers of a formula are read: as amounts typed by hand (`TypedNumber`, the `k` of
/// thousands) or as rates (`decimal_math::parse`: a lone separator is the decimal one, no `k`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberRule {
    Amount,
    Rate,
}

/// Turns the characters of an expression into tokens.
///
/// Numbers accept both decimal separators and every thousand separator a person may type: a
/// plain space, a non-breaking space, a thin space, `.` or `,`. Which separator is the decimal
/// one is decided by `TypedNumber`. A trailing `k` / `к` multiplies by a thousand.
///
/// `x` or `х` (Latin or Cyrillic, either case) with a digit right before and right after it is
/// the sign of multiplication: `250x2` is 500. With a space on either side it is a letter.
pub struct ExpressionLexer;

impl ExpressionLexer {
    /// Spaces that may sit inside a number as a thousand separator.
    pub const SPACES: &'static [&'static str] = &[" ", "\u{00A0}", "\u{202F}", "\u{2009}", "\t", "\n", "\r"];
    /// `k` and its Russian twin `к`, both cases.
    pub const THOUSAND_SUFFIXES: &'static [&'static str] = &["k", "K", "к", "К"];
    pub const DECIMAL_SEPARATORS: &'static [&'static str] = &[".", ","];
    /// `x`/`х` in either case: a multiplication sign when glued to digits on both sides.
    pub const TIMES_LETTERS: &'static [&'static str] = &["x", "X", "\u{0445}", "\u{0425}"];

    pub fn is_thousand_suffix(c: &str) -> bool {
        Self::THOUSAND_SUFFIXES.contains(&c)
    }

    pub fn is_decimal_separator(c: &str) -> bool {
        Self::DECIMAL_SEPARATORS.contains(&c)
    }

    /// Whether the character at `index` is a letter `x`/`х` with a digit right before and right
    /// after it: «250x2», «2,5х400».
    pub fn is_glued_times(characters: &[&str], index: usize) -> bool {
        index < characters.len()
            && Self::TIMES_LETTERS.contains(&characters[index])
            && index > 0
            && index + 1 < characters.len()
            && Self::is_digit(characters[index - 1])
            && Self::is_digit(characters[index + 1])
    }

    /// Whether the text holds a letter `x`/`х` glued to digits on both sides.
    pub fn has_glued_times(written: &str) -> bool {
        let characters = text::characters(written);
        (0..characters.len()).any(|i| Self::is_glued_times(&characters, i))
    }

    /// `"0" <= c <= "9"` as Swift compares characters.
    pub fn is_digit(c: &str) -> bool {
        ("0"..="9").contains(&c)
    }

    pub fn is_space(c: &str) -> bool {
        Self::SPACES.contains(&c) || character::is_whitespace(c)
    }

    pub fn operator_kind(c: &str) -> Option<TokenKind> {
        match c {
            "+" => Some(TokenKind::Plus),
            // U+2212 minus sign, U+2013 en dash, U+2014 em dash — all typed instead of a hyphen.
            "-" | "\u{2212}" | "\u{2013}" | "\u{2014}" => Some(TokenKind::Minus),
            "*" | "\u{00D7}" | "\u{22C5}" | "\u{00B7}" => Some(TokenKind::Times),
            "/" | "\u{00F7}" | "\u{2215}" => Some(TokenKind::Divide),
            "(" => Some(TokenKind::OpenParen),
            ")" => Some(TokenKind::CloseParen),
            _ => None,
        }
    }

    pub fn tokenize(characters: &[&str], rule: NumberRule) -> Result<Vec<ExpressionToken>, CoreError> {
        let mut tokens = Vec::new();
        let mut index = 0;
        while index < characters.len() {
            let c = characters[index];
            if Self::is_space(c) {
                index += 1;
                continue;
            }
            let starts_number = Self::is_digit(c)
                || (Self::is_decimal_separator(c)
                    && index + 1 < characters.len()
                    && Self::is_digit(characters[index + 1]));
            if starts_number {
                let (value, exact, end, canonical) = match rule {
                    NumberRule::Amount => Self::scan_number(characters, index)?,
                    NumberRule::Rate => Self::scan_rate(characters, index)?,
                };
                tokens.push(ExpressionToken { kind: TokenKind::Number(value, exact), position: index, end, canonical });
                index = end;
                continue;
            }
            if Self::is_glued_times(characters, index) {
                tokens.push(ExpressionToken {
                    kind: TokenKind::Times,
                    position: index,
                    end: index + 1,
                    canonical: String::new(),
                });
                index += 1;
                continue;
            }
            let kind = Self::operator_kind(c).ok_or_else(|| malformed(index))?;
            tokens.push(ExpressionToken { kind, position: index, end: index + 1, canonical: String::new() });
            index += 1;
        }
        Ok(tokens)
    }

    /// One number of a rate formula: read by the rule of rates — «83,125» is 83.125. A `k`
    /// after it is no suffix here: it is left to fail as the character it is.
    fn scan_rate(
        characters: &[&str],
        start: usize,
    ) -> Result<(WideDecimal, Option<ExactFraction>, usize, String), CoreError> {
        let (digits, end) = Self::scan_digits(characters, start);
        let value = decimal_math::parse(&digits).ok_or_else(|| malformed(start))?;
        let written = NumberText::plain(value);
        let (integer, fraction) = written.split_once('.').unwrap_or((&written, ""));
        let exact = ExactFraction::from_digits(integer, fraction, 1);
        Ok((WideDecimal::from_decimal(value), exact, end, written))
    }

    /// The digits, separators and grouping spaces of one number from `start`, the spaces left
    /// out, and the offset just past them.
    fn scan_digits(characters: &[&str], start: usize) -> (String, usize) {
        let mut index = start;
        let mut digits = String::new();
        // Spaces group thousands before the decimal part only: «1,5 120» is 1.5 and 120.
        let mut saw_separator = false;
        while index < characters.len() {
            let c = characters[index];
            if Self::is_digit(c) {
                digits.push_str(c);
                index += 1;
            } else if Self::is_decimal_separator(c)
                && index + 1 < characters.len()
                && Self::is_digit(characters[index + 1])
            {
                digits.push_str(c);
                saw_separator = true;
                index += 1;
            } else if !saw_separator && Self::is_space(c) && Self::starts_group_of_three(characters, index) {
                index += 1;
            } else {
                break;
            }
        }
        (digits, index)
    }

    /// Reads one number starting at `start` with the offset just past it and its canonical
    /// text.
    fn scan_number(
        characters: &[&str],
        start: usize,
    ) -> Result<(WideDecimal, Option<ExactFraction>, usize, String), CoreError> {
        let (digits, scanned) = Self::scan_digits(characters, start);
        let mut index = scanned;
        let mut multiplier = WideDecimal::from_decimal(Decimal::ONE);
        let mut suffix = String::new();
        if index < characters.len() && Self::is_thousand_suffix(characters[index]) {
            let glued =
                characters.get(index + 1).is_some_and(|next| character::is_letter(next) || Self::is_digit(next));
            if !glued {
                multiplier = WideDecimal::from_decimal(Decimal::from(1000));
                suffix = characters[index].to_string();
                index += 1;
            }
        }
        // In front of the `k` of thousands a lone comma is the decimal one: «1,500к» is 1.5k.
        let thousands = !suffix.is_empty();
        // The digits are read as wide as Foundation's decimal reads them: forty digits are a
        // figure the formula still refuses or cancels by its own rules; hundreds are a number too
        // large to be an amount, not a typo.
        let Some((is_negative, integer_digits, fraction_digits)) = TypedNumber::digits(&digits, thousands) else {
            return Err(malformed(start));
        };
        let Some(read) = WideDecimal::from_digits(is_negative, &integer_digits, &fraction_digits) else {
            return Err(CoreError::AmountOutOfRange);
        };
        let reading = Reading {
            is_negative,
            value: if read.is_zero() { Decimal::ZERO } else { Decimal::ONE },
            integer_digits,
            fraction_digits,
        };
        let mut exact = ExactFraction::from_digits(
            &reading.integer_digits,
            &reading.fraction_digits,
            if suffix.is_empty() { 1 } else { 1_000 },
        );
        if reading.is_negative {
            exact = exact.and_then(|e| e.negated());
        }
        let value = read.multiplied(multiplier).ok_or(CoreError::AmountOutOfRange)?;
        let canonical = Self::canonical_text(&reading, thousands) + &suffix;
        Ok((value, exact, index, canonical))
    }

    /// The number written the way the app writes numbers. In front of the `k` of thousands a
    /// whole number with a single comma between its thousands would read back as a fraction —
    /// «1,234к» is 1.234k —, so there it is written without the comma: «1234к».
    fn canonical_text(reading: &Reading, thousands: bool) -> String {
        let canonical = reading.canonical();
        if !thousands || !reading.fraction_digits.is_empty() || canonical.matches(',').count() != 1 {
            return canonical;
        }
        canonical.replace(',', "")
    }

    /// A space belongs to a number only when exactly three digits follow it, the way thousands
    /// are grouped: `1 250,50` is one number, `250 300` is 250300, but `1 25` is not.
    fn starts_group_of_three(characters: &[&str], index: usize) -> bool {
        if index + 3 >= characters.len() {
            return false;
        }
        if !(1..=3).all(|offset| Self::is_digit(characters[index + offset])) {
            return false;
        }
        let after = index + 4;
        after >= characters.len() || !Self::is_digit(characters[after])
    }
}

/// A figure of a formula on the way: the decimal of it, and the same figure as an exact
/// fraction for as long as one holds it. A decimal that ran past what it holds is `None` —
/// Foundation's NaN.
#[derive(Debug, Clone, Copy)]
struct FormulaFigure {
    decimal: Option<WideDecimal>,
    exact: Option<ExactFraction>,
}

impl FormulaFigure {
    fn combine(
        self,
        other: Self,
        decimal: impl Fn(WideDecimal, WideDecimal) -> Option<WideDecimal>,
        exact: impl Fn(&ExactFraction, &ExactFraction) -> Option<ExactFraction>,
    ) -> Self {
        FormulaFigure {
            decimal: self.decimal.zip(other.decimal).and_then(|(a, b)| decimal(a, b)),
            exact: self.exact.zip(other.exact).and_then(|(a, b)| exact(&a, &b)),
        }
    }

    fn negated(self) -> Self {
        FormulaFigure { decimal: self.decimal.map(WideDecimal::negated), exact: self.exact.and_then(|e| e.negated()) }
    }

    /// Zero exactly when the exact fraction says so; the decimal decides only where there is no
    /// fraction, since a cut quotient may leave a hair above zero.
    fn is_zero(&self) -> bool {
        match self.exact {
            Some(exact) => exact.is_zero(),
            None => self.decimal.is_some_and(|d| d.is_zero()),
        }
    }
}

/// How far brackets and signs may nest. Both nest by recursion, so without a ceiling a line
/// pasted with a few hundred opening brackets runs the stack out instead of raising an error.
pub const MAX_DEPTH: usize = 32;

/// `10^33` as a whole number of 128 bits: no figure of a formula may reach it on the way.
const MAX_INTERMEDIATE: i128 = 1_000_000_000_000_000_000_000_000_000_000_000;

/// Recursive descent over the token list: `+ -` bind loosest, then `* /`, then unary signs,
/// then numbers and parentheses.
struct ExpressionParser<'a> {
    tokens: &'a [ExpressionToken],
    end_position: usize,
    index: usize,
    depth: usize,
}

impl ExpressionParser<'_> {
    fn peek(&self) -> Option<&ExpressionToken> {
        self.tokens.get(self.index)
    }

    fn expect_end(&self) -> Result<(), CoreError> {
        match self.peek() {
            Some(token) => Err(malformed(token.position)),
            None => Ok(()),
        }
    }

    fn parse_expression(&mut self) -> Result<FormulaFigure, CoreError> {
        let mut value = self.parse_term()?;
        while let Some(token) = self.peek() {
            match token.kind {
                TokenKind::Plus => {
                    self.index += 1;
                    let right = self.parse_term()?;
                    value = kept(value.combine(right, |a, b| a.adding(b), |a, b| a.adding(b)))?;
                }
                TokenKind::Minus => {
                    self.index += 1;
                    let right = self.parse_term()?;
                    value = kept(value.combine(right, |a, b| a.subtracting(b), |a, b| a.subtracting(b)))?;
                }
                _ => return Ok(value),
            }
        }
        Ok(value)
    }

    fn parse_term(&mut self) -> Result<FormulaFigure, CoreError> {
        let mut value = self.parse_unary()?;
        while let Some(token) = self.peek() {
            match token.kind {
                TokenKind::Times => {
                    self.index += 1;
                    let right = self.parse_unary()?;
                    value = kept(value.combine(right, |a, b| a.multiplied(b), |a, b| a.multiplied(b)))?;
                }
                TokenKind::Divide => {
                    self.index += 1;
                    let right = self.parse_unary()?;
                    if right.is_zero() {
                        return Err(CoreError::DivisionByZero);
                    }
                    value = kept(value.combine(right, |a, b| a.divided(b), |a, b| a.divided(b)))?;
                }
                _ => return Ok(value),
            }
        }
        Ok(value)
    }

    fn parse_unary(&mut self) -> Result<FormulaFigure, CoreError> {
        let Some(token) = self.peek() else { return Err(malformed(self.end_position)) };
        match token.kind {
            TokenKind::Plus | TokenKind::Minus => {
                let negative = token.kind == TokenKind::Minus;
                let position = token.position;
                self.index += 1;
                self.descend(position)?;
                let value = self.parse_unary();
                self.depth -= 1;
                let value = value?;
                Ok(if negative { value.negated() } else { value })
            }
            _ => self.parse_primary(),
        }
    }

    /// Enters one more level of nesting, or refuses to.
    fn descend(&mut self, position: usize) -> Result<(), CoreError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            self.depth -= 1;
            return Err(malformed(position));
        }
        Ok(())
    }

    fn parse_primary(&mut self) -> Result<FormulaFigure, CoreError> {
        let Some(token) = self.peek() else { return Err(malformed(self.end_position)) };
        match &token.kind {
            TokenKind::Number(value, exact) => {
                let figure = FormulaFigure { decimal: Some(*value), exact: *exact };
                self.index += 1;
                kept(figure)
            }
            TokenKind::OpenParen => {
                let position = token.position;
                self.index += 1;
                self.descend(position)?;
                let value = self.parse_expression();
                self.depth -= 1;
                let value = value?;
                match self.peek() {
                    Some(closing) if closing.kind == TokenKind::CloseParen => {
                        self.index += 1;
                        Ok(value)
                    }
                    other => Err(malformed(other.map(|t| t.position).unwrap_or(self.end_position))),
                }
            }
            _ => Err(malformed(token.position)),
        }
    }
}

/// A figure small enough to keep every digit an amount needs, or a refusal: too large, or no
/// number at all. Told by the exact fraction while there is one.
fn kept(value: FormulaFigure) -> Result<FormulaFigure, CoreError> {
    if let Some(exact) = value.exact {
        if !exact.is_below(MAX_INTERMEDIATE) {
            return Err(CoreError::AmountOutOfRange);
        }
        return Ok(value);
    }
    match value.decimal {
        Some(decimal) if decimal.is_below_power_of_ten(33) => Ok(value),
        _ => Err(CoreError::AmountOutOfRange),
    }
}

/// Evaluates the arithmetic a person can type instead of an amount.
pub struct ExpressionEvaluator;

impl ExpressionEvaluator {
    /// Fraction digits kept in the result — the scale of the `*_e4` money columns.
    pub const FRACTION_DIGITS: usize = 4;

    /// Largest result one amount may have: `AmountE4::INPUT_LIMIT`, a trillion whole units.
    pub fn max_magnitude() -> Decimal {
        AmountE4::INPUT_LIMIT.decimal()
    }

    /// `EmptyInput` for blank text, `DivisionByZero`, `AmountOutOfRange` when the result
    /// overflows or is larger than one amount may be, `MalformedExpression` with the offset of
    /// the offending character (the length of the text when the formula ends too early).
    pub fn evaluate(written: &str) -> Result<Decimal, CoreError> {
        Self::worked(written, NumberRule::Amount, Self::FRACTION_DIGITS)
    }

    /// The formula worked out with its numbers read by `rule` and the result rounded once, half
    /// away from zero, to `scale` fraction digits — four for an amount, more for a rate.
    pub fn worked(written: &str, rule: NumberRule, scale: usize) -> Result<Decimal, CoreError> {
        let characters = text::characters(written);
        if !characters.iter().any(|c| !ExpressionLexer::is_space(c)) {
            return Err(CoreError::EmptyInput);
        }
        let tokens = ExpressionLexer::tokenize(&characters, rule)?;
        if tokens.is_empty() {
            return Err(CoreError::EmptyInput);
        }
        let mut parser = ExpressionParser { tokens: &tokens, end_position: characters.len(), index: 0, depth: 0 };
        let value = parser.parse_expression()?;
        parser.expect_end()?;
        let rounded = match value.exact.map(|exact| exact.units(scale)) {
            // Rounded on the exact value: a tie behind a quotient that never ends goes away from
            // zero, as it would on paper.
            Some(Some(units)) => {
                let scale = u32::try_from(scale).map_err(|_| CoreError::AmountOutOfRange)?;
                Decimal::try_from_i128_with_scale(i128::from(units), scale).map_err(|_| CoreError::AmountOutOfRange)?
            }
            // An amount whose units do not fit is too large for any amount.
            Some(None) if scale == Self::FRACTION_DIGITS => return Err(CoreError::AmountOutOfRange),
            _ => {
                let decimal = value.decimal.ok_or(CoreError::AmountOutOfRange)?;
                let scale = u32::try_from(scale).map_err(|_| CoreError::AmountOutOfRange)?;
                let units = decimal.units(scale).ok_or(CoreError::AmountOutOfRange)?;
                Decimal::try_from_i128_with_scale(units, scale).map_err(|_| CoreError::AmountOutOfRange)?
            }
        };
        if rounded.abs() > Self::max_magnitude() {
            return Err(CoreError::AmountOutOfRange);
        }
        Ok(decimal_math::normalized_zero(rounded))
    }

    /// The text with every number in it written the way the app writes numbers, and everything
    /// else — signs, brackets, spaces, the `k` of thousands — as typed: «1500,5+2,50» becomes
    /// «1,500.5+2.50». `None` for text that is not made of numbers and signs.
    pub fn canonical(written: &str) -> Option<String> {
        let characters = text::characters(written);
        let tokens = ExpressionLexer::tokenize(&characters, NumberRule::Amount).ok()?;
        let mut result = String::new();
        let mut cursor = 0;
        for token in tokens {
            if !matches!(token.kind, TokenKind::Number(..)) {
                continue;
            }
            result += &characters[cursor..token.position].concat();
            result += &token.canonical;
            cursor = token.end;
        }
        Some(result + &characters[cursor..].concat())
    }

    /// True when the text is a formula rather than a plain number. A single leading sign does
    /// not make a formula: `+50000` marks income. An `x`/`х` glued to digits on both sides does.
    pub fn is_formula(written: &str) -> bool {
        let mut characters = text::characters(text::trimmed_spaces(written));
        if let Some(first) = characters.first()
            && (*first == "+" || ExpressionLexer::operator_kind(first) == Some(TokenKind::Minus))
        {
            characters.remove(0);
        }
        characters.iter().any(|c| ExpressionLexer::operator_kind(c).is_some())
            || (0..characters.len()).any(|i| ExpressionLexer::is_glued_times(&characters, i))
    }
}
