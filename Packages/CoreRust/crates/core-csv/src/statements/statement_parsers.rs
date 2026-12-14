//! Reads statements. A file is recognised by what is inside it, never by its name; the matching
//! profile says how to read it. Nothing here touches a database: the result is a plain value a
//! preview screen shows before anything is written.

use std::collections::{BTreeMap, BTreeSet};

use core_kit::kit::text;
use core_kit::{AmountE4, CurrencyCode, DateOnly};
use core_regex::Regex;
use unicode_segmentation::UnicodeSegmentation;

use super::statement_descriptions::{StatementRuleSet, clean_merchant, date_day, date_minute, date_moment};
use super::statement_model::*;
use super::statement_profile::{
    AmountStyle, Layout, StatementDelimitedLayout, StatementField, StatementPdfTextLayout, StatementProfile,
};
use super::statement_text::{collapse, currency_for_mark, decode, delimited_rows, digits, parse_amount, words};
use crate::migration::xlsx_reader;
use crate::migration::zip_entries::ZipEntries;
use crate::swift_text;

/// `String.contains(_:)` of Swift for text against text (canonically equivalent pieces match).
fn contains_text(haystack: &str, needle: &str) -> bool {
    use unicode_normalization::UnicodeNormalization;
    if needle.is_empty() {
        return true;
    }
    haystack.contains(needle) || haystack.nfc().collect::<String>().contains(&needle.nfc().collect::<String>())
}

/// The profile whose required headers are all present in `header_row`, or `None`. When several
/// fit, the one that asks for more headers wins (the more specific format).
pub fn detect_header_row(header_row: &[String], profiles: &[StatementProfile]) -> Option<StatementProfile> {
    let names: Vec<String> = header_row.iter().map(|h| collapse(h)).collect();
    let mut best: Option<(&StatementProfile, usize)> = None;
    for profile in profiles {
        let Layout::Delimited { layout } = &profile.layout else { continue };
        if !layout.required_headers.iter().all(|r| names.iter().any(|n| swift_text::same(n, r))) {
            continue;
        }
        if best.is_none_or(|(_, size)| layout.required_headers.len() > size) {
            best = Some((profile, layout.required_headers.len()));
        }
    }
    best.map(|(profile, _)| profile.clone())
}

/// The profile for the text layer of a PDF statement, from its first page: every signature
/// fragment of the profile must occur (case does not matter).
pub fn detect_text_lines(lines: &[String], profiles: &[StatementProfile]) -> Option<StatementProfile> {
    let first_page = text::uppercased(&lines.iter().take(120).cloned().collect::<Vec<_>>().join("\n"));
    profiles
        .iter()
        .find(|profile| {
            let Layout::PdfText { layout } = &profile.layout else { return false };
            layout.signature_fragments.iter().all(|f| contains_text(&first_page, &text::uppercased(f)))
        })
        .cloned()
}

fn is_newline_character(g: &str) -> bool {
    g == "\n" || g == "\r\n" || g == "\r"
}

/// Reads a CSV file of any known format.
pub fn parse_csv(data: &[u8], profiles: &[StatementProfile]) -> StatementOutcome {
    let decoded = decode(data);
    if text::trimmed(&decoded.text).is_empty() {
        return StatementOutcome::Unreadable;
    }
    let first_line: String = decoded.text.graphemes(true).take_while(|g| !is_newline_character(g)).collect();
    let mut first_cells: Vec<String> = Vec::new();
    let mut recognised: Option<StatementProfile> = None;
    let mut tried = BTreeSet::new();
    for profile in profiles {
        let Layout::Delimited { layout } = &profile.layout else { continue };
        let Some(delimiter) = layout.delimiter.chars().next() else { continue };
        if !tried.insert(layout.delimiter.clone()) {
            continue;
        }
        let cells = delimited_rows(&first_line, delimiter).into_iter().next().unwrap_or_default();
        if first_cells.is_empty() {
            first_cells = cells.clone();
        }
        let same_delimiter: Vec<StatementProfile> = profiles
            .iter()
            .filter(|p| matches!(&p.layout, Layout::Delimited { layout: other } if other.delimiter == layout.delimiter))
            .cloned()
            .collect();
        if let Some(found) = detect_header_row(&cells, &same_delimiter) {
            recognised = Some(found);
            break;
        }
    }
    let parsed = recognised.as_ref().and_then(|profile| match &profile.layout {
        Layout::Delimited { layout } => parse_delimited(&decoded.text, decoded.used_legacy_encoding, profile, layout),
        Layout::PdfText { .. } => None,
    });
    match parsed {
        Some(result) => StatementOutcome::Parsed(Box::new(result)),
        None => StatementOutcome::UnknownFormat {
            header_hint: first_cells.iter().take(12).map(|c| text::prefix(c, 60)).collect(),
        },
    }
}

