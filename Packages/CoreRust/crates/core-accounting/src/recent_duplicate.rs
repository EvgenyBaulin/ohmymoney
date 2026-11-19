//! Port of CoreAccounting/RecentDuplicate.swift.

use core_kit::model::{Transaction, TransactionDraft, TransactionEntry, TransactionKind};
use core_kit::{CalendarContext, Instant};

use crate::operation_link::OperationLink;

/// «Такая же операция уже записана»: a new expense or income that repeats what the owner wrote
/// down moments ago is shown to them before it is added.
pub struct RecentDuplicate;

impl RecentDuplicate {
    /// How long ago an operation was written for a new one to repeat it, in seconds.
    pub const WINDOW_SECONDS: i64 = 5 * 60;

    /// The operation a new `draft` repeats among `recent`: same kind (expense or income), amount
    /// and currency, written within the window before `now` by the owner's own hand, the latest
    /// one. With a `calendar`, also of the same day.
    pub fn match_of<'a>(
        draft: &TransactionDraft,
        recent: &'a [TransactionEntry],
        now: Instant,
        calendar: Option<&CalendarContext>,
    ) -> Option<&'a TransactionEntry> {
        if !matches!(draft.kind, TransactionKind::Expense | TransactionKind::Income) || draft.amount.is_zero() {
            return None;
        }
        let earliest = now.adding_seconds(-Self::WINDOW_SECONDS);
        recent
            .iter()
            .filter(|entry| {
                let written = &entry.transaction;
                written.deleted_at.is_none()
                    && Self::is_the_owners_own(written)
                    && written.kind == draft.kind
                    && written.amount_e4 == draft.amount
                    && written.currency == draft.currency
                    && written.created_at >= earliest
                    && calendar.is_none_or(|c| {
                        c.day_of_recorded(written.occurred_at, written.time_zone_id.as_deref())
                            == c.day_of(draft.occurred_at)
                    })
            })
            .max_by(|l, r| l.transaction.created_at.cmp(&r.transaction.created_at))
    }

    /// Written by the owner: no external id, or the link of a planned payment marked as paid.
    fn is_the_owners_own(transaction: &Transaction) -> bool {
        match &transaction.external_id {
            None => true,
            Some(id) => matches!(OperationLink::from_external_id(Some(id)), Some(OperationLink::Scheduled { .. })),
        }
    }
}
