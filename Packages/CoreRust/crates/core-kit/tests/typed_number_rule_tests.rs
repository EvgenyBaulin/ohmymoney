//! Port of TypedNumberRuleTests.swift — typed numbers against a plain model of their rule.
#![allow(non_snake_case)]

mod common;

use common::dec;
use core_kit::kit::decimal_math as DecimalMath;
use core_kit::kit::number_text::{NumberStyle, NumberText};
use core_kit::kit::typed_number::TypedNumber;
use core_kit::{AmountE4, Decimal};

// The whole table of the rule

#[test]
fn readsEveryShape() {
    let rows: &[(&str, Option<&str>, Option<&str>)] = &[
        // One comma, thousands: one to three digits before, exactly three after.
        ("1,000", Some("1000"), Some("1,000")),
        ("9,999", Some("9999"), Some("9,999")),
        ("10,000", Some("10000"), Some("10,000")),
        ("999,999", Some("999999"), Some("999,999")),
        ("-12,345", Some("-12345"), Some("-12,345")),
        ("+100,200", Some("100200"), Some("100,200")),
        // One comma, decimal: a leading zero, four digits before, or not three after.
        ("0,001", Some("0.001"), Some("0.001")),
        ("00,500", Some("0.5"), Some("0.500")),
        ("01,500", Some("1.5"), Some("1.500")),
        ("1000,500", Some("1000.5"), Some("1,000.500")),
        ("1,5", Some("1.5"), Some("1.5")),
        ("1,05", Some("1.05"), Some("1.05")),
        ("12,3456", Some("12.3456"), Some("12.3456")),
        ("123,4567", Some("123.4567"), Some("123.4567")),
        (",500", Some("0.5"), Some("0.500")),
        (",05", Some("0.05"), Some("0.05")),
        // One point: always decimal, whatever stands around it.
        ("1.000", Some("1"), Some("1.000")),
        ("999.999", Some("999.999"), Some("999.999")),
        ("0.5", Some("0.5"), Some("0.5")),
        (".25", Some("0.25"), Some("0.25")),
        ("12345.6789", Some("12345.6789"), Some("12,345.6789")),
        // A separator written twice or more groups thousands.
        ("1,000,000", Some("1000000"), Some("1,000,000")),
        ("1.000.000", Some("1000000"), Some("1,000,000")),
        ("12,345,678,901", Some("12345678901"), Some("12,345,678,901")),
        // Both kinds: the rightmost is decimal and written once.
        ("1.000,5", Some("1000.5"), Some("1,000.5")),
        ("1,000.5", Some("1000.5"), Some("1,000.5")),
        ("1.000.000,01", Some("1000000.01"), Some("1,000,000.01")),
        ("1,000,000.01", Some("1000000.01"), Some("1,000,000.01")),
        ("1.234,567", Some("1234.567"), Some("1,234.567")),
        ("1,234.567", Some("1234.567"), Some("1,234.567")),
        // Spaces group thousands before the decimal part.
        ("1 000", Some("1000"), Some("1,000")),
        ("12 345 678", Some("12345678"), Some("12,345,678")),
        ("1 000,5", Some("1000.5"), Some("1,000.5")),
        ("1 000.5", Some("1000.5"), Some("1,000.5")),
        ("1\u{00A0}000\u{00A0}000,25", Some("1000000.25"), Some("1,000,000.25")),
        ("1 234.567.890", Some("1234567890"), Some("1,234,567,890")),
        // With spaces taken out, four digits stand before the comma: it is decimal.
        ("1 234,567", Some("1234.567"), Some("1,234.567")),
        // Signs, and spaces around the number.
        ("\u{2212}1,000", Some("-1000"), Some("-1,000")),
        ("  -0,5  ", Some("-0.5"), Some("-0.5")),
        ("\t250\n", Some("250"), Some("250")),
    ];
    let refused = [
        "1,00,000",
        "1,0000,000",
        "1.00.000",
        "1,000,00",
        "1.000,000,5",
        "1,000.000.5",
        "1.2.3,4",
        ",000,000",
        "1,,000",
        "1..000",
        "1 000 00",
        "1 0000",
        "1,5 000",
        "1.5 000",
        "1 000,5 000",
        "- 5",
        "--5",
        "+-5",
        "5-",
        "1e5",
        "0x10",
        "\u{0661}\u{0662}",
        "\u{00BD}",
        "12\u{00B3}",
        ".",
        ",",
        ",.",
        "+",
        "\u{2212}",
        " ",
        "1 ,000",
        "1, 000",
    ];
    for (text, value, canonical) in rows {
        let read = TypedNumber::read(text).unwrap_or_else(|| panic!("«{text}» is one number"));
        assert_eq!(read.value, dec(value.unwrap()), "«{text}»");
        assert_eq!(Some(read.canonical().as_str()), *canonical, "«{text}»");
    }
    for text in refused {
        assert!(TypedNumber::read(text).is_none(), "«{text}» is not one number");
    }
}