/// Reads a spreadsheet statement (`.xlsx`): the first sheet is cut into cells and read like a
/// delimited file. `None` when the bytes are not a workbook at all.
pub fn parse_spreadsheet(data: &[u8], profiles: &[StatementProfile]) -> Option<StatementOutcome> {
    if !ZipEntries::looks_like_zip(data) {
        return None;
    }
    let zip = ZipEntries::new(data.to_vec()).ok()?;
    let cells = xlsx_reader::first_sheet(&zip).ok()?;
    Some(parse_table(&cells, profiles))
}

/// Reads rows of cells whose header may follow a few title rows.
pub fn parse_table(rows: &[Vec<String>], profiles: &[StatementProfile]) -> StatementOutcome {
    let filled: Vec<&Vec<String>> =
        rows.iter().filter(|row| row.iter().any(|c| !text::trimmed_spaces(c).is_empty())).collect();
    if filled.is_empty() {
        return StatementOutcome::Unreadable;
    }
    for (offset, row) in filled.iter().take(20).enumerate() {
        let Some(profile) = detect_header_row(row, profiles) else { continue };
        let Layout::Delimited { layout } = &profile.layout else { continue };
        let table: Vec<Vec<String>> = filled.iter().skip(offset).map(|r| (*r).clone()).collect();
        if let Some(result) = parse_rows(&table, false, &profile, layout) {
            return StatementOutcome::Parsed(Box::new(result));
        }
    }
    StatementOutcome::UnknownFormat { header_hint: filled[0].iter().take(12).map(|c| text::prefix(c, 60)).collect() }
}

/// Reads the text layer of a PDF statement (already extracted, one string per line).
pub fn parse_pdf_text(lines: &[String], profiles: &[StatementProfile]) -> StatementOutcome {
    if !lines.iter().any(|l| !text::trimmed_spaces(l).is_empty()) {
        return StatementOutcome::Unreadable;
    }
    let profile = detect_text_lines(lines, profiles);
    match profile.as_ref().map(|p| (p, &p.layout)) {
        Some((profile, Layout::PdfText { layout })) => {
            StatementOutcome::Parsed(Box::new(parse_pdf_lines(lines, profile, layout)))
        }
        _ => StatementOutcome::UnknownFormat {
            header_hint: lines
                .iter()
                .map(|l| collapse(l))
                .filter(|l| !l.is_empty())
                .take(1)
                .map(|l| text::prefix(&l, 60))
                .collect(),
        },
    }
}

/// The same from one text: `\r\n` and `\n` end the lines.
pub fn parse_pdf_text_from(text: &str, profiles: &[StatementProfile]) -> StatementOutcome {
    let lines: Vec<String> = text.replace("\r\n", "\n").split('\n').map(String::from).collect();
    parse_pdf_text(&lines, profiles)
}

fn non_empty(text: String) -> Option<String> {
    if text.is_empty() { None } else { Some(text) }
}

/// The last `n` characters of digits (ASCII, one byte each).
fn suffix(digits: &str, n: usize) -> String {
    digits[digits.len().saturating_sub(n)..].to_string()
}

fn currency_code(text: &str) -> CurrencyCode {
    let upper = text::uppercased(&collapse(text));
    // «RUR» is the old code of the rouble that some banks still print.
    if upper.is_empty() || upper == "RUR" { CurrencyCode::new("RUB") } else { CurrencyCode::new(&upper) }
}

/// Reads a delimited statement with its profile; `None` when the file is not of it.
pub fn parse_delimited(
    text_body: &str,
    used_legacy_encoding: bool,
    profile: &StatementProfile,
    layout: &StatementDelimitedLayout,
) -> Option<StatementParseResult> {
    let delimiter = layout.delimiter.chars().next()?;
    let rows = delimited_rows(text_body, delimiter);
    parse_rows(&rows, used_legacy_encoding, profile, layout)
}

