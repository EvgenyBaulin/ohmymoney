//! The day a bank's text names: «вчера», «12.03», «12.03.2026», «12 марта». A day without a year
//! is the last such day up to today.

use core_kit::kit::character;
use core_kit::{CalendarContext, DateOnly, MonthKey};

use super::bank_scan::{BankScan, ScanSpan};

pub(crate) struct BankDateHit {
    pub day: DateOnly,
    pub span: ScanSpan,
}

const MONTHS: &[(&[&str], i64)] = &[
    (&["января", "янв"], 1),
    (&["февраля", "фев"], 2),
    (&["марта", "мар"], 3),
    (&["апреля", "апр"], 4),
    (&["мая"], 5),
    (&["июня", "июн"], 6),
    (&["июля", "июл"], 7),
    (&["августа", "авг"], 8),
    (&["сентября", "сен"], 9),
    (&["октября", "окт"], 10),
    (&["ноября", "ноя"], 11),
    (&["декабря", "дек"], 12),
];

fn any_taken(taken: &[bool], start: usize, end: usize) -> bool {
    taken[start..end].contains(&true)
}

pub(crate) fn find(scan: &BankScan, taken: &[bool], today: Option<DateOnly>) -> Option<BankDateHit> {
    if let Some(today) = today {
        for (word, back) in [("позавчера", 2), ("вчера", 1), ("сегодня", 0)] {
            if let Some(span) = scan.find(word)
                && !any_taken(taken, span.start, span.end)
            {
                return Some(BankDateHit { day: CalendarContext::utc().adding_days(-back, today), span });
            }
        }
    }
    let mut index = 0;
    while index < scan.count() {
        if !scan.digit(index)
            || scan.is_digit(index as isize - 1)
            || taken[index]
            || !(index == 0 || !scan.is_letter_at(index - 1))
        {
            index += 1;
            continue;
        }
        let mut end = index;
        while scan.digit(end) && end - index < 2 {
            end += 1;
        }
        let day = scan.string(ScanSpan { start: index, end }).parse::<i64>().ok();
        let (true, Some(day)) = (!scan.digit(end) && end < scan.count() && !taken[end], day) else {
            while scan.digit(index) {
                index += 1;
            }
            continue;
        };
        if scan.chars[end] == "." {
            if let Some(hit) = numeric(scan, day, index, end, taken, today) {
                return Some(hit);
            }
        } else if scan.chars[end] == " "
            && let Some(hit) = named(scan, day, index, end + 1, taken, today)
        {
            return Some(hit);
        }
        while scan.digit(index) {
            index += 1;
        }
    }
    None
}

fn numeric(
    scan: &BankScan,
    day: i64,
    start: usize,
    dot: usize,
    taken: &[bool],
    today: Option<DateOnly>,
) -> Option<BankDateHit> {
    let mut month_end = dot + 1;
    while scan.digit(month_end) && month_end - dot - 1 < 2 {
        month_end += 1;
    }
    if month_end <= dot + 1 || scan.digit(month_end) {
        return None;
    }
    let month = scan.string(ScanSpan { start: dot + 1, end: month_end }).parse::<i64>().ok()?;
    if any_taken(taken, start, month_end) {
        return None;
    }
    let mut end = month_end;
    let mut year = None;
    if end < scan.count() && scan.chars[end] == "." && scan.digit(end + 1) {
        let mut year_end = end + 1;
        while scan.digit(year_end) {
            year_end += 1;
        }
        let digits = year_end - end - 1;
        if (digits == 2 || digits == 4)
            && !any_taken(taken, end, year_end)
            && let Ok(value) = scan.string(ScanSpan { start: end + 1, end: year_end }).parse::<i64>()
        {
            year = Some(if digits == 2 { 2000 + value } else { value });
            end = year_end;
        }
    }
    let resolved = resolve(day, month, year, today)?;
    Some(BankDateHit { day: resolved, span: ScanSpan { start, end } })
}

fn named(
    scan: &BankScan,
    day: i64,
    start: usize,
    word_start: usize,
    taken: &[bool],
    today: Option<DateOnly>,
) -> Option<BankDateHit> {
    let mut word_end = word_start;
    while word_end < scan.count() && character::is_letter(&scan.chars[word_end]) {
        word_end += 1;
    }
    if word_end <= word_start || any_taken(taken, word_start, word_end) {
        return None;
    }
    let word = scan.low_string(word_start, word_end);
    let month = MONTHS.iter().find(|(stems, _)| stems.contains(&word.as_str()))?.1;
    let mut end = word_end;
    let mut year = None;
    if end + 4 < scan.count()
        && scan.chars[end] == " "
        && scan.digit(end + 1)
        && scan.digit(end + 4)
        && !scan.digit(end + 5)
        && let Ok(value) = scan.string(ScanSpan { start: end + 1, end: end + 5 }).parse::<i64>()
        && !any_taken(taken, end, end + 5)
    {
        year = Some(value);
        end += 5;
    }
    let resolved = resolve(day, month, year, today)?;
    Some(BankDateHit { day: resolved, span: ScanSpan { start, end } })
}

fn resolve(day: i64, month: i64, year: Option<i64>, today: Option<DateOnly>) -> Option<DateOnly> {
    if !(1..=12).contains(&month) || day < 1 {
        return None;
    }
    let valid = |year: i64| -> Option<DateOnly> {
        if !(1990..=2100).contains(&year) {
            return None;
        }
        if day > CalendarContext::utc().days_in_month(MonthKey::new(year, month)) {
            return None;
        }
        Some(DateOnly::new(year, month, day))
    };
    if let Some(year) = year {
        return valid(year);
    }
    let today = today?;
    if let Some(this_year) = valid(today.year)
        && this_year <= today
    {
        return Some(this_year);
    }
    valid(today.year - 1)
}
