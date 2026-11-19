//! A format proposed from a text the scanner read: the shop, the amount, the balance, the card
//! and the time become groups, everything else is kept as it was written, with digits and
//! spaces loosened.

use core_kit::AmountE4;
use core_kit::kit::character;
use core_kit::kit::text;
use core_kit::model::TransactionKind;

use super::format::{SmsColumn, SmsFormat};
use super::sms_format_library::SmsFormatLibrary;
use super::sms_format_reading::SmsFormatNumbers;
use super::sms_format_validator::SmsFormatValidator;
use crate::quick_entry::bank_message::BankMessage;
use crate::regex::Regex;

pub struct SmsFormatProposal;

struct Piece {
    range: std::ops::Range<usize>,
    column: SmsColumn,
}

fn overlap(a: &std::ops::Range<usize>, b: &std::ops::Range<usize>) -> bool {
    a.start < b.end && b.start < a.end
}

impl SmsFormatProposal {
    pub(crate) const SAMPLE_SHOP: &'static str = "SAMPLE SHOP";

    pub fn propose(source_text: &str, message: &BankMessage, id: &str) -> Option<SmsFormat> {
        let trimmed = text::trimmed(source_text);
        let source = text::characters(trimmed);
        if source.is_empty() || source.len() > SmsFormatLibrary::LONGEST_TEXT {
            return None;
        }
        let is_number = |i: usize| character::is_number(source[i]);
        let is_space = |i: usize| character::is_whitespace(source[i]);
        let mut pieces: Vec<Piece> = Vec::new();
        let overlaps =
            |pieces: &[Piece], range: &std::ops::Range<usize>| pieces.iter().any(|p| overlap(&p.range, range));
        // The shop first: it is the part that may contain digits.
        if let Some(merchant) = message.merchant.as_deref().filter(|m| !m.is_empty())
            && let Some(range) = Self::find(&text::characters(merchant), &source)
        {
            pieces.push(Piece { range, column: SmsColumn::Payee });
        }
        // Numbers, left to right: the first that is the amount, the first that is the balance.
        let mut wanted: Vec<(AmountE4, SmsColumn)> = vec![(
            message.money.amount,
            if message.operation.kind() == TransactionKind::Expense { SmsColumn::Outcome } else { SmsColumn::Income },
        )];
        if let Some(balance) = &message.balance {
            wanted.push((balance.amount, SmsColumn::Balance));
        }
        let mut cursor = 0;
        let (mut used_amount, mut used_balance) = (false, false);
        while cursor < source.len() {
            if !is_number(cursor) || overlaps(&pieces, &(cursor..cursor + 1)) {
                cursor += 1;
                continue;
            }
            let mut end = cursor;
            while end < source.len()
                && (is_number(end)
                    || source[end] == "."
                    || source[end] == ","
                    || (is_space(end)
                        && end + 1 < source.len()
                        && is_number(end + 1)
                        && end > cursor
                        && is_number(end - 1)))
            {
                end += 1;
            }
            while end > cursor && !is_number(end - 1) {
                end -= 1;
            }
            let token = source[cursor..end].concat();
            let range = cursor..end;
            if !overlaps(&pieces, &range)
                && let Some(value) = SmsFormatNumbers::amount(&token)
            {
                if !used_amount && value == wanted[0].0 {
                    pieces.push(Piece { range, column: wanted[0].1.clone() });
                    used_amount = true;
                } else if !used_balance && wanted.len() > 1 && value == wanted[1].0 {
                    pieces.push(Piece { range, column: SmsColumn::Balance });
                    used_balance = true;
                }
            }
            cursor = end.max(cursor + 1);
        }
        if !used_amount {
            return None;
        }
        if let Some(digits) = &message.card_last4 {
            let mut from = 0;
            while from + 4 <= source.len() {
                let range = from..from + 4;
                if source[range.clone()].concat() == *digits
                    && !overlaps(&pieces, &range)
                    && (from == 0 || !is_number(from - 1))
                    && (from + 4 == source.len() || !is_number(from + 4))
                {
                    let column = if message.is_account_digits { SmsColumn::Account } else { SmsColumn::Card };
                    pieces.push(Piece { range, column });
                    break;
                }
                from += 1;
            }
        }
        if message.time.is_some() {
            for index in 0..source.len().saturating_sub(4) {
                if !is_number(index) || overlaps(&pieces, &(index..index + 5)) {
                    continue;
                }
                let candidate = &source[index..(index + 5).min(source.len())];
                if candidate.len() == 5 && candidate[2] == ":" && SmsFormatNumbers::clock(&candidate.concat()).is_some()
                {
                    pieces.push(Piece { range: index..index + 5, column: SmsColumn::Time });
                    break;
                }
            }
        }
        pieces.sort_by_key(|p| p.range.start);
        let mut pattern = String::from("^");
        let mut example = String::new();
        let mut columns = Vec::new();
        let mut index = 0;
        let literal = |range: std::ops::Range<usize>, pattern: &mut String, example: &mut String| {
            let mut position = range.start;
            while position < range.end {
                let current = source[position];
                if is_number(position) {
                    while position < range.end && is_number(position) {
                        position += 1;
                    }
                    pattern.push_str(r"\d+");
                    example.push('1');
                } else if is_space(position) {
                    while position < range.end && is_space(position) {
                        position += 1;
                    }
                    pattern.push_str(r"\s+");
                    example.push(' ');
                } else {
                    pattern.push_str(&Regex::escaped(current));
                    example.push_str(current);
                    position += 1;
                }
            }
        };
        for piece in &pieces {
            literal(index..piece.range.start, &mut pattern, &mut example);
            match piece.column {
                SmsColumn::Payee => {
                    pattern.push_str("(.+?)");
                    example.push_str(Self::SAMPLE_SHOP);
                }
                SmsColumn::Card | SmsColumn::Account => {
                    pattern.push_str(r"(\d{4})");
                    example.push_str("1111");
                }
                SmsColumn::Time => {
                    pattern.push_str(r"(\d{1,2}:\d{2})");
                    example.push_str("11:11");
                }
                _ => {
                    pattern.push_str(r"(\d[\d\s]*(?:[.,]\d+)?)");
                    example.push_str(if piece.column == SmsColumn::Balance { "1000" } else { "100" });
                }
            }
            columns.push(piece.column.clone());
            index = piece.range.end;
        }
        literal(index..source.len(), &mut pattern, &mut example);
        pattern.push('$');
        let mut format = SmsFormat::new(id, &pattern, columns, vec![example]);
        format.bank = message.bank;
        format.operation = Some(message.operation);
        // A tidy example may start or end with spaces the text did not have.
        format.examples = format.examples.iter().map(|e| text::trimmed_spaces(e).to_string()).collect();
        if !SmsFormatValidator::problems(&format, &[]).is_empty() {
            return None;
        }
        Some(format)
    }

    fn find(needle: &[&str], haystack: &[&str]) -> Option<std::ops::Range<usize>> {
        if needle.is_empty() || needle.len() > haystack.len() {
            return None;
        }
        let lowered: Vec<String> = needle.iter().map(|c| text::lowercased(c)).collect();
        (0..=haystack.len() - needle.len())
            .find(|start| (0..needle.len()).all(|offset| text::lowercased(haystack[start + offset]) == lowered[offset]))
            .map(|start| start..start + needle.len())
    }
}
