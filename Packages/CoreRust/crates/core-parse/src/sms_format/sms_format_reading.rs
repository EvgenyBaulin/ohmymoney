//! A format applied to a text: the groups of its pattern read as the columns say.

use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::kit::character;
use core_kit::kit::text;
use core_kit::{AmountE4, CurrencyCode, DateOnly, Money};

use super::format::{SmsColumn, SmsFormat};
use crate::quick_entry::bank_merchants::BankMerchants;
use crate::quick_entry::bank_message::{BankBrand, BankMessage, BankOperation};
use crate::wide_decimal::WideDecimal;
use core_regex::Regex;

/// What a format read off a text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SmsFormatReading {
    pub format_id: String,
    pub bank: BankBrand,
    pub operation: Option<BankOperation>,
    pub money: Option<Money>,
    pub fee: Option<Money>,
    pub cashback: Option<Money>,
    pub balance: Option<Money>,
    pub available_balance: Option<Money>,
    pub merchant: Option<String>,
    pub comment: Option<String>,
    pub day: Option<DateOnly>,
    pub time: Option<TimeOfDay>,
    pub mcc: Option<i64>,
    pub syncid: Option<String>,
    pub card_last4: Option<String>,
    pub is_account_digits: bool,
}

impl SmsFormatReading {
    pub fn new(format_id: &str, bank: BankBrand) -> Self {
        SmsFormatReading {
            format_id: format_id.into(),
            bank,
            operation: None,
            money: None,
            fee: None,
            cashback: None,
            balance: None,
            available_balance: None,
            merchant: None,
            comment: None,
            day: None,
            time: None,
            mcc: None,
            syncid: None,
            card_last4: None,
            is_account_digits: false,
        }
    }

    /// A reading without money or an operation tells something (a code, a notice), it records
    /// nothing.
    pub fn is_informational(&self) -> bool {
        self.money.is_none() || self.operation.is_none()
    }

    pub fn message(&self, source: &str) -> Option<BankMessage> {
        let (operation, money) = (self.operation?, self.money.clone()?);
        let mut message = BankMessage::new(operation, money);
        message.bank = self.bank;
        message.merchant = self.merchant.clone();
        message.card_last4 = self.card_last4.clone();
        message.is_account_digits = self.is_account_digits;
        message.balance = self.balance.clone();
        message.time = self.time;
        message.day = self.day;
        message.source = text::trimmed(source).to_string();
        message.fee = self.fee.clone();
        message.cashback = self.cashback.clone();
        message.available_balance = self.available_balance.clone();
        message.mcc = self.mcc;
        message.syncid = self.syncid.clone();
        message.comment = self.comment.clone();
        message.format_id = Some(self.format_id.clone());
        Some(message)
    }
}

/// The column a text could not be read in.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SmsUnreadable {
    pub column: String,
}

/// A format with its pattern compiled; `None` from `new` for a pattern that does not compile.
#[derive(Debug, Clone)]
pub struct SmsCompiledFormat {
    pub format: SmsFormat,
    regex: Regex,
}

impl SmsCompiledFormat {
    pub fn new(format: SmsFormat) -> Option<Self> {
        let regex = Regex::new(&format.pattern, false).ok()?;
        Some(SmsCompiledFormat { format, regex })
    }

    pub fn group_count(&self) -> usize {
        self.regex.group_count()
    }

    pub fn matches(&self, text: &str) -> bool {
        self.regex.is_match(text)
    }

    /// `None` when the pattern does not match; a failure names the column that did not read.
    pub fn read(
        &self,
        source: &str,
        default_currency: &CurrencyCode,
        today: Option<DateOnly>,
    ) -> Option<Result<SmsFormatReading, SmsUnreadable>> {
        let found = self.regex.first_match(source)?;
        let mut groups: Vec<(SmsColumn, String)> = Vec::new();
        for (index, column) in self.format.columns.iter().enumerate() {
            if *column == SmsColumn::Skip {
                continue;
            }
            let Some(value) = found.group(index + 1, source) else { continue };
            let value = text::trimmed(value);
            if !value.is_empty() {
                groups.push((column.clone(), value.to_string()));
            }
        }
        Some(Self::reading(&groups, &self.format, default_currency, today))
    }