/// The same reading for a table that is already cut into cells (a spreadsheet).
pub fn parse_rows(
    rows: &[Vec<String>],
    used_legacy_encoding: bool,
    profile: &StatementProfile,
    layout: &StatementDelimitedLayout,
) -> Option<StatementParseResult> {
    let header_row = rows.first()?;
    let names: Vec<String> = header_row.iter().map(|h| collapse(h)).collect();
    if !layout.required_headers.iter().all(|r| names.iter().any(|n| swift_text::same(n, r))) {
        return None;
    }
    let mut index_by_name: BTreeMap<String, usize> = BTreeMap::new();
    for (index, name) in names.iter().enumerate() {
        index_by_name.entry(name.clone()).or_insert(index);
    }
    let columns: BTreeMap<StatementField, usize> = StatementField::ALL
        .iter()
        .filter_map(|field| layout.header(*field).and_then(|h| index_by_name.get(h)).map(|i| (*field, *i)))
        .collect();
    let rules = StatementRuleSet::new(&profile.description_rules);
    let has_direction = !layout.debit_words.is_empty() && columns.contains_key(&StatementField::Direction);
    let split = layout.amount_style == AmountStyle::SplitIncomeExpense;

    let mut result = StatementParseResult {
        profile_id: profile.id.clone(),
        header: StatementHeader::default(),
        operations: Vec::new(),
        declined: Vec::new(),
        unparsed: Vec::new(),
        checks: Vec::new(),
        used_legacy_encoding,
    };
    let mut sign_violations = 0;
    let mut amount_column_violations = 0;

    for (offset, row) in rows.iter().skip(1).enumerate() {
        let offset = offset as i64;
        if row.len() != names.len() {
            result.unparsed.push(StatementUnparsedLine {
                source_index: offset,
                reason: StatementUnparsedReason::ColumnCountMismatch,
                amount: None,
            });
            continue;
        }
        let cell =
            |field: StatementField| -> String { columns.get(&field).map(|i| collapse(&row[*i])).unwrap_or_default() };

        // Amount.
        let mut amount: Option<AmountE4> = None;
        let mut amount_failure: Option<StatementUnparsedReason> = None;
        let mut account_amount: Option<AmountE4> = None;
        if split {
            // A spreadsheet writes the unused column as a zero, a text file leaves it empty.
            let filled = |field: StatementField| -> String {
                let text = cell(field);
                if parse_amount(&text).is_some_and(|a| a.is_zero()) { String::new() } else { text }
            };
            let income = filled(StatementField::IncomeAmount);
            let expense = filled(StatementField::ExpenseAmount);
            if income.is_empty() == expense.is_empty() {
                amount_failure = Some(StatementUnparsedReason::AmountColumnsConflict);
                amount_column_violations += 1;
            } else if let Some(parsed) = parse_amount(if income.is_empty() { &expense } else { &income }) {
                amount = Some(if income.is_empty() { -parsed.magnitude() } else { parsed.magnitude() });
            } else {
                amount_failure = Some(StatementUnparsedReason::BadAmount);
            }
            let account_income = filled(StatementField::AccountIncomeAmount);
            let account_expense = filled(StatementField::AccountExpenseAmount);
            if account_income.is_empty() != account_expense.is_empty()
                && let Some(parsed) =
                    parse_amount(if account_income.is_empty() { &account_expense } else { &account_income })
            {
                account_amount = Some(if account_income.is_empty() { -parsed.magnitude() } else { parsed.magnitude() });
            }
        } else {
            match parse_amount(&cell(StatementField::Amount)) {
                Some(parsed) => amount = Some(parsed),
                None => amount_failure = Some(StatementUnparsedReason::BadAmount),
            }
            account_amount = parse_amount(&cell(StatementField::AccountAmount));
        }
        let Some(moment) = date_moment(&cell(StatementField::Moment)) else {
            result.unparsed.push(StatementUnparsedLine {
                source_index: offset,
                reason: StatementUnparsedReason::BadDate,
                amount,
            });
            continue;
        };
        let Some(signed) = amount else {
            result.unparsed.push(StatementUnparsedLine {
                source_index: offset,
                reason: amount_failure.unwrap_or(StatementUnparsedReason::BadAmount),
                amount: None,
            });
            continue;
        };
        if has_direction {
            let word = cell(StatementField::Direction);
            let debit = layout.debit_words.iter().any(|w| swift_text::same(w, &word));
            let credit = layout.credit_words.iter().any(|w| swift_text::same(w, &word));
            if (debit && !signed.is_negative() && !signed.is_zero()) || (credit && signed.is_negative()) {
                sign_violations += 1;
                result.unparsed.push(StatementUnparsedLine {
                    source_index: offset,
                    reason: StatementUnparsedReason::SignContradictsDirection,
                    amount: Some(signed),
                });
                continue;
            }
        }

        // Status.
        let status_text = text::lowercased(&cell(StatementField::Status));
        let posted_text = cell(StatementField::Posted);
        let posted_day = date_day(&posted_text);
        let posted_lower = text::lowercased(&posted_text);
        let status = if layout.declined_markers.iter().any(|m| contains_text(&status_text, m)) {
            StatementStatus::Declined
        } else if layout
            .pending_markers
            .iter()
            .any(|m| contains_text(&status_text, m) || contains_text(&posted_lower, m))
        {
            StatementStatus::Pending
        } else if columns.contains_key(&StatementField::Posted) && posted_day.is_none() {
            StatementStatus::Unknown
        } else {
            StatementStatus::Posted
        };

        // Text.
        let description = layout
            .description_fields
            .iter()
            .filter_map(|name| {
                let field = StatementField::from_raw_value(name)?;
                non_empty(cell(field))
            })
            .collect::<Vec<_>>()
            .join(" | ");
        let card_text = cell(StatementField::Card);
        let card_digits = digits(&card_text);
        let account_currency_text = cell(StatementField::AccountCurrency);
        let mut operation = ImportedOperation {
            profile_id: profile.id.clone(),
            source_index: offset,
            account_ref: cell(StatementField::Account),
            card_tail: if card_digits.is_empty() { None } else { Some(suffix(&card_digits, 4)) },
            moment,
            posted_on: posted_day,
            status,
            amount: signed,
            currency: currency_code(&cell(StatementField::Currency)),
            account_amount,
            account_currency: if account_currency_text.is_empty() {
                None
            } else {
                Some(currency_code(&account_currency_text))
            },
            description: description.clone(),
            ..ImportedOperation::default()
        };
        if let Some(reading) = rules.read(&description, !signed.is_negative(), !card_text.is_empty()) {
            operation.apply(&reading);
        }
        let merchant_column = cell(StatementField::Merchant);
        if !merchant_column.is_empty() {
            operation.merchant = Some(clean_merchant(&merchant_column));
        }
        operation.mcc = non_empty(cell(StatementField::Mcc));
        operation.bank_category = non_empty(cell(StatementField::BankCategory));
        operation.comment = non_empty(cell(StatementField::Comment));
        operation.document_id = non_empty(cell(StatementField::DocumentId));
        if let Some(cashback) = parse_amount(&cell(StatementField::Cashback))
            && !cashback.is_zero()
        {
            operation.cashback_accrued = Some(cashback.magnitude());
        }
        if let Some(fee) = parse_amount(&cell(StatementField::Fee))
            && !fee.is_zero()
        {
            operation.fee_amount = Some(fee.magnitude());
        }
        if result.header.product_name.is_none() {
            result.header.product_name = non_empty(cell(StatementField::Product));
        }
        if result.header.account_number.is_none() {
            result.header.account_number = non_empty(cell(StatementField::Account));
        }
        if status == StatementStatus::Declined {
            result.declined.push(operation);
        } else {
            result.operations.push(operation);
        }
    }

    let days: Vec<DateOnly> = result.operations.iter().map(|o| o.moment.day).collect();
    result.header.period_from = days.iter().min().copied();
    result.header.period_to = days.iter().max().copied();
    if has_direction {
        let mut check = StatementCheck::new(StatementCheckKind::SignMatchesDirection, sign_violations == 0, false);
        check.violations = sign_violations;
        result.checks.push(check);
    }
    if split {
        let mut check = StatementCheck::new(StatementCheckKind::OneAmountPerRow, amount_column_violations == 0, false);
        check.violations = amount_column_violations;
        result.checks.push(check);
    }
    Some(result)
}

