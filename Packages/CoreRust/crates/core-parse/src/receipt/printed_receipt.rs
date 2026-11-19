//! A receipt photographed or scanned, read from its recognised lines: a fiscal receipt with its
//! numbers, a card slip, a bill (refused: it is not a payment) or another paper with a total and
//! a moment.

use std::collections::HashSet;
use std::sync::LazyLock;

use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::kit::character;
use core_kit::kit::text;
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, MonthKey};

use super::receipt_qr::{ReceiptOperation, ReceiptQR};
use crate::wide_decimal::WideDecimal;
use core_regex::Regex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaperKind {
    Fiscal,
    Slip,
    Bill,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PrintedReceipt {
    pub kind: PaperKind,
    pub receipt: ReceiptQR,
    /// The fiscal numbers were printed but did not read as valid ones.
    pub numbers_rejected: bool,
    pub merchant: Option<String>,
}

/// A line the text recognizer read, with how sure it was.
#[derive(Debug, Clone, PartialEq)]
pub struct RecognizedLine {
    pub text: String,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PrintedReading {
    Receipt(PrintedReceipt),
    Bill,
    Nothing,
}

struct Entry {
    text: String,
    folded: String,
    confidence: Option<f32>,
}

pub struct PrintedReceiptReader;

const HEADER_LINES: usize = 5;
const NOT_A_NAME: &[&str] = &[
    "receipt",
    "check",
    "cheque",
    "invoice",
    "tax",
    "vat",
    "fiscal",
    "cashier",
    "date",
    "time",
    "total",
    "subtotal",
    "thank",
    "thanks",
    "welcome",
    "tel",
    "phone",
    "чек",
    "кассовый",
    "касса",
    "кассир",
    "итог",
    "итого",
    "tarix",
    "vaxt",
    "cemi",
    "qebz",
    "voen",
];
const SLIP_MARKERS: &[&str] = &[
    "rrn",
    "auth",
    "authcode",
    "terminal",
    "tid",
    "mid",
    "approved",
    "одобрено",
    "visa",
    "mastercard",
    "customer",
    "cardholder",
    "contactless",
    "терминал",
    "авторизации",
    "approval",
];
const BILL_MARKERS: &[&str] = &["счет", "bill", "hesab", "hesabi", "чаевые", "gratuity", "invoice"];
const STRONG_TOTALS: &[&str] = &["итог", "итого", "total", "всего", "cemi", "cemi:"];
const WEAK_TOTALS: &[&str] = &["сумма", "amount", "sale", "продажа", "mebleg", "sum"];
const NOT_A_TOTAL: &[&str] =
    &["ндс", "nds", "vat", "edv", "tax", "налог", "vergi", "сдача", "change", "cashback", "tip", "чаевые"];

static AMOUNT: LazyLock<Regex> =
    LazyLock::new(|| Regex::known(r"\d{1,3}(?:[ \x{00A0}'.,]\d{3})+(?:[.,]\d{1,4})?(?![\d])|\d+(?:[.,]\d{1,4})?"));
static DAYS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::known(r"(?<!\d)(?:(\d{4})[-./](\d{1,2})[-./](\d{1,2})|(\d{1,2})[-./](\d{1,2})[-./](\d{4}|\d{2}))(?!\d)")
});
static TIMES: LazyLock<Regex> =
    LazyLock::new(|| Regex::known(r"(?<![\d:])([01]?\d|2[0-3]):([0-5]\d)(?::([0-5]\d))?(?![\d])"));