    pub(crate) fn tidy_place(raw: &str) -> String {
        let mut place = raw.trim_matches(|c: char| " ,:;-–—\"'«»".contains(c)).to_string();
        if place.ends_with('.') {
            let words: Vec<&str> = place.split(' ').filter(|w| !w.is_empty()).collect();
            let initial = words.len() > 1
                && words.last().is_some_and(|last| {
                    text::count(last) == 2 && text::characters(last).first().is_some_and(|c| character::is_uppercase(c))
                });
            if !initial {
                place.pop();
            }
        }
        place
    }

    fn reading(
        groups: &[(SmsColumn, String)],
        format: &SmsFormat,
        default_currency: &CurrencyCode,
        today: Option<DateOnly>,
    ) -> Result<SmsFormatReading, SmsUnreadable> {
        let value = |column: &SmsColumn| groups.iter().find(|(c, _)| c == column).map(|(_, v)| v.as_str());
        let unreadable = |column: SmsColumn| SmsUnreadable { column: column.name() };
        let mut instrument = default_currency.clone();
        if let Some(text) = value(&SmsColumn::Instrument) {
            instrument = SmsFormatNumbers::currency(text).ok_or_else(|| unreadable(SmsColumn::Instrument))?;
        }
        let mut op_instrument = instrument.clone();
        if let Some(text) = value(&SmsColumn::OpInstrument) {
            op_instrument = SmsFormatNumbers::currency(text).ok_or_else(|| unreadable(SmsColumn::OpInstrument))?;
        }
        let mut failed: Option<SmsUnreadable> = None;
        let mut amount = |column: SmsColumn, currency: &CurrencyCode| -> Option<Money> {
            let text = value(&column)?;
            match SmsFormatNumbers::amount(text) {
                Some(amount) => Some(Money::new(amount, currency.clone())),
                None => {
                    failed.get_or_insert(SmsUnreadable { column: column.name() });
                    None
                }
            }
        };
        let outcome = amount(SmsColumn::Outcome, &instrument);
        let income = amount(SmsColumn::Income, &instrument);
        let op_outcome = amount(SmsColumn::OpOutcome, &op_instrument);
        let op_income = amount(SmsColumn::OpIncome, &op_instrument);
        let mut fee = amount(SmsColumn::Fee, &instrument);
        let mut cashback = amount(SmsColumn::Cashback, &instrument);
        let balance = amount(SmsColumn::Balance, &instrument);
        let available_balance = amount(SmsColumn::AvailableBalance, &instrument);
        if let Some(failed) = failed {
            return Err(failed);
        }
        let mut reading = SmsFormatReading::new(&format.id, format.bank);
        reading.balance = balance;
        reading.available_balance = available_balance;
        reading.merchant = value(&SmsColumn::Payee).map(|payee| {
            let tidied = Self::tidy_place(payee);
            BankMerchants::cleaned(&tidied).unwrap_or(tidied)
        });
        reading.comment = value(&SmsColumn::Comment).map(String::from);
        reading.syncid = value(&SmsColumn::Syncid).map(String::from);
        if let Some(text) = value(&SmsColumn::Mcc) {
            let digits: String = text::characters(text).into_iter().filter(|c| character::is_number(c)).collect();
            let mcc =
                parse_int(&digits).filter(|m| (0..=9999).contains(m)).ok_or_else(|| unreadable(SmsColumn::Mcc))?;
            reading.mcc = Some(mcc);
        }
        for column in [SmsColumn::Card, SmsColumn::Account] {
            let Some(text) = value(&column) else { continue };
            let digits: Vec<&str> = text::characters(text).into_iter().filter(|c| character::is_number(c)).collect();
            if digits.len() < 4 {
                return Err(unreadable(column));
            }
            reading.card_last4 = Some(digits[digits.len() - 4..].concat());
            reading.is_account_digits = column == SmsColumn::Account;
        }
        if let Some(text) = value(&SmsColumn::Time) {
            reading.time = Some(SmsFormatNumbers::clock(text).ok_or_else(|| unreadable(SmsColumn::Time))?);
        }
        for (column, text) in groups {
            let SmsColumn::Date(pattern) = column else { continue };
            let (day, time) =
                SmsFormatNumbers::date(text, pattern, today).ok_or_else(|| SmsUnreadable { column: column.name() })?;
            reading.day = day.or(reading.day);
            reading.time = time.or(reading.time);
        }
        // What moved: the operation's own figure first, else the account's.
        let mut moved = [&op_outcome, &op_income, &outcome, &income].into_iter().find_map(|m| m.clone());
        let mut inferred = if op_outcome.is_some() || outcome.is_some() { Some(BankOperation::Purchase) } else { None };
        if inferred.is_none() && (op_income.is_some() || income.is_some()) {
            inferred = Some(BankOperation::Income);
        }
        // A fee or a cashback is the operation itself when nothing else moved.
        if moved.is_none()
            && let Some(paid) = fee.take()
        {
            moved = Some(paid);
            inferred = Some(BankOperation::Fee);
        } else if moved.is_none()
            && let Some(came) = cashback.take()
        {
            moved = Some(came);
            inferred = Some(BankOperation::Income);
        }
        reading.fee = fee;
        reading.cashback = cashback;
        if let Some(found) = moved
            && found.amount > AmountE4::ZERO
        {
            reading.money = Some(found);
            reading.operation = format.operation.or(inferred);
        }
        if format.is_informational() {
            reading.operation = None;
        }
        Ok(reading)
    }
}