struct Builder {
    source_index: i64,
    op_day: Option<DateOnly>,
    posted_day: Option<DateOnly>,
    amount: Option<AmountE4>,
    currency: CurrencyCode,
    account_amount: Option<AmountE4>,
    account_currency: CurrencyCode,
    description: String,
    card: String,
    op_minute: Option<i64>,
}

const CLOSING: &str = r"(?i)(?:исходящий остаток|остаток на конец(?: периода)?|closing balance)\s*:?\s*([−\-+\d][\d\s.,]*)(?:\s*(₽|RUB|USD|EUR|\$|€))?\s*$";
const CURRENCY_MARK: &str = r"(?i)(₽|RUB|USD|EUR|\$|€)\s*$";
const ROW_START: &str = r"^\d{2}\.\d{2}\.\d{4}\s+\d{2}\.\d{2}\.\d{4}(?:\s|$)";

/// The text of group `index` of the first match, `None` without a match or without that group.
fn group(regex: Option<&Regex>, line: &str, index: usize) -> Option<String> {
    regex?.first_match(line)?.group(index, line).map(str::to_string)
}

/// Reads the text layer of a PDF statement with its profile.
pub fn parse_pdf_lines(
    lines: &[String],
    profile: &StatementProfile,
    layout: &StatementPdfTextLayout,
) -> StatementParseResult {
    if profile.id == "raiffeisen-pdf-v1" {
        return super::statement_raiffeisen_pdf_parser::parse(lines, profile, layout);
    }
    let regex = |pattern: &str| Regex::new(pattern, false).ok();
    let row_regex = regex(&layout.row_pattern);
    let time_regex = regex(&layout.time_pattern);
    let skip_regexes: Vec<Regex> = layout.skip_patterns.iter().filter_map(|p| regex(p)).collect();
    let contract_regex = regex(&layout.contract_pattern);
    let account_regex = regex(&layout.account_pattern);
    let opened_regex = regex(&layout.opened_pattern);
    let period_regex = regex(&layout.period_pattern);
    let income_regex = regex(&layout.footer_income_pattern);
    let expense_regex = regex(&layout.footer_expense_pattern);
    let closing_regex = regex(CLOSING);
    let currency_regex = regex(CURRENCY_MARK);
    let row_start = regex(ROW_START);
    let rules = StatementRuleSet::new(&profile.description_rules);

    let mut header = StatementHeader::default();
    let mut built: Vec<Builder> = Vec::new();
    let mut current: Option<Builder> = None;
    let mut unparsed: Vec<StatementUnparsedLine> = Vec::new();

    for (line_index, raw) in lines.iter().enumerate() {
        let line = text::trimmed(raw);
        if line.is_empty() {
            continue;
        }
        let line_index = line_index as i64;

        // Head and foot facts can sit on any line.
        if let Some(closing) = group(closing_regex.as_ref(), line, 1) {
            header.closing_balance = parse_amount(&closing);
            if let Some(mark) = group(currency_regex.as_ref(), line, 1).map(|m| text::uppercased(&m)) {
                let code = match mark.as_str() {
                    "₽" => "RUB".to_string(),
                    "$" => "USD".to_string(),
                    "€" => "EUR".to_string(),
                    _ => mark.clone(),
                };
                header.balance_currency = Some(CurrencyCode::new(&code));
            }
            built.extend(current.take());
            continue;
        }
        if header.contract_number.is_none() {
            header.contract_number = group(contract_regex.as_ref(), line, 1);
        }
        if header.account_number.is_none() {
            header.account_number = group(account_regex.as_ref(), line, 1);
        }
        if header.opened_on.is_none() {
            header.opened_on = group(opened_regex.as_ref(), line, 1).and_then(|d| date_day(&d));
        }
        if header.period_from.is_none()
            && let Some(from) = group(period_regex.as_ref(), line, 1)
            && let Some(to) = group(period_regex.as_ref(), line, 2)
        {
            header.period_from = date_day(&from);
            header.period_to = date_day(&to);
        }
        if let Some(income) = group(income_regex.as_ref(), line, 1) {
            header.footer_income = parse_amount(&income);
            built.extend(current.take());
            continue;
        }
        if let Some(expense) = group(expense_regex.as_ref(), line, 1) {
            header.footer_expense = parse_amount(&expense);
            built.extend(current.take());
            continue;
        }

        if let Some(found) = row_regex.as_ref().and_then(|r| r.first_match(line)) {
            built.extend(current.take());
            let piece = |index: usize| found.group(index, line).unwrap_or_default().to_string();
            current = Some(Builder {
                source_index: line_index,
                op_day: date_day(&piece(1)),
                posted_day: date_day(&piece(2)),
                amount: parse_amount(&piece(3)),
                currency: currency_for_mark(&piece(4)).unwrap_or_else(|| CurrencyCode::new("RUB")),
                account_amount: parse_amount(&piece(5)),
                account_currency: currency_for_mark(&piece(6)).unwrap_or_else(|| CurrencyCode::new("RUB")),
                description: piece(7),
                card: piece(8),
                op_minute: None,
            });
            continue;
        }
        if skip_regexes.iter().any(|r| r.is_match(line)) {
            continue;
        }
        if row_start.as_ref().is_some_and(|r| r.is_match(line)) {
            // Looks like the first line of an operation but the row pattern refuses it: counted
            // with the first amount that can be read, never skipped silently.
            built.extend(current.take());
            let amount = words(line).iter().find_map(|w| parse_amount(w));
            unparsed.push(StatementUnparsedLine {
                source_index: line_index,
                reason: StatementUnparsedReason::UnreadableLine,
                amount,
            });
            continue;
        }
        let Some(open) = current.as_mut() else { continue };
        let timed = if open.op_minute.is_none() { time_regex.as_ref().and_then(|r| r.first_match(line)) } else { None };
        match timed.as_ref().and_then(|m| m.group(1, line).map(|first| (m, first))) {
            Some((found, first)) => {
                open.op_minute = date_minute(first);
                if let Some(rest) = found.group(3, line) {
                    open.description.push(' ');
                    open.description.push_str(rest);
                }
            }
            None => {
                open.description.push(' ');
                open.description.push_str(line);
            }
        }
    }
    built.extend(current.take());

    let mut result = StatementParseResult {
        profile_id: profile.id.clone(),
        header: header.clone(),
        operations: Vec::new(),
        declined: Vec::new(),
        unparsed,
        checks: Vec::new(),
        used_legacy_encoding: false,
    };
    for (position, item) in built.iter().enumerate() {
        let Some(day) = item.op_day else {
            result.unparsed.push(StatementUnparsedLine {
                source_index: item.source_index,
                reason: StatementUnparsedReason::BadDate,
                amount: item.amount,
            });
            continue;
        };
        let Some(amount) = item.amount else {
            result.unparsed.push(StatementUnparsedLine {
                source_index: item.source_index,
                reason: StatementUnparsedReason::BadAmount,
                amount: None,
            });
            continue;
        };
        let description = collapse(&item.description);
        let has_card = item.card != "—";
        let mut operation = ImportedOperation {
            profile_id: profile.id.clone(),
            source_index: position as i64,
            account_ref: header.account_number.clone().or_else(|| header.contract_number.clone()).unwrap_or_default(),
            card_tail: if has_card { Some(item.card.clone()) } else { None },
            moment: StatementMoment::new(day, item.op_minute),
            posted_on: item.posted_day,
            status: StatementStatus::Posted,
            amount,
            currency: item.currency.clone(),
            account_amount: item.account_amount,
            account_currency: Some(item.account_currency.clone()),
            description: description.clone(),
            ..ImportedOperation::default()
        };
        if let Some(reading) = rules.read(&description, !amount.is_negative(), has_card) {
            operation.apply(&reading);
        }
        result.operations.push(operation);
    }

    append_pdf_checks(&mut result);
    result
}