// Against the plain model

fn model_pair(text: &str) -> (Option<Decimal>, Option<String>) {
    let model = TypedRule::read(text);
    (model.as_ref().map(|m| m.value), model.map(|m| m.canonical))
}

fn reading_pair(text: &str) -> (Option<Decimal>, Option<String>) {
    let reading = TypedNumber::read(text);
    (reading.as_ref().map(|r| r.value), reading.map(|r| r.canonical()))
}

#[test]
fn randomStringsAgreeWithTheModel() {
    let mut random = NumberDice::new(20_260_926);
    let mut read_count = 0;
    for _ in 0..40_000 {
        let text = random.scrawl();
        let model = model_pair(&text);
        assert_eq!(reading_pair(&text), model, "«{text}»");
        if model.0.is_some() {
            read_count += 1;
        }
    }
    // The run means something only if a good share of it reads as numbers.
    assert!(read_count > 8_000, "{read_count}");
}

#[test]
fn plausibleNumbersAgreeWithTheModel() {
    let mut random = NumberDice::new(7_031_500);
    for _ in 0..40_000 {
        let text = random.plausible_number();
        assert_eq!(reading_pair(&text), model_pair(&text), "«{text}»");
    }
}

#[test]
fn theCanonicalTextIsAFixedPoint() {
    let mut random = NumberDice::new(42);
    let mut checked = 0;
    for _ in 0..40_000 {
        let text = random.plausible_number();
        let Some(reading) = TypedNumber::read(&text) else { continue };
        let again = TypedNumber::read(&reading.canonical()).unwrap_or_else(|| panic!("«{}»", reading.canonical()));
        assert_eq!(again.value, reading.value, "«{text}»");
        assert_eq!(again.canonical(), reading.canonical(), "«{text}»");
        checked += 1;
    }
    assert!(checked > 10_000);
}

#[test]
fn tooLargeOnlyWhenTheDigitsDoNotFit() {
    let mut random = NumberDice::new(166);
    for index in 0..40_000 {
        let text = if index % 2 == 0 { random.scrawl() } else { random.plausible_number() };
        if TypedNumber::read(&text).is_some() {
            assert!(!TypedNumber::is_too_large(&text), "«{text}»");
        }
        if TypedNumber::is_too_large(&text) {
            assert!(TypedNumber::read(&text).is_none(), "«{text}»");
        }
    }
    // Where a decimal gives up is its own business: Foundation's holds 38 digits and an exponent,
    // this core's holds 28 (up to 7.9e28), so 38, 39, 60 and 100 sevens — not too large in
    // Swift — are too large here. Lengths far from either edge say what matters.
    for length in [1, 20, 28] {
        assert!(!TypedNumber::is_too_large(&"7".repeat(length)), "{length}");
    }
    for length in [400, 1_000] {
        let digits = "7".repeat(length);
        assert!(TypedNumber::is_too_large(&digits), "{length}");
        assert!(TypedNumber::is_too_large(&format!("-{digits},5")), "{length}");
        assert!(!TypedNumber::is_too_large(&format!("{digits}x")), "{length}");
    }
}

