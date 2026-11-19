//! The matching of a scanned receipt with the operations of the books.

use std::cmp::Ordering;

use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::model::{ReceiptNumbers, TransactionKind};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Instant, Uuid};

use super::receipt_qr::ReceiptQR;

/// An operation of the books as the matching of a receipt sees it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReceiptCandidate {
    pub id: Uuid,
    pub kind: TransactionKind,
    pub occurred_at: Instant,
    /// The zone the operation was recorded in (`None`: the books' own).
    pub time_zone_id: Option<String>,
    pub currency: CurrencyCode,
    pub amount_e4: AmountE4,
    /// The numbers of the receipt the operation already holds; `None`: none.
    pub receipt: Option<ReceiptNumbers>,
}

impl ReceiptCandidate {
    pub fn new(id: Uuid, kind: TransactionKind, occurred_at: Instant, amount_e4: AmountE4) -> Self {
        ReceiptCandidate {
            id,
            kind,
            occurred_at,
            time_zone_id: None,
            currency: CurrencyCode::rub(),
            amount_e4,
            receipt: None,
        }
    }
}

/// What to offer for a scanned receipt.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReceiptProposal {
    /// The same receipt is already on an operation: nothing is written, the operation is shown.
    AlreadyRecorded(ReceiptCandidate),
    /// An operation of the same sum a day either way: add the time of the receipt (and a photo).
    /// `moment` is on the clock of the zone the operation was recorded in; `others` are further
    /// operations that fit, nearest first.
    Supplement { found: ReceiptCandidate, moment: Instant, others: Vec<ReceiptCandidate> },
    /// Nothing fits: a new operation with the sum, the day and the time of the receipt.
    New(ReceiptDraft),
}

/// An operation that nearly fits a receipt, and why: the sum differs by `sum_difference_e4`
/// (the operation's minus the receipt's) and the operation's own day is `day_offset` days from
/// the receipt's (−1 the day before, 0 the same day, 1 the day after).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReceiptNearMatch {
    pub candidate: ReceiptCandidate,
    pub sum_difference_e4: i64,
    pub day_offset: i64,
}

impl ReceiptNearMatch {
    /// The sums differ by no more than a rouble: a rounding, not a tip or another purchase.
    pub fn is_rounding(&self) -> bool {
        self.sum_difference_e4.abs() <= ReceiptMatch::ROUNDING_E4
    }
}

/// The fields of a new operation read from a receipt.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReceiptDraft {
    pub kind: TransactionKind,
    pub currency: CurrencyCode,
    pub amount_e4: AmountE4,
    pub moment: Instant,
    pub day: DateOnly,
    pub time: TimeOfDay,
    /// Operations of the same kind that are close without being the same: the sum differs by a
    /// rounding or a tip and the moment is within a day. Offered to choose from, never taken for
    /// the receipt's own.
    pub similar: Vec<ReceiptCandidate>,
    /// The same operations as `similar`, each with what makes it close.
    pub nearby: Vec<ReceiptNearMatch>,
    /// Smaller operations of the same kind and currency written for the day of the receipt that
    /// hold no receipt yet: a purchase paid in two ways was entered as two operations, and a
    /// third one for the whole receipt would count it twice. Nearest to the receipt's moment
    /// first.
    pub same_day: Vec<ReceiptCandidate>,
    /// Two to four of `same_day` that add up to the sum of the receipt exactly.
    pub split_parts: Vec<ReceiptCandidate>,
}

pub struct ReceiptMatch;

fn millis_apart(left: Instant, right: Instant) -> i64 {
    left.millis_since(right).abs()
}

fn by_id(left: &ReceiptCandidate, right: &ReceiptCandidate) -> Ordering {
    left.id.uuid_string().cmp(&right.id.uuid_string())
}

fn zone_calendar(calendar: &CalendarContext, zone_id: Option<&str>) -> CalendarContext {
    CalendarContext::in_zone(calendar.zone_recorded_in(zone_id))
}

impl ReceiptMatch {
    /// The largest difference that is still a rounding to the rouble: 1 ₽.
    pub const ROUNDING_E4: i64 = 10_000;
    /// The longest distance between the moment of the receipt and the operation's, in seconds.
    pub const WINDOW: i64 = 24 * 3_600;
    /// How many operations of the day are looked at for a split: the combinations stay few.
    pub const SAME_DAY_LIMIT: usize = 12;