pub(super) fn append_pdf_checks(result: &mut StatementParseResult) {
    let header = &result.header;
    // The foot of the statement is the check of the text itself: what the lines add up to must be
    // what the bank printed, to the cent. A foot that is missing counts as failed.
    if let (Some(footer_income), Some(footer_expense)) = (header.footer_income, header.footer_expense) {
        let amounts: Vec<AmountE4> = result.operations.iter().map(|o| o.account_amount.unwrap_or(o.amount)).collect();
        let income = AmountE4::sum(amounts.iter().copied().filter(|a| !a.is_negative()));
        let expense = AmountE4::sum(amounts.iter().copied().filter(|a| a.is_negative()).map(|a| a.magnitude()));
        let mut check = StatementCheck::new(
            StatementCheckKind::FooterTotals,
            income == footer_income && expense == footer_expense,
            true,
        );
        check.missing_income = footer_income - income;
        check.missing_expense = footer_expense - expense;
        result.checks.push(check);
    } else {
        let mut check = StatementCheck::new(StatementCheckKind::FooterTotals, false, true);
        check.violations = 1;
        result.checks.push(check);
    }
    if let (Some(from), Some(to)) = (header.period_from, header.period_to) {
        let outside = result.operations.iter().filter(|o| o.moment.day < from || o.moment.day > to).count() as i64;
        let mut check = StatementCheck::new(StatementCheckKind::DatesInPeriod, outside == 0, false);
        check.violations = outside;
        result.checks.push(check);
    }
}
