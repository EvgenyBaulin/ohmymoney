//! Amount anchors with dates and vertically centred descriptions on surrounding lines.
use core_kit::{CurrencyCode, DateOnly};
use core_regex::Regex;

use super::statement_descriptions::{StatementRuleSet, date_day, date_moment};
use super::statement_model::*;
use super::statement_parsers::append_pdf_checks;
use super::statement_profile::{StatementPdfTextLayout, StatementProfile};
use super::statement_text::{collapse, digits, parse_amount};

fn groups(regex: Option<&Regex>, text: &str) -> Option<Vec<String>> {
    let regex = regex?;
    let found = regex.first_match(text)?;
    Some((0..=regex.group_count()).map(|i| found.group(i, text).unwrap_or_default().to_string()).collect())
}

struct Anchor {
    line: usize,
    fields: Vec<String>,
    moment: Option<StatementMoment>,
    document: Option<String>,
    posted_on: Option<DateOnly>,
    status: StatementStatus,
    parts: Vec<(usize, String)>,
}

pub(super) fn parse(
    lines: &[String],
    profile: &StatementProfile,
    layout: &StatementPdfTextLayout,
) -> StatementParseResult {
    let regex = |pattern: &str| Regex::new(pattern, false).ok();
    let row = regex(&layout.row_pattern);
    let time = regex(&layout.time_pattern);
    let posted = regex(r"^(\d{2}\.\d{2}\.\d{4})(?:\s+(?!\d{2}:\d{2})(.*))?$");
    let pending = regex(r"^В обработке(?:\s+\d+)?(?:\s+(.*))?$");
    let skips: Vec<Regex> = layout.skip_patterns.iter().filter_map(|p| regex(p)).collect();
    let period = regex(&layout.period_pattern);
    let account = regex(&layout.account_pattern);
    let income = regex(&layout.footer_income_pattern);
    let expense = regex(&layout.footer_expense_pattern);
    let mut header = StatementHeader::default();
    // A blank line (a wide gap on the page) or page furniture ends a table row; the third
    // field numbers the rows, so text of a row goes to the operation of that row.
    let mut content: Vec<(usize, String, usize)> = Vec::new();
    let mut block = 0;
    let mut rows_by_gaps = false;
    let mut in_table = false;
    let mut in_footer = false;
    for (source, raw) in lines.iter().enumerate() {
        let text = collapse(raw);
        if let Some(values) = groups(period.as_ref(), &text) {
            header.period_from = date_day(&values[1]);
            header.period_to = date_day(&values[2]);
        }
        if let Some(values) = groups(account.as_ref(), &text) {
            header.account_number = Some(digits(&values[1]));
        }
        if let Some(values) = groups(income.as_ref(), &text) {
            header.footer_income = parse_amount(&values[1]).map(|a| a.magnitude());
            in_footer = true;
        }
        if let Some(values) = groups(expense.as_ref(), &text) {
            header.footer_expense = parse_amount(&values[1]).map(|a| a.magnitude());
            in_footer = true;
        }
        if text.starts_with("Дата операции Номер") {
            in_table = true;
        }
        // Furniture does not increase distance across page breaks.
        if text.is_empty() || !in_table || in_footer || skips.iter().any(|r| r.is_match(&text)) {
            if content.last().is_some_and(|last| last.2 == block) {
                block += 1;
                if text.is_empty() {
                    rows_by_gaps = true;
                }
            }
            continue;
        }
        content.push((source, text, block));
    }

    let mut anchors: Vec<Anchor> = Vec::new();
    for (index, (_, text, _)) in content.iter().enumerate() {
        let Some(fields) = groups(row.as_ref(), text) else { continue };
        let mut prefix = fields[1].clone();
        let mut moment = None;
        let mut posted_on = None;
        let mut status = StatementStatus::Unknown;
        // The bank's own file puts the executed date (or «В обработке N») in front of the
        // document number on the amount row, and the moment one or two rows above it.
        if let Some(values) = groups(posted.as_ref(), &prefix) {
            posted_on = date_day(&values[1]);
            if posted_on.is_some() {
                status = StatementStatus::Posted;
            }
            prefix = values.get(2).cloned().unwrap_or_default();
        } else if let Some(values) = groups(pending.as_ref(), &prefix) {
            status = StatementStatus::Pending;
            prefix = values[1].clone();
        }
        if let Some(values) = groups(time.as_ref(), &prefix) {
            moment = date_moment(&values[1]);
            prefix = values[2].clone();
        } else {
            let floor = anchors.last().map(|a| a.line as i64).unwrap_or(-1);
            let mut above = index as i64 - 1;
            while above > floor && above >= index as i64 - 3 && moment.is_none() {
                if let Some(values) = groups(time.as_ref(), &content[above as usize].1) {
                    moment = date_moment(&values[1]);
                }
                above -= 1;
            }
        }
        if status == StatementStatus::Unknown
            && let Some((_, below, _)) = content.get(index + 1)
        {
            if let Some(values) = groups(posted.as_ref(), below) {
                posted_on = date_day(&values[1]);
                if posted_on.is_some() {
                    status = StatementStatus::Posted;
                }
            } else if groups(pending.as_ref(), below).is_some() {
                status = StatementStatus::Pending;
            }
        }
        let parts = if fields[4].is_empty() { Vec::new() } else { vec![(index, fields[4].clone())] };
        anchors.push(Anchor {
            line: index,
            fields,
            moment,
            document: if prefix.is_empty() { None } else { Some(prefix) },
            posted_on,
            status,
            parts,
        });
    }
    let anchor_by_line: std::collections::BTreeMap<usize, usize> =
        anchors.iter().enumerate().map(|(owner, anchor)| (anchor.line, owner)).collect();
    let mut previous_part: Option<(usize, String)> = None;
    for (index, (_, text, row_block)) in content.iter().enumerate() {
        if let Some(&owner) = anchor_by_line.get(&index) {
            if let Some((_, text)) = anchors[owner].parts.first() {
                previous_part = Some((owner, text.clone()));
            }
            continue;
        }
        let (description, description_only) = if let Some(values) = groups(time.as_ref(), text) {
            (values[2].clone(), false)
        } else if rows_by_gaps {
            // The bank's file keeps the executed date on the amount row: a date here is text.
            (text.clone(), true)
        } else if let Some(values) = groups(posted.as_ref(), text) {
            (values[2].clone(), false)
        } else if let Some(values) = groups(pending.as_ref(), text) {
            (values[1].clone(), false)
        } else {
            (text.clone(), true)
        };
        if description.is_empty() || anchors.is_empty() {
            continue;
        }
        // Without gaps (text that lost its geometry) the nearest anchor decides instead.
        let row_anchors: Vec<usize> = if rows_by_gaps {
            (0..anchors.len()).filter(|&a| content[anchors[a].line].2 == *row_block).collect()
        } else {
            Vec::new()
        };
        let row_owner = (row_anchors.len() == 1).then(|| row_anchors[0]);
        let continuation_owner = row_owner.or_else(|| {
            previous_part.as_ref().and_then(|(owner, text)| {
                (description_only
                    && (description.chars().next().is_some_and(char::is_lowercase)
                        || leaves_description_unfinished(text)))
                .then_some(*owner)
            })
        });
        let owner = continuation_owner.unwrap_or_else(|| {
            let mut nearest = 0;
            for candidate in 1..anchors.len() {
                // Later anchor wins a tie, unless the part above is being continued.
                if anchors[candidate].line.abs_diff(index) <= anchors[nearest].line.abs_diff(index) {
                    nearest = candidate;
                }
            }
            nearest
        });
        anchors[owner].parts.push((index, description.clone()));
        previous_part = Some((owner, description));
    }

    let mut result = StatementParseResult {
        profile_id: profile.id.clone(),
        header,
        operations: Vec::new(),
        declined: Vec::new(),
        unparsed: Vec::new(),
        checks: Vec::new(),
        used_legacy_encoding: false,
    };
    let rules = StatementRuleSet::new(&profile.description_rules);
    for (position, anchor) in anchors.iter_mut().enumerate() {
        let amount = parse_amount(&anchor.fields[2]);
        let Some(moment) = anchor.moment else {
            result.unparsed.push(StatementUnparsedLine {
                source_index: content[anchor.line].0 as i64,
                reason: StatementUnparsedReason::BadDate,
                amount,
            });
            continue;
        };
        let Some(amount) = amount else {
            result.unparsed.push(StatementUnparsedLine {
                source_index: content[anchor.line].0 as i64,
                reason: StatementUnparsedReason::BadAmount,
                amount: None,
            });
            continue;
        };
        anchor.parts.sort_by_key(|p| p.0);
        let description = collapse(&join_wrapped(anchor.parts.iter().map(|p| p.1.as_str()), rows_by_gaps));
        let card = &anchor.fields[5];
        let account_amount = parse_amount(&anchor.fields[3]);
        let mut operation = ImportedOperation {
            profile_id: profile.id.clone(),
            source_index: position as i64,
            account_ref: result.header.account_number.clone().unwrap_or_default(),
            card_tail: if card.is_empty() { None } else { Some(card.clone()) },
            moment,
            posted_on: anchor.posted_on,
            status: anchor.status,
            amount,
            currency: CurrencyCode::new("RUB"),
            account_amount,
            account_currency: account_amount.map(|_| CurrencyCode::new("RUB")),
            description: description.clone(),
            document_id: anchor.document.clone(),
            ..ImportedOperation::default()
        };
        if let Some(reading) = rules.read(&description, !amount.is_negative(), !card.is_empty()) {
            operation.apply(&reading);
        }
        result.operations.push(operation);
    }
    append_pdf_checks(&mut result);
    result
}

/// The lines of a wrapped cell as one text. In the bank's own layout (`at_gaps`) a line that
/// ends in a hyphen, comma, full stop or slash was broken right after it, inside the text,
/// where the bank's CSV has no space; any other break was a space.
fn join_wrapped<'a>(parts: impl Iterator<Item = &'a str>, at_gaps: bool) -> String {
    let mut text = String::new();
    for part in parts {
        if text.chars().next_back().is_some_and(|last| !at_gaps || !"-,./".contains(last)) {
            text.push(' ');
        }
        text.push_str(part);
    }
    text
}

fn leaves_description_unfinished(text: &str) -> bool {
    if text.chars().next_back().is_some_and(|last| ['-', '‐', '‑', '–', '—', ','].contains(&last)) {
        return true;
    }
    let last_word = text.split(' ').next_back().unwrap_or_default();
    let word = last_word.strip_suffix(':').unwrap_or(last_word).to_lowercase();
    [
        "банк",
        "получателя",
        "сообщение",
        "средств",
        "на",
        "по",
        "в",
        "с",
        "со",
        "к",
        "от",
        "для",
        "из",
        "о",
        "об",
        "до",
        "через",
        "за",
    ]
    .contains(&word.as_str())
}