    /// Looks for an operation of the receipt's kind with the same sum, whose own day (in the
    /// zone it was recorded in) is the day of the receipt, the day before or the day after. The
    /// nearest to the receipt's moment comes first. An operation that already holds this very
    /// receipt comes before everything; one that holds another receipt is never offered.
    pub fn propose(receipt: &ReceiptQR, all: &[ReceiptCandidate], calendar: &CalendarContext) -> ReceiptProposal {
        if let Some(holder) = Self::recorded(receipt, all) {
            return ReceiptProposal::AlreadyRecorded(holder);
        }
        let candidates: Vec<ReceiptCandidate> = all.iter().filter(|c| c.receipt.is_none()).cloned().collect();
        let moment = receipt.moment(calendar);
        let kind = receipt.operation.transaction_kind();
        let mut fitting: Vec<(ReceiptCandidate, i64, i64)> = candidates
            .iter()
            .filter(|c| c.kind == kind && c.currency == receipt.currency && c.amount_e4 == receipt.amount_e4)
            .filter_map(|candidate| {
                let day = calendar.day_of_recorded(candidate.occurred_at, candidate.time_zone_id.as_deref());
                let apart = Self::days_between(day, receipt.day, calendar).abs();
                (apart <= 1).then(|| (candidate.clone(), apart, millis_apart(candidate.occurred_at, moment)))
            })
            .collect();
        fitting.sort_by(|a, b| a.1.cmp(&b.1).then(a.2.cmp(&b.2)).then_with(|| by_id(&a.0, &b.0)));
        let mut fitting: Vec<ReceiptCandidate> = fitting.into_iter().map(|(c, _, _)| c).collect();
        if !fitting.is_empty() {
            let first = fitting.remove(0);
            // The receipt's clock is the shop's: it is read in the zone the operation was
            // recorded in.
            let zone = zone_calendar(calendar, first.time_zone_id.as_deref());
            return ReceiptProposal::Supplement { moment: receipt.moment(&zone), found: first, others: fitting };
        }
        let mut draft = Self::draft(receipt, calendar);
        draft.nearby = Self::nearby(receipt, &candidates, calendar);
        draft.similar = draft.nearby.iter().map(|n| n.candidate.clone()).collect();
        draft.same_day = Self::same_day(receipt, &candidates, calendar);
        draft.split_parts = Self::split(receipt.amount_e4, &draft.same_day);
        ReceiptProposal::New(draft)
    }

    /// The operation that already holds the receipt: the same drive and document number and no
    /// other fiscal sign. A receipt without a key is never recorded; of several holders the
    /// earliest recorded comes first.
    pub fn recorded(receipt: &ReceiptQR, candidates: &[ReceiptCandidate]) -> Option<ReceiptCandidate> {
        Self::recorded_numbers(&receipt.numbers()?, candidates)
    }

    /// The same for the bare numbers of a receipt (a link that names it without a sum).
    pub fn recorded_numbers(numbers: &ReceiptNumbers, candidates: &[ReceiptCandidate]) -> Option<ReceiptCandidate> {
        candidates
            .iter()
            .filter(|c| c.receipt.as_ref().is_some_and(|r| r.is_same_receipt(numbers)))
            .min_by(|a, b| a.occurred_at.cmp(&b.occurred_at).then_with(|| by_id(a, b)))
            .cloned()
    }

    /// The largest difference of sums that still looks like the same purchase: 5 % of the
    /// receipt.
    pub fn tolerance(receipt: AmountE4) -> i64 {
        receipt.raw / 20
    }

    /// Operations of the receipt's kind whose sum is within `tolerance` of the receipt (but not
    /// the same) and whose moment is within `WINDOW` of the receipt's; the nearest sum first,
    /// then the nearest moment. A suggestion only: the owner picks it.
    pub fn similar(
        receipt: &ReceiptQR,
        candidates: &[ReceiptCandidate],
        calendar: &CalendarContext,
    ) -> Vec<ReceiptCandidate> {
        Self::nearby(receipt, candidates, calendar).into_iter().map(|n| n.candidate).collect()
    }