#[test]
fn theRuleOfRatesAgreesWithItsModel() {
    let mut random = NumberDice::new(83_125);
    for index in 0..60_000 {
        let text = if index % 2 == 0 { random.scrawl() } else { random.plausible_number() };
        assert_eq!(DecimalMath::parse(&text), RateRule::read(&text), "«{text}»");
    }
}

#[test]
fn amountsAndRatesDifferOnlyOnTheCommaOfThousands() {
    let mut random = NumberDice::new(2_026);
    let mut differing = 0;
    for index in 0..60_000 {
        let text = if index % 2 == 0 { random.scrawl() } else { random.plausible_number() };
        if text.contains('\u{2212}') {
            continue;
        }
        let (Some(amount), Some(rate)) = (TypedNumber::parse(&text), DecimalMath::parse(&text)) else { continue };
        if amount == rate {
            continue;
        }
        differing += 1;
        let body: Vec<char> = text.chars().filter(|c| !c.is_whitespace() && *c != '-' && *c != '+').collect();
        let comma = body.iter().position(|c| *c == ',');
        assert!(body.iter().filter(|c| **c == ',').count() == 1 && !body.contains(&'.'), "«{text}»");
        assert_eq!(comma.map(|c| body.len() - c), Some(4), "«{text}»");
        assert_eq!(amount, rate * Decimal::from(1_000), "«{text}»");
    }
    assert!(differing > 100);
}

#[test]
fn amountsAndRatesReadTheSameTexts() {
    let mut random = NumberDice::new(2_027);
    let mut differing = 0;
    for index in 0..120_000 {
        let mut text = if index % 2 == 0 { random.scrawl() } else { random.plausible_number() };
        // The typographic minus more often than the dice give it.
        if index % 7 == 0 {
            text = format!("\u{2212}{}", text.trim_start_matches(['-', '+']));
        }
        let amount = TypedNumber::read(&text).is_some();
        let rate = DecimalMath::parse(&text).is_some();
        if amount == rate {
            continue;
        }
        differing += 1;
        let body = text.trim_matches(|c: char| c.is_whitespace());
        assert!(amount && body.starts_with('\u{2212}'), "«{text}»: amount {amount}, rate {rate}");
        let hyphen = format!("-{}", &body['\u{2212}'.len_utf8()..]);
        assert_eq!(
            TypedNumber::read(&hyphen).is_some(),
            DecimalMath::parse(&hyphen).is_some(),
            "«{text}» with a hyphen"
        );
    }
    assert!(differing > 100);
}

// From an amount to its text and back

#[test]
fn everyAmountRoundTrips() {
    let mut random = NumberDice::new(123_450);
    for _ in 0..30_000 {
        let amount = AmountE4::new(random.amount_raw(i64::MAX));
        for text in [
            NumberText::amount_with(amount, true, "-", NumberStyle::Point),
            NumberText::amount_with(amount, true, "\u{2212}", NumberStyle::Point),
            NumberText::amount_with(amount, false, "-", NumberStyle::Point),
        ] {
            let reading = TypedNumber::read(&text).unwrap_or_else(|| panic!("«{text}»"));
            assert_eq!(reading.value, amount.decimal(), "«{text}»");
            assert_eq!(AmountE4::from_decimal(reading.value).ok(), Some(amount), "«{text}»");
        }
        // The text the app writes is already canonical: a field has nothing to rewrite.
        let written = NumberText::amount_with(amount, true, "-", NumberStyle::Point);
        assert_eq!(TypedNumber::read(&written).map(|r| r.canonical()), Some(written));
    }
}

fn groups(digits: &str, separator: &str) -> String {
    let mut chunks = Vec::new();
    let mut rest = digits;
    while rest.len() > 3 {
        chunks.insert(0, &rest[rest.len() - 3..]);
        rest = &rest[..rest.len() - 3];
    }
    chunks.insert(0, rest);
    chunks.join(separator)
}

