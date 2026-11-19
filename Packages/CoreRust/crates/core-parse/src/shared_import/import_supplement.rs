//! «Дополнить»: what a recognised purchase adds to an operation the owner already wrote. Only
//! fields the owner left empty are filled — the note, the time, the merchant code; the kind,
//! the sum, the currency, the account, the parts and their categories are the owner's and are
//! never touched, so a split operation keeps its parts as they are.

use std::collections::HashSet;

use core_kit::CalendarContext;
use core_kit::kit::text;
use core_kit::model::{MerchantCode, TransactionEntry};

use super::import_match::RecognizedPurchase;
use crate::screenshot_match::ScreenshotMatch;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportSupplementField {
    Note,
    Time,
    Mcc,
}

pub struct ImportSupplement;

impl ImportSupplement {
    /// The operation with the empty fields filled from `item`, and which were. The time is
    /// filled only for an operation with no time of its own and only on the operation's own
    /// day: the picture's clock is read in the zone the operation was recorded in, and an
    /// operation is never moved to another day.
    pub fn fill(
        entry: &TransactionEntry,
        item: &RecognizedPurchase,
        calendar: &CalendarContext,
    ) -> (TransactionEntry, HashSet<ImportSupplementField>) {
        let mut result = entry.clone();
        let mut filled = HashSet::new();
        let transaction = &entry.transaction;
        let note = text::trimmed(transaction.note.as_deref().unwrap_or(""));
        let merchant = text::trimmed(item.merchant.as_deref().unwrap_or(""));
        if note.is_empty() && !merchant.is_empty() {
            result.transaction.note = Some(merchant.to_string());
            filled.insert(ImportSupplementField::Note);
        }
        if let Some(time) = item.time
            && !ScreenshotMatch::has_own_time(transaction.occurred_at, transaction.time_zone_id.as_deref(), calendar)
        {
            let zone = CalendarContext::in_zone(calendar.zone_recorded_in(transaction.time_zone_id.as_deref()));
            let day = zone.day_of(transaction.occurred_at);
            let moment = zone.moment(day, time.hour, time.minute);
            if day == item.day && moment != transaction.occurred_at {
                result.transaction.occurred_at = moment;
                filled.insert(ImportSupplementField::Time);
            }
        }
        if transaction.mcc.is_none()
            && let Some(code) = MerchantCode::normalized(item.mcc.as_deref())
        {
            result.transaction.mcc = Some(code);
            filled.insert(ImportSupplementField::Mcc);
        }
        (result, filled)
    }
}