fn currency_marks() -> [(&'static str, CurrencyCode); 17] {
    [
        ("₽", CurrencyCode::rub()),
        ("rub", CurrencyCode::rub()),
        ("руб", CurrencyCode::rub()),
        ("azn", CurrencyCode::new("AZN")),
        ("₼", CurrencyCode::new("AZN")),
        ("manat", CurrencyCode::new("AZN")),
        ("usd", CurrencyCode::usd()),
        ("$", CurrencyCode::usd()),
        ("eur", CurrencyCode::new("EUR")),
        ("€", CurrencyCode::new("EUR")),
        ("try", CurrencyCode::new("TRY")),
        ("₺", CurrencyCode::new("TRY")),
        ("gel", CurrencyCode::new("GEL")),
        ("₾", CurrencyCode::new("GEL")),
        ("aed", CurrencyCode::new("AED")),
        ("kzt", CurrencyCode::new("KZT")),
        ("₸", CurrencyCode::new("KZT")),
    ]
}

fn is_ascii_number(c: &str) -> bool {
    character::is_ascii(c) && character::is_number(c)
}

/// Swift's `Int(String)` of a group the pattern made of digits.
fn int(text: Option<&str>) -> Option<i64> {
    let text = text?;
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

impl PrintedReceiptReader {
    /// How sure the recognizer has to be of the lines for the shop's name to be taken from them.
    pub const MERCHANT_CONFIDENCE: f32 = 0.8;

    pub fn read_lines(lines: &[&str]) -> PrintedReading {
        Self::read(lines.iter().map(|l| (l.to_string(), None)).collect())
    }

    pub fn read_recognized(recognized: &[RecognizedLine]) -> PrintedReading {
        Self::read(recognized.iter().map(|l| (l.text.clone(), Some(l.confidence))).collect())
    }

    fn read(raw: Vec<(String, Option<f32>)>) -> PrintedReading {
        let entries: Vec<Entry> = raw
            .into_iter()
            .map(|(text, confidence)| Entry { folded: Self::fold(&text), text, confidence })
            .filter(|e| !e.folded.is_empty())
            .collect();
        let lines: Vec<String> = entries.iter().map(|e| e.folded.clone()).collect();
        if lines.is_empty() {
            return PrintedReading::Nothing;
        }
        let drive = Self::fiscal_value(&["фн"], &lines);
        let document = Self::fiscal_value(&["фд"], &lines);
        let sign = Self::fiscal_value(&["фпд", "фп"], &lines);
        let named_numbers = [&drive, &document, &sign].iter().filter(|v| v.is_some()).count();
        let kind = if named_numbers >= 2 || (named_numbers >= 1 && lines.iter().any(|l| l.contains("кассовый чек")))
        {
            PaperKind::Fiscal
        } else if Self::markers(SLIP_MARKERS, &lines) >= 2 {
            PaperKind::Slip
        } else if Self::markers(BILL_MARKERS, &lines) >= 1 {
            return PrintedReading::Bill;
        } else {
            PaperKind::Other
        };
        let (Some((total, total_currency)), Some((day, time, second))) =
            (Self::total(&lines, kind), Self::moment(&lines))
        else {
            return PrintedReading::Nothing;
        };
        let mut numbers = None;
        let mut rejected = false;
        if kind == PaperKind::Fiscal {
            numbers = Self::valid_numbers(drive, document, sign);
            rejected = numbers.is_none();
        }
        let operation = if lines.iter().any(|l| l.contains("возврат прихода")) {
            ReceiptOperation::SaleReturn
        } else if lines.iter().any(|l| l.contains("возврат расхода")) {
            ReceiptOperation::PayoutReturn
        } else {
            ReceiptOperation::Sale
        };
        let (fiscal_drive, document_number, fiscal_sign) = match numbers {
            Some((d, n, s)) => (Some(d), Some(n), Some(s)),
            None => (None, None, None),
        };
        let receipt = ReceiptQR {
            second,
            operation,
            fiscal_drive,
            document_number,
            fiscal_sign,
            currency: total_currency.or_else(|| Self::currency(&lines)).unwrap_or_else(CurrencyCode::rub),
            ..ReceiptQR::new(day, time, total)
        };
        let merchant = if kind == PaperKind::Other { Self::merchant(&entries) } else { None };
        PrintedReading::Receipt(PrintedReceipt { kind, receipt, numbers_rejected: rejected, merchant })
    }

    // MARK: Shop

    /// The shop's name is a confidence-weighted guess: only from lines the recognizer was sure of.
    #[allow(clippy::float_arithmetic)] // the recognizer's confidence, not money
    fn merchant(entries: &[Entry]) -> Option<String> {
        let known: Vec<f32> = entries.iter().filter_map(|e| e.confidence).collect();
        if known.len() != entries.len() || known.iter().sum::<f32>() / (known.len() as f32) < Self::MERCHANT_CONFIDENCE
        {
            return None;
        }
        for entry in entries.iter().take(HEADER_LINES) {
            let trimmed = text::trimmed_spaces(&entry.text);
            let characters = text::characters(trimmed);
            let letters = characters.iter().filter(|c| character::is_letter(c)).count();
            let visible = characters.iter().filter(|c| !character::is_whitespace(c)).count();
            let words: HashSet<String> = Self::words(&entry.folded).into_iter().collect();
            // At least seven letters in ten visible characters, as `Float(letters) / Float(visible)
            // >= 0.7` reads for these lengths.
            if letters < 3
                || 10 * letters < 7 * visible.max(1)
                || characters.len() > 60
                || NOT_A_NAME.iter().any(|w| words.contains(*w))
                || !Self::days(&entry.folded).is_empty()
                || !Self::times(&entry.folded).is_empty()
            {
                continue;
            }
            // The first name-like line decides: a dim one means the shop was not read well.
            return if entry.confidence.unwrap_or(0.0) >= Self::MERCHANT_CONFIDENCE {
                Some(trimmed.to_string())
            } else {
                None
            };
        }
        None
    }

    // MARK: Folding

    /// Lower case without accents, «ə» and «ı» as «e» and «i»: the receipts of Azerbaijan read as
    /// their keyboards type them.
    pub fn fold(source: &str) -> String {
        let folded = text::folded(source).replace('ə', "e").replace('ı', "i");
        text::trimmed_spaces(&folded).to_string()
    }

    fn words(line: &str) -> Vec<String> {
        text::split_where(line, |c| !character::is_letter(c), usize::MAX, true).into_iter().map(String::from).collect()
    }

    fn markers(list: &[&str], lines: &[String]) -> usize {
        let present: HashSet<String> = lines.iter().flat_map(|l| Self::words(l)).collect();
        list.iter().filter(|w| present.contains(**w)).count()
    }

    // MARK: Fiscal numbers

    /// The digits after a label such as «ФН» (the paper writes them with spaces and the camera
    /// reads a zero as the letter O now and then).
    fn fiscal_value(labels: &[&str], lines: &[String]) -> Option<String> {
        let pattern = format!(r"(?:^|[^\p{{L}}])(?:{})[\s:№#.=-]*([0-9oо][0-9oо \x{{00A0}}]*)", labels.join("|"));
        let expression = Regex::new(&pattern, false).ok()?;
        for line in lines {
            let Some(found) = expression.first_match(line) else { continue };
            let Some(captured) = found.group(1, line) else { continue };
            let digits: String = text::characters(captured)
                .into_iter()
                .filter_map(|c| match c {
                    "o" | "о" => Some("0"),
                    digit if is_ascii_number(digit) => Some(digit),
                    _ => None,
                })
                .collect();
            if !digits.is_empty() {
                return Some(digits);
            }
        }
        None
    }

    fn valid_numbers(
        drive: Option<String>,
        document: Option<String>,
        sign: Option<String>,
    ) -> Option<(String, String, String)> {
        let (drive, document, sign) = (drive?, document?, sign?);
        if text::count(&drive) != 16
            || !(1..=10).contains(&text::count(&document))
            || !(1..=10).contains(&text::count(&sign))
        {
            return None;
        }
        Some((drive, document, sign))
    }

    // MARK: Total

    fn total(lines: &[String], kind: PaperKind) -> Option<(AmountE4, Option<CurrencyCode>)> {
        // A slip says «sale» or «amount»; a «total» beside it is the bill's, not what was paid.
        let tiers = if kind == PaperKind::Slip { [WEAK_TOTALS, STRONG_TOTALS] } else { [STRONG_TOTALS, WEAK_TOTALS] };
        for tier in tiers {
            for (index, line) in lines.iter().enumerate() {
                let present: HashSet<String> = Self::words(line).into_iter().collect();
                let labelled =
                    tier.iter().any(|w| present.contains(*w)) || (tier == STRONG_TOTALS && line.contains("к оплате"));
                if !labelled || NOT_A_TOTAL.iter().any(|w| present.contains(*w)) {
                    continue;
                }
                // The sum is on the next line only when this one has no digits at all.
                let has_digits = text::characters(line).iter().any(|c| is_ascii_number(c));
                let mut candidates = vec![line];
                if !has_digits && index + 1 < lines.len() {
                    candidates.push(&lines[index + 1]);
                }
                for candidate in candidates {
                    if let Some(amount) = Self::amount(candidate) {
                        let currency = Self::currency(std::slice::from_ref(candidate))
                            .or_else(|| Self::currency(std::slice::from_ref(line)));
                        return Some((amount, currency));
                    }
                }
            }
        }
        None
    }

    fn amount(line: &str) -> Option<AmountE4> {
        let parsed: Vec<(AmountE4, bool)> =
            AMOUNT.matches(line).into_iter().filter_map(|m| Self::parse_sum(&line[m.range()])).collect();
        if let Some(with_decimals) = parsed.iter().rev().find(|p| p.1) {
            return Some(with_decimals.0);
        }
        if Self::currency(&[line.to_string()]).is_some() { parsed.last().map(|p| p.0) } else { None }
    }

    /// A printed sum: a three-digit tail after the last point or comma groups thousands, any
    /// other tail is the fraction.
    pub fn parse_sum(token: &str) -> Option<(AmountE4, bool)> {
        let cleaned = token.replace('\u{00A0}', " ");
        let mut integer = cleaned.clone();
        let mut fraction = String::new();
        if let Some(split) = cleaned.rfind(['.', ',']) {
            let tail = &cleaned[split + 1..];
            if text::count(tail) != 3 {
                integer = cleaned[..split].to_string();
                fraction = tail.to_string();
            }
        }
        let integer: String = text::characters(&integer).into_iter().filter(|c| is_ascii_number(c)).collect();
        if integer.is_empty() || !fraction.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let units = WideDecimal::from_digits(false, &integer, &fraction)?.units(4)?;
        let amount = AmountE4::new(i64::try_from(units).ok()?);
        if amount.raw <= 0 || amount > AmountE4::INPUT_LIMIT {
            return None;
        }
        Some((amount, !fraction.is_empty()))
    }

    // MARK: Currency

    fn currency(lines: &[String]) -> Option<CurrencyCode> {
        for line in lines {
            let present: HashSet<String> = Self::words(line).into_iter().collect();
            for (mark, code) in currency_marks() {
                let by_substring = text::count(mark) <= 1 || mark == "руб";
                if (by_substring && line.contains(mark)) || (!by_substring && present.contains(mark)) {
                    return Some(code);
                }
            }
        }
        None
    }

    // MARK: Moment

    fn moment(lines: &[String]) -> Option<(DateOnly, TimeOfDay, Option<i64>)> {
        let mut first_day = None;
        let mut first_time = None;
        for line in lines {
            let day = Self::days(line).first().copied();
            let time = Self::times(line).first().copied();
            if let (Some(day), Some(time)) = (day, time) {
                return Some((day, time.0, time.1));
            }
            first_day = first_day.or(day);
            first_time = first_time.or(time);
        }
        let (day, time) = (first_day?, first_time?);
        Some((day, time.0, time.1))
    }

    fn days(line: &str) -> Vec<DateOnly> {
        DAYS.matches(line)
            .into_iter()
            .filter_map(|found| {
                let group = |i: usize| int(found.group(i, line));
                let (year, month, day_number);
                if let Some(first) = group(1) {
                    (year, month, day_number) = (Some(first), group(2), group(3));
                } else {
                    let (first, second) = (group(4), group(5));
                    year = group(6).map(|y| if y < 100 { 2000 + y } else { y });
                    // Day first, as in every country read here; month first only when it cannot be
                    // a month.
                    match (first, second) {
                        (Some(f), Some(s)) if s > 12 && f <= 12 => (month, day_number) = (first, second),
                        _ => (day_number, month) = (first, second),
                    }
                }
                let (year, month, day_number) = (year?, month?, day_number?);
                if !(2000..=2100).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day_number) {
                    return None;
                }
                let valid = day_number <= CalendarContext::utc().days_in_month(MonthKey::new(year, month));
                valid.then(|| DateOnly::new(year, month, day_number))
            })
            .collect()
    }

    fn times(line: &str) -> Vec<(TimeOfDay, Option<i64>)> {
        TIMES
            .matches(line)
            .into_iter()
            .filter_map(|found| {
                let group = |i: usize| int(found.group(i, line));
                Some((TimeOfDay::new(group(1)?, group(2)?), group(3)))
            })
            .collect()
    }
}
