//! Reads the dates other applications write: `2023-05-01`, `2023-05-01 14:05:00`,
//! `2023-05-01T14:05:00Z`, `01.05.2023`, `01.05.23 14:05`, `1/5/2023 2:05 PM`. A date written day
//! and month with slashes or dashes is ambiguous; the order is decided for the whole column at once
//! (`order_for`), never line by line, so 03/04 and 13/04 do not end up in different months.

use core_kit::DateOnly;
use core_kit::kit::text;
use unicode_normalization::char::is_combining_mark;
use unicode_segmentation::UnicodeSegmentation;

use crate::csv_value::swift_int;
use crate::statements::statement_model::StatementMoment;
use crate::statements::statement_text::civil;

core_kit::string_enum! {
    pub enum Order {
        DayFirst = "dayFirst",
        MonthFirst = "monthFirst",
    }
}

/// The order the values of a column agree on: a first number above 12 means day first, a second
/// one above 12 month first; with no telling value, day first (as Russian files are).
pub fn order_for(values: &[String]) -> Order {
    let mut day_first = 0;
    let mut month_first = 0;
    for value in values {
        let numbers = leading_numbers(value);
        if numbers.len() < 3 || numbers[0].len() > 2 {
            continue;
        }
        if let (Some(first), Some(second)) = (swift_int(&numbers[0]), swift_int(&numbers[1])) {
            if first > 12 && second <= 12 {
                day_first += 1;
            }
            if second > 12 && first <= 12 {
                month_first += 1;
            }
        }
    }
    if month_first > day_first { Order::MonthFirst } else { Order::DayFirst }
}

/// A letter as `CharacterSet.letters` has it: the letters and the marks of Unicode.
fn is_letter(c: char) -> bool {
    (c.is_alphabetic() && !c.is_numeric()) || is_combining_mark(c)
}

pub fn parse(raw: &str, order: Order) -> Option<StatementMoment> {
    let text = text::trimmed(raw);
    if text.is_empty() || text::count(text) > 40 {
        return None;
    }
    let numbers = leading_numbers(text);
    if numbers.len() < 3 {
        return None;
    }
    // Letters other than a time marker or the `T` and `Z` of ISO make it not a date.
    let lower = text::lowercased(text);
    if lower.chars().any(|c| is_letter(c) && !"tzapm".contains(c)) {
        return None;
    }
    let (year, month, day);
    if numbers[0].len() == 4 {
        year = swift_int(&numbers[0])?;
        month = swift_int(&numbers[1])?;
        day = swift_int(&numbers[2])?;
    } else {
        if numbers[0].len() > 2 || numbers[1].len() > 2 || !(numbers[2].len() == 4 || numbers[2].len() == 2) {
            return None;
        }
        let a = swift_int(&numbers[0])?;
        let b = swift_int(&numbers[1])?;
        let y = swift_int(&numbers[2])?;
        year = if numbers[2].len() == 2 { 2000 + y } else { y };
        // Dots are always day first; slashes and dashes follow the column.
        let dotted = text.contains('.');
        (day, month) = if dotted || order == Order::DayFirst { (a, b) } else { (b, a) };
    }
    let date = DateOnly::new(year, month, day);
    if !civil::is_valid(date) {
        return None;
    }
    let mut minute = None;
    if numbers.len() >= 5
        && let (Some(hour), Some(minutes)) = (swift_int(&numbers[3]), swift_int(&numbers[4]))
        && (0..24).contains(&hour)
        && (0..60).contains(&minutes)
    {
        let mut h = hour;
        if lower.contains("pm") && h < 12 {
            h += 12;
        }
        if lower.contains("am") && h == 12 {
            h = 0;
        }
        minute = Some(h * 60 + minutes);
    }
    Some(StatementMoment::new(date, minute))
}

/// The runs of ASCII digits of the text, in order: `01.05.2023 14:05` → 01, 05, 2023, 14, 05.
pub fn leading_numbers(text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    for g in text.graphemes(true) {
        if g.len() == 1 && g.as_bytes()[0].is_ascii_digit() {
            current.push_str(g);
        } else if !current.is_empty() {
            result.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}
