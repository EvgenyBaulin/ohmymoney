//! Port of CoreAccounting/QuickEntry/RepeatDay.swift.

use core_kit::model::{
    CategorySource, PartDraft, ReimbursementStatus, TransactionDraft, TransactionEntry, TransactionKind,
};
use core_kit::{CalendarContext, DateOnly, Uuid};

/// One operation offered again, ticked.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RepeatProposal {
    /// The operation it repeats.
    pub id: Uuid,
    pub draft: TransactionDraft,
    pub is_selected: bool,
}

/// «Повторить вчера».
pub struct RepeatDay;

impl RepeatDay {
    /// An expense the owner typed, nothing the app wrote, no debt and no goal.
    pub fn is_repeatable(entry: &TransactionEntry) -> bool {
        let t = &entry.transaction;
        if t.kind != TransactionKind::Expense
            || t.is_deleted()
            || t.import_batch_id.is_some()
            || t.debt_id.is_some()
            || t.credit_debt_id.is_some()
            || entry.parts.iter().any(|p| p.goal_id.is_some() || p.category_source == CategorySource::System)
        {
            return false;
        }
        !t.external_id.as_deref().is_some_and(|k| !k.is_empty())
    }

    /// The operations of `source_day`, each as a draft for `target_day` at the same time of day.
    pub fn proposals(
        entries: &[TransactionEntry],
        source_day: DateOnly,
        target_day: DateOnly,
        calendar: &CalendarContext,
    ) -> Vec<RepeatProposal> {
        let mut chosen: Vec<&TransactionEntry> = entries
            .iter()
            .filter(|e| {
                Self::is_repeatable(e)
                    && calendar.day_of_recorded(e.transaction.occurred_at, e.transaction.time_zone_id.as_deref())
                        == source_day
            })
            .collect();
        chosen.sort_by_key(|e| e.transaction.occurred_at);
        chosen
            .into_iter()
            .map(|e| RepeatProposal { id: e.id(), draft: Self::draft(e, target_day, calendar), is_selected: true })
            .collect()
    }

    pub(crate) fn draft(entry: &TransactionEntry, day: DateOnly, calendar: &CalendarContext) -> TransactionDraft {
        let t = &entry.transaction;
        let zone_id = t.time_zone_id.as_deref();
        let clock = calendar.time_of_day_recorded(t.occurred_at, zone_id);
        let zone = CalendarContext::in_zone(calendar.zone_recorded_in(zone_id));
        TransactionDraft {
            kind: t.kind,
            occurred_at: zone.moment(day, clock.hour, clock.minute),
            currency: t.currency.clone(),
            amount: t.amount_e4,
            amount_expression: t.amount_expr.clone(),
            note: t.note.clone(),
            place_id: t.place_id,
            payment_method_id: t.payment_method_id,
            parts: entry
                .parts
                .iter()
                .map(|p| PartDraft {
                    category_id: p.category_id,
                    category_source: p.category_source,
                    quality: p.quality,
                    quality_source: p.quality_source,
                    amount: p.amount_e4,
                    for_whom: p.for_whom,
                    for_person_id: p.for_person_id,
                    reimbursable: p.reimbursable,
                    debtor_person_id: p.debtor_person_id,
                    reimbursement_status: if p.reimbursable { Some(ReimbursementStatus::Expected) } else { None },
                    event_id: p.event_id,
                    note: p.note.clone(),
                    ..Default::default()
                })
                .collect(),
            card_id: t.card_id,
            ..Default::default()
        }
    }
}