impl SmsFormat {
    pub fn read(
        &self,
        text: &str,
        default_currency: &CurrencyCode,
        today: Option<DateOnly>,
    ) -> Option<Result<SmsFormatReading, SmsUnreadable>> {
        SmsCompiledFormat::new(self.clone())?.read(text, default_currency, today)
    }
}

/// Swift's `Int(String)`: an optional sign and ASCII digits, nothing else.
fn parse_int(text: &str) -> Option<i64> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// The numbers, currencies, clocks and dates of a format's groups.
pub struct SmsFormatNumbers;

impl SmsFormatNumbers {
    pub fn amount(raw: &str) -> Option<AmountE4> {
        let mut chars: Vec<&str> =
            text::characters(raw).into_iter().filter(|c| !character::is_whitespace(c) && *c != "\u{202F}").collect();
        while let Some(first) = chars.first() {
            let sign = crate::quick_entry::bank_scan::is_one_of(first, "+-−–");
            if sign || (!character::is_number(first) && *first != "." && *first != ",") {
                chars.remove(0);
            } else {
                break;
            }
        }
        while chars.last().is_some_and(|last| !character::is_number(last)) {
            chars.pop();
        }
        if chars.is_empty() {
            return None;
        }
        let marks: Vec<&str> = chars.iter().copied().filter(|c| *c == "." || *c == ",").collect();
        let mut normal: Vec<&str> = chars.clone();
        if let Some(decimal_mark) = marks.last().copied() {
            // The same mark twice or more is grouping («1.250.000»); a single one, or the last of
            // two kinds, is the decimal point.
            let grouping = marks.len() > 1 && marks.iter().all(|m| *m == decimal_mark);
            if grouping {
                normal = chars.iter().copied().filter(|c| *c != decimal_mark).collect();
            } else {
                let cut = chars.iter().rposition(|c| *c == decimal_mark).unwrap_or(chars.len());
                normal = chars[..cut].iter().copied().filter(|c| *c != "." && *c != ",").collect();
                normal.push(".");
                normal.extend_from_slice(&chars[cut + 1..]);
            }
        }
        if !normal.iter().all(|c| character::is_number(c) || *c == ".") {
            return None;
        }
        let units = Self::decimal_string_units(&normal.concat())?;
        let amount = AmountE4::new(i64::try_from(units).ok()?);
        if amount > AmountE4::INPUT_LIMIT {
            return None;
        }
        Some(amount)
    }

    /// `Decimal(string:)` of digits with one point, in units of 1/10000 rounded half away from
    /// zero: it reads the leading digits and point it can and leaves the rest, as Foundation's
    /// scanner does.
    fn decimal_string_units(text: &str) -> Option<i128> {
        let mut integer = String::new();
        let mut fraction = String::new();
        let mut seen_point = false;
        for c in text.chars() {
            match c {
                '0'..='9' if seen_point => fraction.push(c),
                '0'..='9' => integer.push(c),
                '.' if !seen_point => seen_point = true,
                _ => break,
            }
        }
        if integer.is_empty() && fraction.is_empty() {
            return None;
        }
        WideDecimal::from_digits(false, &integer, &fraction)?.units(4)
    }

