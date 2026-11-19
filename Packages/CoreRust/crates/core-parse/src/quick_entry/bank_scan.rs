//! The pieces of a bank's text a reader looks for: money with its currency and label, card
//! digits, a time, words. The text is a list of characters (as the user sees them), with the odd
//! spaces made plain and a lowered twin for the words.

use core_kit::kit::character;
use core_kit::kit::text;
use core_kit::kit::typed_number::TypedNumber;
use core_kit::{AmountE4, CurrencyCode, Decimal, Money};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ScanSpan {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum MoneyLabel {
    Balance,
    Amount,
    Secondary,
}

#[derive(Debug, Clone)]
pub(crate) struct MoneyHit {
    pub span: ScanSpan,
    pub money: Money,
    pub sign: Option<String>,
    pub label: Option<MoneyLabel>,
    pub label_span: Option<ScanSpan>,
}

#[derive(Debug, Clone)]
pub(crate) struct CardHit {
    pub span: ScanSpan,
    pub last4: String,
    pub is_account: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct TimeHit {
    pub span: ScanSpan,
    pub time: core_kit::kit::calendar_context::TimeOfDay,
}

/// Whether a character is one of the single scalars of `set`.
pub(crate) fn is_one_of(character: &str, set: &str) -> bool {
    let mut scalars = character.chars();
    match (scalars.next(), scalars.next()) {
        (Some(c), None) => set.contains(c),
        _ => false,
    }
}

/// `Character("0") <= c <= Character("9")`: compared as strings, as Swift compares characters.
pub(crate) fn is_ascii_digit_char(character: &str) -> bool {
    ("0"..="9").contains(&character)
}

pub(crate) struct BankScan {
    pub chars: Vec<String>,
    pub low: Vec<String>,
}

const SYMBOLS: &[(&str, &str)] = &[
    ("₽", "RUB"),
    ("$", "USD"),
    ("€", "EUR"),
    ("£", "GBP"),
    ("₸", "KZT"),
    ("₾", "GEL"),
    ("₺", "TRY"),
    ("₴", "UAH"),
    ("֏", "AMD"),
];

const WORDS: &[(&str, &str)] = &[
    ("р", "RUB"),
    ("руб", "RUB"),
    ("рублей", "RUB"),
    ("рубля", "RUB"),
    ("rub", "RUB"),
    ("rur", "RUB"),
    ("usd", "USD"),
    ("eur", "EUR"),
    ("gbp", "GBP"),
    ("cny", "CNY"),
    ("kzt", "KZT"),
    ("тг", "KZT"),
    ("gel", "GEL"),
    ("try", "TRY"),
    ("aed", "AED"),
    ("amd", "AMD"),
    ("byn", "BYN"),
    ("uah", "UAH"),
    ("thb", "THB"),
    ("rsd", "RSD"),
    ("chf", "CHF"),
    ("jpy", "JPY"),
    ("kgs", "KGS"),
    ("uzs", "UZS"),
];

const BALANCE_LABELS: &[&str] = &[
    "доступный остаток",
    "остаток по карте",
    "остаток на счете",
    "доступно",
    "остаток",
    "баланс",
    "available balance",
    "available",
    "balance",
    "ост",
    "на счете",
    "на счету",
];
const AMOUNT_LABELS: &[&str] = &["сумма операции", "сумма", "amount", "sum"];
const SECONDARY_LABELS: &[&str] = &[
    "комиссия",
    "комиссии",
    "комиссией",
    "fee",
    "кэшбэк",
    "кешбэк",
    "кэшбек",
    "кешбек",
    "cashback",
    "бонус",
    "бонусы",
    "бонусов",
    "баллов",
    "лимит",
    "limit",
];

const CARD_WORDS: &[&str] = &[
    "mir",
    "мир",
    "visa",
    "mc",
    "mastercard",
    "maestro",
    "карта",
    "карты",
    "карте",
    "карту",
    "картой",
    "card",
    "cards",
];
const ACCOUNT_WORDS: &[&str] = &["счет", "счета", "счету", "счетом", "account", "acct", "acc"];

impl BankScan {
    pub fn new(source: &str) -> BankScan {
        let chars: Vec<String> = text::characters(source)
            .into_iter()
            .map(|character| match character {
                "\u{00A0}" | "\u{202F}" | "\u{2009}" | "\u{2007}" | "\t" => " ".to_string(),
                "\r\n" | "\r" => "\n".to_string(),
                other => other.to_string(),
            })
            .collect();
        let low = chars
            .iter()
            .map(|character| {
                let lowered = text::lowercased(character);
                let first =
                    text::characters(&lowered).first().map(|c| c.to_string()).unwrap_or_else(|| character.clone());
                if first == "ё" { "е".to_string() } else { first }
            })
            .collect();
        BankScan { chars, low }
    }

    pub fn count(&self) -> usize {
        self.chars.len()
    }

    pub fn is_letter_at(&self, index: usize) -> bool {
        character::is_letter(&self.chars[index])
    }

    pub fn is_digit(&self, index: isize) -> bool {
        if index < 0 || index as usize >= self.count() {
            return false;
        }
        is_ascii_digit_char(&self.chars[index as usize])
    }

    pub fn digit(&self, index: usize) -> bool {
        self.is_digit(index as isize)
    }

    pub fn string(&self, span: ScanSpan) -> String {
        self.chars[span.start..span.end].concat()
    }

    pub fn low_string(&self, start: usize, end: usize) -> String {
        self.low[start..end].concat()
    }

    // MARK: - Currency

    pub fn currency(&self, index: usize) -> Option<(String, usize)> {
        if index >= self.count() {
            return None;
        }
        if let Some((_, code)) = SYMBOLS.iter().find(|(symbol, _)| *symbol == self.chars[index]) {
            return Some((code.to_string(), index + 1));
        }
        if !self.is_letter_at(index) {
            return None;
        }
        if index > 0 && self.is_letter_at(index - 1) {
            return None;
        }
        let mut end = index;
        while end < self.count() && self.is_letter_at(end) && end - index < 8 {
            end += 1;
        }
        if end < self.count() && self.is_letter_at(end) {
            return None;
        }
        let word = self.low_string(index, end);
        WORDS.iter().find(|(w, _)| *w == word).map(|(_, code)| (code.to_string(), end))
    }

    // MARK: - Numbers

    pub fn number(&self, index: usize) -> Option<(Decimal, usize)> {
        if !self.digit(index) {
            return None;
        }
        let mut end = index;
        while self.digit(end) {
            end += 1;
        }
        // A space groups thousands only after a group of one to three digits: «1 250», not
        // «3230 450».
        let can_group = end - index <= 3;
        while can_group
            && end < self.count()
            && self.chars[end] == " "
            && self.digit(end + 1)
            && self.digit(end + 2)
            && self.digit(end + 3)
            && !self.digit(end + 4)
        {
            end += 4;
        }
        // «1,250.00», «1.234,56», «1 250,5»: groups of digits behind a point or a comma; the
        // rules of typed amounts say which separator means what, or that the number is none.
        while end + 1 < self.count() && (self.chars[end] == "." || self.chars[end] == ",") && self.digit(end + 1) {
            end += 1;
            while self.digit(end) {
                end += 1;
            }
        }
        let value = TypedNumber::parse(&self.chars[index..end].concat())?;
        Some((value, end))
    }

    // MARK: - Money

    pub fn label(&self, start: usize) -> Option<(MoneyLabel, ScanSpan)> {
        let mut end = start;
        while end > 0 && is_one_of(&self.low[end - 1], " :.=-–(") {
            end -= 1;
        }
        if end == 0 {
            return None;
        }
        let suffix = |words: &[&str]| -> Option<ScanSpan> {
            for word in words {
                let length = text::count(word);
                if end < length {
                    continue;
                }
                if self.low_string(end - length, end) != *word {
                    continue;
                }
                if end - length > 0 && character::is_letter(&self.low[end - length - 1]) {
                    continue;
                }
                return Some(ScanSpan { start: end - length, end: start });
            }
            None
        };
        if let Some(span) = suffix(BALANCE_LABELS) {
            return Some((MoneyLabel::Balance, span));
        }
        if let Some(span) = suffix(SECONDARY_LABELS) {
            return Some((MoneyLabel::Secondary, span));
        }
        if let Some(span) = suffix(AMOUNT_LABELS) {
            return Some((MoneyLabel::Amount, span));
        }
        None
    }

    pub fn money_hits(&self) -> Vec<MoneyHit> {
        let mut hits = Vec::new();
        let mut index = 0;
        while index < self.count() {
            if self.digit(index) {
                let glued = index > 0 && self.is_letter_at(index - 1);
                if !glued && let Some((value, end)) = self.number(index) {
                    let mut cursor = end;
                    if cursor < self.count() && self.chars[cursor] == " " {
                        cursor += 1;
                    }
                    if let Some((code, currency_end)) = self.currency(cursor)
                        && let Some(money) = Self::make_money(value, &code)
                    {
                        hits.push(self.hit(money, index, currency_end));
                        index = currency_end;
                        continue;
                    }
                }
                while self.digit(index) {
                    index += 1;
                }
                continue;
            }
            if let Some((code, after_currency)) = self.currency(index) {
                let mut cursor = after_currency;
                if cursor < self.count() && self.chars[cursor] == " " {
                    cursor += 1;
                }
                if self.digit(cursor)
                    && let Some((value, end)) = self.number(cursor)
                    && let Some(money) = Self::make_money(value, &code)
                {
                    hits.push(self.hit(money, index, end));
                    index = end;
                    continue;
                }
            }
            index += 1;
        }
        hits
    }

    fn make_money(value: Decimal, code: &str) -> Option<Money> {
        let amount = AmountE4::from_decimal(value).ok()?;
        if amount > AmountE4::INPUT_LIMIT {
            return None;
        }
        Some(Money::new(amount, CurrencyCode::new(code)))
    }

    fn hit(&self, money: Money, start: usize, end: usize) -> MoneyHit {
        let mut sign = None;
        let mut from = start;
        if start > 0 && is_one_of(&self.chars[start - 1], "+-−–—") {
            sign = Some(self.chars[start - 1].clone());
            from = start - 1;
        }
        let mut result = MoneyHit { span: ScanSpan { start: from, end }, money, sign, label: None, label_span: None };
        if let Some((label, span)) = self.label(from) {
            result.label = Some(label);
            result.label_span = Some(span);
        }
        result
    }

    // MARK: - Cards

    pub fn card_hits(&self) -> Vec<CardHit> {
        let mut hits = Vec::new();
        let mut index = 0;
        while index < self.count() {
            if !self.digit(index) || self.is_digit(index as isize - 1) {
                index += 1;
                continue;
            }
            let mut end = index;
            while self.digit(end) {
                end += 1;
            }
            let start_digits = index;
            index = end;
            if end - start_digits != 4 {
                continue;
            }
            // A bare four-digit number is an amount or a year; only a marker makes it a card.
            let mut cursor = start_digits as isize - 1;
            let mut saw_star = false;
            while cursor >= 0 {
                let character = &self.chars[cursor as usize];
                if is_one_of(character, " -№#:") {
                    cursor -= 1;
                } else if is_one_of(character, "*•·")
                    || (is_one_of(character, "xхXХ") && (cursor == 0 || !self.is_letter_at(cursor as usize - 1)))
                {
                    saw_star = true;
                    cursor -= 1;
                } else {
                    break;
                }
            }
            let mut start = (cursor + 1) as usize;
            let mut account = false;
            if cursor >= 0 && self.is_letter_at(cursor as usize) {
                let cursor = cursor as usize;
                let mut word_start = cursor;
                while word_start > 0 && self.is_letter_at(word_start - 1) {
                    word_start -= 1;
                }
                let word = self.low_string(word_start, cursor + 1);
                if CARD_WORDS.contains(&word.as_str()) {
                    start = word_start;
                } else if ACCOUNT_WORDS.contains(&word.as_str()) {
                    start = word_start;
                    account = true;
                } else if !saw_star {
                    continue;
                }
            } else if !saw_star {
                continue;
            }
            hits.push(CardHit {
                span: ScanSpan { start, end },
                last4: self.chars[start_digits..end].concat(),
                is_account: account,
            });
        }
        hits
    }

    // MARK: - Time

    pub fn time_hits(&self) -> Vec<TimeHit> {
        let mut hits = Vec::new();
        let mut index = 0;
        while index < self.count() {
            if !self.digit(index) || self.is_digit(index as isize - 1) {
                index += 1;
                continue;
            }
            let mut hour_end = index;
            while self.digit(hour_end) && hour_end - index < 2 {
                hour_end += 1;
            }
            if self.digit(hour_end)
                || hour_end >= self.count()
                || self.chars[hour_end] != ":"
                || !self.digit(hour_end + 1)
                || !self.digit(hour_end + 2)
                || self.digit(hour_end + 3)
            {
                while self.digit(index) {
                    index += 1;
                }
                continue;
            }
            let hour: i64 = self.chars[index..hour_end].concat().parse().unwrap_or(99);
            let minute: i64 = self.chars[hour_end + 1..hour_end + 3].concat().parse().unwrap_or(99);
            let mut end = hour_end + 3;
            if end + 2 < self.count()
                && self.chars[end] == ":"
                && self.digit(end + 1)
                && self.digit(end + 2)
                && !self.digit(end + 3)
            {
                end += 3;
            }
            if hour <= 23 && minute <= 59 {
                hits.push(TimeHit {
                    span: ScanSpan { start: index, end },
                    time: core_kit::kit::calendar_context::TimeOfDay::new(hour, minute),
                });
            }
            index = end;
        }
        hits
    }

    // MARK: - Words

    /// The first place the lowered text has `phrase` as a word of its own: it starts a word and,
    /// when it is short, ends one.
    pub fn find(&self, phrase: &str) -> Option<ScanSpan> {
        let target = text::characters(phrase);
        if target.is_empty() || target.len() > self.count() {
            return None;
        }
        let mut start = 0;
        while start + target.len() <= self.count() {
            if self.low[start] == target[0]
                && (start == 0 || !character::is_letter(&self.low[start - 1]))
                && self.low[start..start + target.len()].iter().zip(&target).all(|(a, b)| a == b)
            {
                let end = start + target.len();
                if target.len() > 4 || end == self.count() || !character::is_letter(&self.low[end]) {
                    return Some(ScanSpan { start, end });
                }
            }
            start += 1;
        }
        None
    }
}
