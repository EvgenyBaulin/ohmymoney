//! Where a shared document goes.
#![allow(non_snake_case)]

use core_kit::DateOnly;
use core_parse::receipt::RecognizedLine;
use core_parse::shared_import::ImportDocumentRoute;

fn route_with(source: &str, qr: bool, statement: bool) -> ImportDocumentRoute {
    let lines: Vec<RecognizedLine> =
        source.split('\n').map(|l| RecognizedLine { text: l.to_string(), confidence: 0.95 }).collect();
    ImportDocumentRoute::read(&lines, DateOnly::new(2026, 11, 11), qr, statement)
}

fn route(source: &str) -> ImportDocumentRoute {
    route_with(source, false, false)
}

#[test]
fn recognisedStatementsStayInStatementImport() {
    assert_eq!(route_with("Покупка 450 ₽. Карта *7788", false, true), ImportDocumentRoute::Statement);
}

#[test]
fn fiscalQRHasPriorityOverPrintedBankText() {
    assert_eq!(route_with("Покупка 450 ₽. Карта *7788", true, false), ImportDocumentRoute::Receipt);
}

#[test]
fn receiptsAndGuestBillsKeepTheirExistingRules() {
    assert_eq!(route("Sample Market LLC\nCəmi: 7.40 ₼\nTarix 02.11.2026\nVaxt 10:15"), ImportDocumentRoute::Receipt);
    assert_eq!(route("Предварительный счёт\nИтого 450\n11.11.2026 12:45"), ImportDocumentRoute::Receipt);
}

#[test]
fn bankOperationPicturesGoToScreenshotMatching() {
    assert_eq!(route("MIR-3230 12:45 Покупка 1250р PYATEROCHKA Баланс: 52340.11р"), ImportDocumentRoute::Screenshot);
    assert_eq!(route("MIR-3230 12:45 Покупка 1250р PYATEROCHKA\nСчёт списания"), ImportDocumentRoute::Screenshot);
}

#[test]
fn unrecognisedDocumentsAskInsteadOfGuessing() {
    assert_eq!(route("synthetic unreadable document"), ImportDocumentRoute::Unknown);
    assert_eq!(route(""), ImportDocumentRoute::Unknown);
}
