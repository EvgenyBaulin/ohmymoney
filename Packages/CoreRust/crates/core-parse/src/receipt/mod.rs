//! Cash receipts: the QR code of a Russian fiscal receipt, a link that names one, the matching
//! of a receipt with the operations of the books, the split of a receipt into categories and the
//! queue of receipts scanned one after another. Nothing here goes to the network.

pub mod printed_receipt;
pub mod receipt_link;
pub mod receipt_match;
pub mod receipt_qr;
pub mod receipt_queue;
pub mod receipt_split;

pub use printed_receipt::{PaperKind, PrintedReading, PrintedReceipt, PrintedReceiptReader, RecognizedLine};
pub use receipt_link::{ReceiptLinkParser, ReceiptLinkReading};
pub use receipt_match::{ReceiptCandidate, ReceiptDraft, ReceiptMatch, ReceiptNearMatch, ReceiptProposal};
pub use receipt_qr::{ReceiptOperation, ReceiptQR, ReceiptQRParser};
pub use receipt_queue::{ReceiptQueue, ReceiptQueueAction, ReceiptQueueOutcome, ReceiptQueuePolicy, ReceiptQueueTally};
pub use receipt_split::{ReceiptSplit, ReceiptSplitLine, ReceiptSplitProblem};

/// `removingPercentEncoding` of Foundation: `%XX` sequences decoded as UTF-8; `None` when a
/// sequence is broken or the bytes are no UTF-8.
pub(crate) fn percent_decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = bytes.get(index + 1..index + 3)?;
            let value = u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?;
            out.push(value);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The `key=value` pairs of a query: keys trimmed and lower-cased, values percent-decoded and
/// trimmed; the first of two equal keys wins.
pub(crate) fn query_values(query: &str) -> std::collections::HashMap<String, String> {
    let mut values = std::collections::HashMap::new();
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let Some((key, value)) = pair.split_once('=') else { continue };
        let key = crate::text_normalizer::lowercased(core_kit::kit::text::trimmed_spaces(key));
        let decoded = percent_decoded(value).unwrap_or_else(|| value.to_string());
        values.entry(key).or_insert_with(|| core_kit::kit::text::trimmed_spaces(&decoded).to_string());
    }
    values
}