#[test]
fn typedTheRussianAndTheEuropeanWay() {
    let mut random = NumberDice::new(777);
    let (mut comma_traps, mut point_traps) = (0, 0);
    for _ in 0..30_000 {
        let raw = random.amount_raw(AmountE4::INPUT_LIMIT.raw);
        let amount = AmountE4::new(raw);
        let whole = (raw.unsigned_abs() / 10_000).to_string();
        let mut fraction = format!("{:04}", raw.unsigned_abs() % 10_000);
        while fraction.len() > 2 && fraction.ends_with('0') {
            fraction.pop();
        }
        if raw.unsigned_abs().is_multiple_of(10_000) {
            fraction.clear();
        }
        let sign = if raw < 0 { "-" } else { "" };
        let tail = if fraction.is_empty() { String::new() } else { format!(",{fraction}") };

        let russian = format!("{sign}{}{tail}", groups(&whole, " "));
        let comma_trap = fraction.len() == 3 && whole.len() <= 3 && !whole.starts_with('0');
        let russian_value = TypedNumber::parse(&russian).unwrap_or_else(|| panic!("«{russian}»"));
        if comma_trap {
            comma_traps += 1;
            assert_eq!(russian_value, dec(&format!("{sign}{whole}{fraction}")), "«{russian}»");
        } else {
            assert_eq!(russian_value, amount.decimal(), "«{russian}»");
        }

        // Up to three whole digits there is nothing to group: the European text is the Russian
        // one, trap included.
        let european = format!("{sign}{}{tail}", groups(&whole, "."));
        let point_trap = fraction.is_empty() && whole.len() > 3 && whole.len() <= 6;
        let european_value = TypedNumber::parse(&european).unwrap_or_else(|| panic!("«{european}»"));
        if comma_trap {
            assert_eq!(european_value, russian_value, "«{european}»");
        } else if point_trap {
            point_traps += 1;
            // «1.234» is one and 234 thousandths, and the entry line shows it before Enter.
            assert_eq!(european_value * Decimal::from(1_000), amount.decimal(), "«{european}»");
            assert!(TypedNumber::may_be_taken_for_thousands(&european), "«{european}»");
        } else {
            assert_eq!(european_value, amount.decimal(), "«{european}»");
        }
    }
    assert!(comma_traps > 0 && point_traps > 0);
}

#[test]
fn mayBeTakenForThousandsOnRandomTexts() {
    let mut random = NumberDice::new(15_000);
    let mut taken = 0;
    for index in 0..60_000 {
        let mut text = match index % 3 {
            0 => random.plausible_number(),
            1 => random.scrawl(),
            _ => random.point_of_thousands(),
        };
        if random.below(4) == 0 {
            text.push_str(random.pick(&["k", "K", "\u{043A}", "\u{041A}", "kk", "x"]));
        }
        let expected = ThousandsRule::may_be_taken(&text);
        assert_eq!(TypedNumber::may_be_taken_for_thousands(&text), expected, "«{text}»");
        if expected {
            taken += 1;
        }
    }
    assert!(taken > 5_000);
}

#[test]
fn mayBeTakenForThousandsByExample() {
    let examples = [
        ("1.500", true),
        ("15.000", true),
        ("999.999", true),
        ("-1.500", true),
        ("\u{2212}4.625", true),
        ("+1.500", true),
        (" 1.500 ", true),
        ("1.500k", true),
        ("15.000\u{043A}", true),
        ("4.625K", true),
        ("+1.500\u{041A}", true),
        // A leading zero, a longer first part, another count of digits after the point.
        ("01.500", false),
        ("0.500", false),
        ("00.500k", false),
        ("1500.500", false),
        ("1 500.500", false),
        ("1.50", false),
        ("1.5000", false),
        ("1.5", false),
        (".500", false),
        // A comma before three digits groups them already; a point written twice groups too.
        ("1,500", false),
        ("1.500.000", false),
        ("1,000.500", false),
        ("1.234,500", false),
        // Not one number.
        ("1.500kk", false),
        ("1.500 k", false),
        ("1.500x", false),
        ("k", false),
        ("", false),
        ("1.5 00", false),
    ];
    for (text, taken) in examples {
        assert_eq!(TypedNumber::may_be_taken_for_thousands(text), taken, "«{text}»");
    }
}

