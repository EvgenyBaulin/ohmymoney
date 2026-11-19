//! Reads the sums other applications write: «1 250,50», «-1,250.50», «(300)», «300 руб.»,
//! «$12.40», «12.40 USD». A blank groups thousands only where a group of three digits follows it;
//! a currency may be a symbol anywhere or a word of letters before or after the number.

use core_kit::kit::name_key::NameKey;
use core_kit::kit::{decimal_math, text};
use core_kit::{AmountE4, CurrencyCode, Decimal};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Reading {
    pub amount: AmountE4,
    pub currency: Option<CurrencyCode>,
}

fn first_char(g: &str) -> char {
    g.chars().next().unwrap_or('\0')
}

/// `Character.isLetter`: the first scalar is alphabetic.
fn is_letter(g: &str) -> bool {
    first_char(g).is_alphabetic()
}

fn is_ascii_number(g: &str) -> bool {
    g.len() == 1 && first_char(g).is_ascii_digit()
}

fn symbol(g: &str) -> Option<CurrencyCode> {
    let code = match g {
        "₽" => "RUB",
        "$" => "USD",
        "€" => "EUR",
        "£" => "GBP",
        "₸" => "KZT",
        "₴" => "UAH",
        "₺" => "TRY",
        "₾" => "GEL",
        "֏" => "AMD",
        "¥" => "CNY",
        _ => return None,
    };
    Some(CurrencyCode::new(code))
}

pub fn parse(raw: &str) -> Option<Reading> {
    let mut chars: Vec<&str> = text::trimmed(raw).graphemes(true).collect();
    if chars.is_empty() || chars.len() > 40 {
        return None;
    }
    let mut negative = false;
    if chars.len() >= 2 && chars[0] == "(" && chars[chars.len() - 1] == ")" {
        negative = true;
        chars = chars[1..chars.len() - 1].to_vec();
    }
    // «руб.»: the dot of an abbreviation is not a decimal point.
    if chars.last() == Some(&".") && chars.len() >= 2 && is_letter(chars[chars.len() - 2]) {
        chars.pop();
    }
    let mut currency: Option<CurrencyCode> = None;
    let mut number = String::new();
    let mut letters = String::new();
    for g in chars {
        if let Some(mark) = symbol(g) {
            currency = Some(mark);
            continue;
        }
        if is_letter(g) {
            letters.push_str(g);
            continue;
        }
        if g == "-" || g == "\u{2212}" || g == "\u{2013}" {
            if !text::trimmed_spaces(&number).is_empty() {
                return None;
            }
            negative = !negative;
            continue;
        }
        if g == "+" {
            continue;
        }
        let whitespace = first_char(g).is_whitespace();
        let allowed = if g.is_ascii() { is_ascii_number(g) || g == "." || g == "," || g == " " } else { whitespace };
        if !allowed {
            return None;
        }
        number.push_str(if whitespace { " " } else { g });
    }
    if !letters.is_empty() {
        currency = Some(word(&letters)?);
    }
    let compact: String = number.chars().filter(|c| *c != ' ').collect();
    if !compact.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    // A blank inside the digits groups thousands only where a group of three follows.
    let groups: Vec<&str> = number.split(' ').filter(|g| !g.is_empty()).collect();
    if groups.len() > 1 {
        for group in &groups[1..] {
            if group.chars().take_while(|c| c.is_ascii_digit()).count() != 3 {
                return None;
            }
        }
    }
    let decimal = decimal(&compact)?;
    let amount = AmountE4::from_decimal(if negative { -decimal } else { decimal }).ok()?;
    Some(Reading { amount, currency })
}

fn grouping_separator(text: &str) -> Option<char> {
    if text.matches(',').count() > 1 {
        return Some(',');
    }
    if text.matches('.').count() > 1 {
        return Some('.');
    }
    let comma = text.find(',')?;
    let dot = text.find('.')?;
    Some(if comma < dot { ',' } else { '.' })
}

/// The plain decimal of a number written with dots and commas (ASCII only by now).
fn decimal(text: &str) -> Option<Decimal> {
    // A separator that groups thousands is followed by exactly three digits each time it is
    // written: «1.250.000» is a number, «01.02.2024» is a date.
    if let Some(grouping) = grouping_separator(text) {
        let decimal_mark = if grouping == ',' { '.' } else { ',' };
        let whole = text.split(decimal_mark).next().unwrap_or("");
        let groups: Vec<&str> = whole.split(grouping).collect();
        if groups.len() <= 1 || !(1..=3).contains(&groups[0].len()) || !groups[1..].iter().all(|g| g.len() == 3) {
            return None;
        }
    }
    let commas = text.matches(',').count();
    let dots = text.matches('.').count();
    let mut normalised = text.to_string();
    if commas == 1 && dots == 0 {
        let parts: Vec<&str> = text.split(',').collect();
        if parts.len() == 2 && parts[1].len() == 3 && (1..=3).contains(&parts[0].len()) {
            normalised = format!("{}{}", parts[0], parts[1]);
        } else {
            normalised = text.replace(',', ".");
        }
    } else if commas > 0 && dots > 0 {
        let last_comma = text.rfind(',').unwrap_or(0);
        let last_dot = text.rfind('.').unwrap_or(0);
        normalised =
            if last_comma > last_dot { text.replace('.', "").replace(',', ".") } else { text.replace(',', "") };
    } else if commas > 1 {
        normalised = text.replace(',', "");
    } else if dots > 1 {
        normalised = text.replace('.', "");
    }
    let pieces: Vec<&str> = normalised.split('.').collect();
    if pieces.len() > 2
        || !pieces.iter().all(|p| p.chars().all(|c| c.is_ascii_digit()))
        || (pieces[0].is_empty() && pieces.len() != 2)
    {
        return None;
    }
    decimal_math::foundation_decimal(&normalised)
}

/// The currency a word names: Russian and English names of the rouble, dollar and euro, else
/// three Latin letters taken as a code.
pub fn word(input: &str) -> Option<CurrencyCode> {
    let folded = NameKey::fold(input);
    match folded.trim_matches('.') {
        "р" | "руб" | "рубль" | "рубля" | "рублей" | "rub" | "rur" => {
            Some(CurrencyCode::new("RUB"))
        }
        "usd" | "долл" => Some(CurrencyCode::new("USD")),
        "eur" | "евро" => Some(CurrencyCode::new("EUR")),
        _ => {
            let upper = text::uppercased(input);
            let characters: Vec<&str> = upper.graphemes(true).collect();
            if characters.len() != 3 || !characters.iter().all(|g| g.len() == 1 && first_char(g).is_ascii_alphabetic())
            {
                return None;
            }
            Some(CurrencyCode::new(&upper))
        }
    }
}
