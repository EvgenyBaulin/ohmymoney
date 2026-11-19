//! A link that names a receipt: the tax service's check page, an OFD's page, a bare code. It
//! is read for the numbers of the receipt; nothing is fetched.

use core_kit::kit::text;
use core_kit::model::ReceiptNumbers;

use super::receipt_qr::{ReceiptQR, ReceiptQRParser};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReceiptLinkReading {
    Receipt(ReceiptQR),
    KeyOnly(ReceiptNumbers),
}

pub struct ReceiptLinkParser;

fn is_link_separator(c: char) -> bool {
    text::is_whitespace_or_newline(c) || "<>\"'()[]{}«»".contains(c)
}

impl ReceiptLinkParser {
    pub fn read(written: &str) -> Option<ReceiptLinkReading> {
        for token in Self::links(written) {
            if let Some(reading) = Self::reading_of_link(&token) {
                return Some(reading);
            }
        }
        // A bare code (`t=…&s=…&fn=…`) is not a link, but the paper code parses the same way.
        ReceiptQRParser::parse(written).map(ReceiptLinkReading::Receipt)
    }

    pub fn links(written: &str) -> Vec<String> {
        written
            .split(is_link_separator)
            .filter_map(|word| {
                let lowered = crate::text_normalizer::lowercased(word);
                if !lowered.starts_with("http://") && !lowered.starts_with("https://") {
                    return None;
                }
                let cleaned = word.replace("&amp;", "&").replace("&#38;", "&");
                Some(cleaned.trim_end_matches(['.', ',', ';', ':', '!']).to_string())
            })
            .collect()
    }

    fn reading_of_link(link: &str) -> Option<ReceiptLinkReading> {
        // The query may sit after a `#` (a hash route) or before it; the fragment of a plain
        // link is not part of the last value.
        let mut address = link;
        if let Some(hash) = address.find('#') {
            let fragment = &address[hash + 1..];
            address = if fragment.contains('?') { fragment } else { &address[..hash] };
        }
        if let Some(receipt) = ReceiptQRParser::parse(address) {
            return Some(ReceiptLinkReading::Receipt(receipt));
        }
        let values = match address.rfind('?') {
            Some(question) => super::query_values(&address[question + 1..]),
            None => Default::default(),
        };
        if let Some(numbers) = ReceiptNumbers::new(
            values.get("fn").map(String::as_str),
            values.get("i").map(String::as_str),
            values.get("fp").map(String::as_str),
            None,
        ) {
            return Some(ReceiptLinkReading::KeyOnly(numbers));
        }
        Self::path_key(address).map(ReceiptLinkReading::KeyOnly)
    }

    /// `…/<16 digits of the drive>/<document>/<sign>…` in the path of the link.
    fn path_key(address: &str) -> Option<ReceiptNumbers> {
        let after_scheme = address.split_once("://").map_or(address, |(_, rest)| rest);
        let path_start = after_scheme.find('/')?;
        let path = &after_scheme[path_start..];
        let path = path.split(['?', '#']).next().unwrap_or("");
        let parts: Vec<String> = path
            .split('/')
            .filter(|p| !p.is_empty())
            .map(|p| super::percent_decoded(p).unwrap_or_else(|| p.to_string()))
            .collect();
        for index in 0..parts.len() {
            if index + 2 >= parts.len() {
                break;
            }
            let drive = &parts[index];
            if drive.len() != 16 || !drive.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            if let Some(numbers) =
                ReceiptNumbers::new(Some(drive), Some(&parts[index + 1]), Some(&parts[index + 2]), None)
            {
                return Some(numbers);
            }
        }
        None
    }
}
