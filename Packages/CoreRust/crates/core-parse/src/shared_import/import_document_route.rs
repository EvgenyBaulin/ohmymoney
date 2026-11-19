//! Where a shared picture or document goes: a receipt, a statement, a screenshot of a bank's
//! operation, or a question to the owner.

use core_kit::DateOnly;

use crate::quick_entry::BankTextParser;
use crate::receipt::printed_receipt::{PrintedReading, PrintedReceiptReader, RecognizedLine};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportDocumentRoute {
    Statement,
    Receipt,
    Screenshot,
    Unknown,
}

impl ImportDocumentRoute {
    pub fn read(lines: &[RecognizedLine], today: DateOnly, has_receipt_qr: bool, is_statement: bool) -> Self {
        if has_receipt_qr {
            return Self::Receipt;
        }
        if is_statement {
            return Self::Statement;
        }
        let printed = PrintedReceiptReader::read_recognized(lines);
        if let PrintedReading::Receipt(_) = printed {
            return Self::Receipt;
        }
        let joined = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
        if BankTextParser::default().parse(&joined, Some(today)).is_some() {
            return Self::Screenshot;
        }
        if printed == PrintedReading::Bill {
            return Self::Receipt;
        }
        Self::Unknown
    }
}