#[test]
fn zeroHasNoSign() {
    for (text, canonical) in [
        ("-0", "0"),
        ("-0,00", "0.00"),
        ("\u{2212}0.0", "0.0"),
        ("-000", "0"),
        ("+0", "0"),
        ("-,000", "0.000"),
        ("-0,0001", "-0.0001"),
        ("-0.5", "-0.5"),
    ] {
        let reading = TypedNumber::read(text).unwrap_or_else(|| panic!("«{text}»"));
        assert_eq!(reading.canonical(), canonical, "«{text}»");
        assert_eq!(AmountE4::from_decimal(reading.value).ok(), AmountE4::from_decimal(dec(canonical)).ok());
    }
}

// The plain models

struct ModelReading {
    value: Decimal,
    canonical: String,
}

fn trimmed(text: &str) -> Vec<char> {
    text.trim_matches(|c: char| c.is_whitespace()).chars().collect()
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

fn three_digits_follow(index: usize, characters: &[char]) -> bool {
    if index + 3 >= characters.len() || !characters[index + 1..=index + 3].iter().all(|c| is_digit(*c)) {
        return false;
    }
    index + 4 == characters.len() || !is_digit(characters[index + 4])
}

fn comma_groups(digits: &str) -> String {
    let mut result = Vec::new();
    for (offset, digit) in digits.chars().rev().enumerate() {
        if offset > 0 && offset % 3 == 0 {
            result.push(',');
        }
        result.push(digit);
    }
    result.into_iter().rev().collect()
}

struct TypedRule;

impl TypedRule {
    fn read(text: &str) -> Option<ModelReading> {
        let mut body = trimmed(text);
        let mut negative = false;
        if let Some(&first) = body.first()
            && (first == '-' || first == '+' || first == '\u{2212}')
        {
            negative = first != '+';
            body.remove(0);
        }
        // Spaces group thousands: a digit before, exactly three digits after, and no comma or
        // point anywhere before them.
        let first_separator = body.iter().position(|c| *c == ',' || *c == '.').unwrap_or(body.len());
        let mut bare = Vec::new();
        for (index, &character) in body.iter().enumerate() {
            if character.is_whitespace() {
                if !(index > 0
                    && index < first_separator
                    && is_digit(body[index - 1])
                    && three_digits_follow(index, &body))
                {
                    return None;
                }
                continue;
            }
            if !(is_digit(character) || character == ',' || character == '.') {
                return None;
            }
            bare.push(character);
        }
        if !bare.iter().any(|c| is_digit(*c)) {
            return None;
        }
        let commas: Vec<usize> = (0..bare.len()).filter(|i| bare[*i] == ',').collect();
        let points: Vec<usize> = (0..bare.len()).filter(|i| bare[*i] == '.').collect();
        let decimal: Option<usize> = if commas.is_empty() && points.is_empty() {
            None
        } else if points.is_empty() {
            // Commas only: one groups thousands behind one to three digits, the first not a
            // zero, and before exactly three; any other single one is decimal; two or more group.
            if commas.len() == 1 {
                let before = &bare[..commas[0]];
                let after = &bare[commas[0] + 1..];
                let groups_thousands =
                    (1..=3).contains(&before.len()) && before.first() != Some(&'0') && after.len() == 3;
                if groups_thousands { None } else { Some(commas[0]) }
            } else {
                None
            }
        } else if commas.is_empty() {
            // Points only: one is decimal, two or more group.
            if points.len() == 1 { Some(points[0]) } else { None }
        } else {
            // Both kinds: the rightmost is decimal, and written once.
            let rightmost = (*commas.last()?).max(*points.last()?);
            let same_kind = if bare[rightmost] == ',' { &commas } else { &points };
            if same_kind.len() != 1 {
                return None;
            }
            Some(rightmost)
        };
        let integer_part: Vec<char> = decimal.map(|d| bare[..d].to_vec()).unwrap_or_else(|| bare.clone());
        let fraction: Vec<char> = decimal.map(|d| bare[d + 1..].to_vec()).unwrap_or_default();
        if !fraction.iter().all(|c| is_digit(*c)) {
            return None;
        }
        // The whole part: digits, then groups of exactly three behind each separator.
        let pieces: Vec<&[char]> = integer_part.split(|c| *c == ',' || *c == '.').collect();
        if integer_part.is_empty() {
            decimal?;
        } else if pieces[0].is_empty() || !pieces[1..].iter().all(|p| p.len() == 3) {
            return None;
        }
        let mut whole: String = pieces.concat().into_iter().collect();
        if integer_part.is_empty() {
            whole.clear();
        }
        let whole = whole.trim_start_matches('0');
        let whole = if whole.is_empty() { "0".to_string() } else { whole.to_string() };
        let fraction_text: String = fraction.into_iter().collect();
        let plain = if fraction_text.is_empty() { whole.clone() } else { format!("{whole}.{fraction_text}") };
        let magnitude = DecimalMath::decimal_from_plain(&plain)?;
        // A zero is written without a sign.
        let canonical = format!(
            "{}{}{}",
            if negative && !magnitude.is_zero() { "-" } else { "" },
            comma_groups(&whole),
            if fraction_text.is_empty() { String::new() } else { format!(".{fraction_text}") }
        );
        Some(ModelReading { value: if negative { -magnitude } else { magnitude }, canonical })
    }
}

struct ThousandsRule;

impl ThousandsRule {
    fn may_be_taken(text: &str) -> bool {
        let mut body = trimmed(text);
        if let Some(last) = body.last()
            && ['k', 'K', '\u{043A}', '\u{041A}'].contains(last)
        {
            body.pop();
        }
        if let Some(first) = body.first()
            && ['-', '+', '\u{2212}'].contains(first)
        {
            body.remove(0);
        }
        let Some(point) = body.iter().position(|c| *c == '.') else { return false };
        if body.len() != point + 4 {
            return false;
        }
        let before = &body[..point];
        let after = &body[point + 1..];
        (1..=3).contains(&before.len())
            && before.first() != Some(&'0')
            && before.iter().all(|c| is_digit(*c))
            && after.iter().all(|c| is_digit(*c))
    }
}

struct RateRule;

impl RateRule {
    fn read(text: &str) -> Option<Decimal> {
        let characters = trimmed(text);
        let last_separator = characters.iter().rposition(|c| *c == ',' || *c == '.');
        let mut bare = Vec::new();
        for (index, &character) in characters.iter().enumerate() {
            if character.is_whitespace() {
                if !(index > 0
                    && is_digit(characters[index - 1])
                    && three_digits_follow(index, &characters)
                    && last_separator.is_none_or(|s| index < s))
                {
                    return None;
                }
                continue;
            }
            bare.push(character);
        }
        let commas = bare.iter().filter(|c| **c == ',').count();
        let points = bare.iter().filter(|c| **c == '.').count();
        let decimal: Option<char> = if commas > 0 && points > 0 {
            bare.iter().rev().find(|c| **c == ',' || **c == '.').copied()
        } else if commas + points == 1 {
            bare.iter().find(|c| **c == ',' || **c == '.').copied()
        } else {
            None
        };
        if let Some(d) = decimal
            && bare.iter().filter(|c| **c == d).count() > 1
        {
            return None;
        }
        let mut plain = String::new();
        for (index, &character) in bare.iter().enumerate() {
            if Some(character) == decimal {
                plain.push('.');
            } else if character == ',' || character == '.' {
                if !(index > 0 && is_digit(bare[index - 1]) && three_digits_follow(index, &bare)) {
                    return None;
                }
            } else if is_digit(character) || ((character == '-' || character == '+') && index == 0) {
                plain.push(character);
            } else {
                return None;
            }
        }
        if !plain.chars().any(is_digit) {
            return None;
        }
        DecimalMath::foundation_decimal(&plain)
    }
}

// Random text

struct NumberDice(u64);

impl NumberDice {
    fn new(seed: u64) -> Self {
        NumberDice(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() % bound as u64) as usize
    }

    fn pick<'a>(&mut self, elements: &[&'a str]) -> &'a str {
        elements[self.below(elements.len())]
    }

    fn digit(&mut self) -> char {
        char::from(b'0' + self.below(10) as u8)
    }

    fn scrawl(&mut self) -> String {
        let alphabet = ["0", "1", "2", "3", "5", "9", "0", "1", "4", "7", ",", ",", ".", ".", " ", "\u{00A0}"];
        let mut text = String::new();
        if self.below(5) == 0 {
            text.push_str(self.pick(&["-", "+", "\u{2212}"]));
        }
        for _ in 0..(1 + self.below(9)) {
            let piece =
                if self.below(60) == 0 { self.pick(&["x", "e", "\u{0661}", "-"]) } else { self.pick(&alphabet) };
            text.push_str(piece);
        }
        if self.below(10) == 0 {
            text = format!(" {text} ");
        }
        text
    }

    fn plausible_number(&mut self) -> String {
        let digits = [1, 1, 2, 3, 3, 4, 5, 6, 7, 9, 10][self.below(11)];
        let mut whole = (self.below(9) + 1).to_string();
        for _ in 1..digits {
            let d = self.digit();
            whole.push(d);
        }
        if self.below(8) == 0 {
            whole = "0".into();
        }
        if self.below(20) == 0 {
            whole = format!("0{whole}");
        }
        let grouping = self.pick(&["", "", ",", ".", " ", "\u{00A0}"]);
        let count = whole.chars().count();
        let mut text = String::new();
        for (offset, digit) in whole.chars().enumerate() {
            if !grouping.is_empty() && offset > 0 && (count - offset).is_multiple_of(3) {
                text.push_str(grouping);
            }
            text.push(digit);
        }
        if self.below(2) == 0 {
            let fraction_digits = self.below(5) + if self.below(4) == 0 { 0 } else { 1 };
            let mut fraction = String::new();
            for _ in 0..fraction_digits {
                let d = self.digit();
                fraction.push(d);
            }
            let separator = self.pick(&[",", "."]);
            text = format!("{text}{separator}{fraction}");
        }
        if self.below(6) == 0 {
            text = format!("{}{text}", self.pick(&["-", "+", "\u{2212}"]));
        }
        if self.below(12) == 0 {
            text = format!(" {text}");
        }
        text
    }

    fn point_of_thousands(&mut self) -> String {
        let mut whole = (self.below(9) + 1).to_string();
        for _ in 0..self.below(3) {
            let d = self.digit();
            whole.push(d);
        }
        if self.below(8) == 0 {
            whole = format!("0{whole}");
        }
        let mut fraction = String::new();
        let count = if self.below(6) == 0 { 2 + self.below(3) } else { 3 };
        for _ in 0..count {
            let d = self.digit();
            fraction.push(d);
        }
        let mut text = format!("{whole}.{fraction}");
        if self.below(6) == 0 {
            text = format!("{}{text}", self.pick(&["-", "+", "\u{2212}"]));
        }
        if self.below(10) == 0 {
            text = format!(" {text} ");
        }
        text
    }

    fn amount_raw(&mut self, limit: i64) -> i64 {
        let magnitude = match self.below(6) {
            0 => self.below(10_000) as i64,
            1 => self.below(10_000) as i64 * 10_000,
            2 => self.below(1_000_000_000) as i64,
            3 => (self.next() % limit as u64) as i64,
            4 => limit - self.below(3) as i64,
            _ => self.below(100_000) as i64 * 100,
        };
        if self.below(3) == 0 { -magnitude } else { magnitude }
    }
}
