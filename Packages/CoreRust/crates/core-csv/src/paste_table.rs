//! A table handed to another application — dragged into Numbers or Mail, or copied: a header row
//! and then the rows, as tab-separated text (what Numbers and Excel read as cells) and as an HTML
//! table (what Mail keeps as a table).
//!
//! The cells are written for a spreadsheet, not for the eye: an amount is a plain number with a
//! dot — no thousands separator, no «−», no currency sign — so Numbers can sum the column, and a
//! day is `YYYY-MM-DD`. That is the opposite of how the screen writes them, on purpose.

use core_kit::model::{TransactionEntry, TransactionKind};
use core_kit::{AmountE4, DateOnly, Uuid};
use unicode_segmentation::UnicodeSegmentation;

use crate::csv_value;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Cell {
    Text(String),
    Amount(AmountE4),
    Day(DateOnly),
    Empty,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct PasteTable {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

impl PasteTable {
    pub fn new(columns: Vec<String>, rows: Vec<Vec<Cell>>) -> Self {
        PasteTable { columns, rows }
    }

    /// The text of a cell as it goes into the file: an amount as `csv_value` writes it.
    pub fn text_of(cell: &Cell) -> String {
        match cell {
            Cell::Text(text) => text.clone(),
            Cell::Amount(amount) => csv_value::amount(*amount),
            Cell::Day(day) => day.iso(),
            Cell::Empty => String::new(),
        }
    }

    /// Tab-separated, one line per row, the header first, a newline after the last row. A tab or
    /// a line break inside a description would start a new cell or row, so it becomes a space:
    /// there is no quoting Numbers, Excel and Mail all read the same way.
    pub fn tab_separated(&self) -> String {
        let mut lines = vec![self.columns.iter().map(|c| flatten(c)).collect::<Vec<_>>().join("\t")];
        for row in &self.rows {
            lines.push(row.iter().map(|cell| flatten(&Self::text_of(cell))).collect::<Vec<_>>().join("\t"));
        }
        lines.join("\n") + "\n"
    }

    /// A plain HTML table: a header row of `th`, a row of `td` for each row; amounts aligned to
    /// the right. Only `&`, `<`, `>` and `"` are escaped.
    pub fn html(&self) -> String {
        let mut out = String::from("<table>\n<tr>");
        for column in &self.columns {
            out += &format!("<th>{}</th>", escape(column));
        }
        out += "</tr>\n";
        for row in &self.rows {
            out += "<tr>";
            for cell in row {
                let text = escape(&Self::text_of(cell));
                if matches!(cell, Cell::Amount(_)) {
                    out += &format!("<td align=\"right\">{text}</td>");
                } else {
                    out += &format!("<td>{text}</td>");
                }
            }
            out += "</tr>\n";
        }
        out + "</table>\n"
    }
}

/// `Character.isNewline` of a whole character ("\r\n" is one).
pub(crate) fn is_newline_character(character: &str) -> bool {
    matches!(character, "\n" | "\r" | "\r\n" | "\u{0B}" | "\u{0C}" | "\u{85}" | "\u{2028}" | "\u{2029}")
}

/// Tabs and line breaks to spaces, character by character ("\r\n" is one character, one space).
pub fn flatten(text: &str) -> String {
    text.graphemes(true).map(|g| if g == "\t" || is_newline_character(g) { " " } else { g }).collect()
}

/// A character is escaped only when it is that very character alone: a mark combined with it
/// makes another character, as Swift compares them.
pub fn escape(text: &str) -> String {
    text.graphemes(true)
        .map(|g| match g {
            "&" => "&amp;",
            "<" => "&lt;",
            ">" => "&gt;",
            "\"" => "&quot;",
            other => other,
        })
        .collect()
}

/// The words of the header and of the kinds, in the interface language.
pub struct Labels<'a> {
    pub day: String,
    pub kind: String,
    pub description: String,
    pub category: String,
    pub account: String,
    pub amount: String,
    pub currency: String,
    pub rubles: String,
    pub kinds: Box<dyn Fn(TransactionKind) -> String + 'a>,
}

/// The operations selected in a list as a `PasteTable`: day, kind, description, category,
/// account, amount, currency and the amount in rubles. The amount is always positive and the kind
/// says which way the money went. With amounts hidden the two amount columns are left out.
pub fn operations_paste_table(
    entries: &[TransactionEntry],
    labels: &Labels<'_>,
    hides_amounts: bool,
    day: &dyn Fn(&core_kit::model::Transaction) -> DateOnly,
    category_name: &dyn Fn(Uuid) -> Option<String>,
    account_name: &dyn Fn(Uuid) -> Option<String>,
) -> PasteTable {
    let mut columns = vec![
        labels.day.clone(),
        labels.kind.clone(),
        labels.description.clone(),
        labels.category.clone(),
        labels.account.clone(),
    ];
    if !hides_amounts {
        columns.extend([labels.amount.clone(), labels.currency.clone(), labels.rubles.clone()]);
    }
    let rows = entries
        .iter()
        .map(|entry| {
            let transaction = &entry.transaction;
            let mut names: Vec<String> = Vec::new();
            for part in &entry.parts {
                let Some(id) = part.category_id else { continue };
                let Some(name) = category_name(id) else { continue };
                if !names.iter().any(|known| crate::swift_text::same(known, &name)) {
                    names.push(name);
                }
            }
            let mut row = vec![
                Cell::Day(day(transaction)),
                Cell::Text((labels.kinds)(transaction.kind)),
                transaction.note.clone().map(Cell::Text).unwrap_or(Cell::Empty),
                if names.is_empty() { Cell::Empty } else { Cell::Text(names.join(", ")) },
                transaction.payment_method_id.and_then(account_name).map(Cell::Text).unwrap_or(Cell::Empty),
            ];
            if !hides_amounts {
                row.extend([
                    Cell::Amount(transaction.amount_e4),
                    Cell::Text(transaction.currency.code.clone()),
                    Cell::Amount(transaction.amount_rub_e4),
                ]);
            }
            row
        })
        .collect();
    PasteTable::new(columns, rows)
}