    pub fn currency(raw: &str) -> Option<CurrencyCode> {
        let trimmed = text::trimmed(raw);
        let symbols: &[(&str, &str)] = &[
            ("₽", "RUB"),
            ("$", "USD"),
            ("€", "EUR"),
            ("£", "GBP"),
            ("₸", "KZT"),
            ("₾", "GEL"),
            ("₺", "TRY"),
            ("р", "RUB"),
            ("р.", "RUB"),
            ("руб", "RUB"),
            ("руб.", "RUB"),
            ("rur", "RUB"),
        ];
        let lowered = text::lowercased(trimmed);
        let lookup = |key: &str| symbols.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
        if let Some(code) = lookup(&lowered).or_else(|| lookup(trimmed)) {
            return Some(CurrencyCode::new(code));
        }
        let characters = text::characters(trimmed);
        if characters.len() != 3 || !characters.iter().all(|c| character::is_letter(c) && character::is_ascii(c)) {
            return None;
        }
        Some(CurrencyCode::new(trimmed))
    }

    pub fn clock(raw: &str) -> Option<TimeOfDay> {
        let parts: Vec<Option<i64>> = raw.split(':').filter(|p| !p.is_empty()).map(parse_int).collect();
        if parts.len() < 2 {
            return None;
        }
        let (hour, minute) = (parts[0]?, parts[1]?);
        if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) {
            return None;
        }
        Some(TimeOfDay::new(hour, minute))
    }

    pub fn is_valid_date_pattern(pattern: &str) -> bool {
        let chars = text::characters(pattern);
        let mut tokens = 0;
        let mut index = 0;
        while index < chars.len() {
            let current = chars[index];
            if character::is_letter(current) {
                if !["y", "M", "d", "H", "m", "s"].contains(&current) {
                    return false;
                }
                let mut end = index;
                while end < chars.len() && chars[end] == current {
                    end += 1;
                }
                let length = end - index;
                let fits = if current == "y" { length == 2 || length == 4 } else { length == 2 };
                if !fits {
                    return false;
                }
                tokens += 1;
                index = end;
            } else {
                index += 1;
            }
        }
        tokens > 0
    }

    pub fn date(raw: &str, pattern: &str, today: Option<DateOnly>) -> Option<(Option<DateOnly>, Option<TimeOfDay>)> {
        if !Self::is_valid_date_pattern(pattern) {
            return None;
        }
        let source = text::characters(raw);
        let chars = text::characters(pattern);
        let mut cursor = 0;
        let (mut year, mut month, mut day, mut hour, mut minute) = (None, None, None, None, None);
        let mut index = 0;
        while index < chars.len() {
            let current = chars[index];
            if !character::is_letter(current) {
                if cursor >= source.len() || source[cursor] != current {
                    return None;
                }
                cursor += 1;
                index += 1;
                continue;
            }
            let mut length = 0;
            while index + length < chars.len() && chars[index + length] == current {
                length += 1;
            }
            if cursor + length > source.len() {
                return None;
            }
            let piece = &source[cursor..cursor + length];
            if !piece.iter().all(|c| character::is_number(c)) {
                return None;
            }
            let number = parse_int(&piece.concat())?;
            cursor += length;
            index += length;
            match current {
                "y" => year = Some(if length == 2 { 2000 + number } else { number }),
                "M" => month = Some(number),
                "d" => day = Some(number),
                "H" => hour = Some(number),
                "m" => minute = Some(number),
                _ => {}
            }
        }
        let mut result = (None, None);
        if let (Some(hour), Some(minute)) = (hour, minute) {
            if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) {
                return None;
            }
            result.1 = Some(TimeOfDay::new(hour, minute));
        }
        if let (Some(month), Some(day)) = (month, day) {
            if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
                return None;
            }
            if let Some(resolved) = year.or(today.map(|t| t.year)) {
                result.0 = Some(DateOnly::new(resolved, month, day));
            }
        }
        Some(result)
    }
}