    /// `similar` with the reason each operation is offered. The receipt carries the shop's
    /// clock, so it is read on the clock of the zone each operation was recorded in.
    pub fn nearby(
        receipt: &ReceiptQR,
        candidates: &[ReceiptCandidate],
        calendar: &CalendarContext,
    ) -> Vec<ReceiptNearMatch> {
        let kind = receipt.operation.transaction_kind();
        let allowed = Self::tolerance(receipt.amount_e4);
        let mut found: Vec<(ReceiptNearMatch, i64, i64)> = candidates
            .iter()
            .filter(|c| c.kind == kind && c.currency == receipt.currency && c.receipt.is_none())
            .filter_map(|candidate| {
                let difference = candidate.amount_e4.raw - receipt.amount_e4.raw;
                let zone = zone_calendar(calendar, candidate.time_zone_id.as_deref());
                let distance = millis_apart(candidate.occurred_at, receipt.moment(&zone));
                if difference == 0 || difference.abs() > allowed || distance > Self::WINDOW * 1_000 {
                    return None;
                }
                let day = calendar.day_of_recorded(candidate.occurred_at, candidate.time_zone_id.as_deref());
                let near = ReceiptNearMatch {
                    candidate: candidate.clone(),
                    sum_difference_e4: difference,
                    day_offset: Self::days_between(receipt.day, day, calendar),
                };
                Some((near, difference.abs(), distance))
            })
            .collect();
        found.sort_by(|a, b| a.1.cmp(&b.1).then(a.2.cmp(&b.2)).then_with(|| by_id(&a.0.candidate, &b.0.candidate)));
        found.into_iter().map(|(n, _, _)| n).collect()
    }

    /// The operations of the receipt's kind and currency with no receipt, recorded on the day of
    /// the receipt, each smaller than the receipt; the nearest to its moment first.
    pub fn same_day(
        receipt: &ReceiptQR,
        candidates: &[ReceiptCandidate],
        calendar: &CalendarContext,
    ) -> Vec<ReceiptCandidate> {
        let moment = receipt.moment(calendar);
        let kind = receipt.operation.transaction_kind();
        let mut found: Vec<ReceiptCandidate> = candidates
            .iter()
            .filter(|c| {
                c.kind == kind
                    && c.currency == receipt.currency
                    && c.receipt.is_none()
                    && c.amount_e4.raw > 0
                    && c.amount_e4 < receipt.amount_e4
                    && calendar.day_of_recorded(c.occurred_at, c.time_zone_id.as_deref()) == receipt.day
            })
            .cloned()
            .collect();
        found.sort_by(|a, b| {
            millis_apart(a.occurred_at, moment).cmp(&millis_apart(b.occurred_at, moment)).then_with(|| by_id(a, b))
        });
        found.truncate(Self::SAME_DAY_LIMIT);
        found
    }

    /// The fewest of `parts` (two to four) whose sums add up to `total` exactly, in the order
    /// they are given; empty when none do.
    pub fn split(total: AmountE4, parts: &[ReceiptCandidate]) -> Vec<ReceiptCandidate> {
        if parts.len() < 2 {
            return Vec::new();
        }
        fn search(parts: &[ReceiptCandidate], start: usize, left: i64, need: usize, chosen: &mut Vec<usize>) -> bool {
            if need == 0 {
                return left == 0;
            }
            for index in start..parts.len() {
                let raw = parts[index].amount_e4.raw;
                if raw > left {
                    continue;
                }
                chosen.push(index);
                if search(parts, index + 1, left - raw, need - 1, chosen) {
                    return true;
                }
                chosen.pop();
            }
            false
        }
        for size in 2..=parts.len().min(4) {
            let mut chosen = Vec::new();
            if search(parts, 0, total.raw, size, &mut chosen) {
                return chosen.into_iter().map(|i| parts[i].clone()).collect();
            }
        }
        Vec::new()
    }

    /// A new operation with the sum, the day and the time of the receipt, on the clock of
    /// `calendar`.
    pub fn draft(receipt: &ReceiptQR, calendar: &CalendarContext) -> ReceiptDraft {
        ReceiptDraft {
            kind: receipt.operation.transaction_kind(),
            currency: receipt.currency.clone(),
            amount_e4: receipt.amount_e4,
            moment: receipt.moment(calendar),
            day: receipt.day,
            time: receipt.time,
            similar: Vec::new(),
            nearby: Vec::new(),
            same_day: Vec::new(),
            split_parts: Vec::new(),
        }
    }

    /// Whole days between the starts of two days, rounded: a day with the clocks moved is 23 or
    /// 25 hours long.
    pub(crate) fn days_between(from: DateOnly, to: DateOnly, calendar: &CalendarContext) -> i64 {
        let millis = calendar.start_of_day(to).millis_since(calendar.start_of_day(from));
        let day = 86_400_000;
        // Half away from zero, as `rounded()`.
        if millis >= 0 { (millis + day / 2) / day } else { -((-millis + day / 2) / day) }
    }
}
