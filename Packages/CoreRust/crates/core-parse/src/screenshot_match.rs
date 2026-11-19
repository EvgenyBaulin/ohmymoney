//! A bank screenshot against the operations of one account: which recorded operation it shows.
//! Every result is a proposal for the owner to choose, never an automatic merge.

use std::cmp::Ordering;

use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::model::{TransactionEntry, TransactionKind, Transfer};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Instant, Uuid};

use crate::receipt::ReceiptMatch;

/// One operation or one side of a transfer on the account selected for a screenshot.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ScreenshotCandidate {
    pub id: Uuid,
    pub account_id: Uuid,
    pub kind: TransactionKind,
    pub currency: CurrencyCode,
    pub amount: AmountE4,
    pub occurred_at: Instant,
    pub time_zone_id: Option<String>,
    pub is_transfer: bool,
    /// What the account was charged when the operation is in another currency than the
    /// account: a bank screenshot of a purchase abroad shows this sum. `None` when the operation
    /// is in the account's own currency.
    pub charged_currency: Option<CurrencyCode>,
    pub charged_amount: Option<AmountE4>,
    /// The operation's note: where the purchase was, as the owner wrote it.
    pub note: Option<String>,
}

impl ScreenshotCandidate {
    pub fn new(
        id: Uuid,
        account_id: Uuid,
        kind: TransactionKind,
        currency: CurrencyCode,
        amount: AmountE4,
        occurred_at: Instant,
    ) -> Self {
        ScreenshotCandidate {
            id,
            account_id,
            kind,
            currency,
            amount,
            occurred_at,
            time_zone_id: None,
            is_transfer: false,
            charged_currency: None,
            charged_amount: None,
            note: None,
        }
    }

    /// The operation's sum in `currency`: its own, or what the account was charged; `None` when
    /// neither is in that currency.
    pub fn amount_in(&self, currency: &CurrencyCode) -> Option<AmountE4> {
        if self.currency == *currency {
            return Some(self.amount);
        }
        if self.charged_currency.as_ref() == Some(currency) {
            return self.charged_amount;
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ScreenshotProposal {
    pub matches: Vec<ScreenshotCandidate>,
    pub is_similar: bool,
}

/// What a screenshot says: the sum, its kind and currency, the account, the day and maybe the
/// clock.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ScreenshotQuery {
    pub amount: AmountE4,
    pub kind: TransactionKind,
    pub currency: CurrencyCode,
    pub account_id: Uuid,
    pub day: DateOnly,
    pub time: Option<TimeOfDay>,
}

pub struct ScreenshotMatch;

impl ScreenshotMatch {
    /// How far the time the owner typed may be from the screenshot's and still be its time, in
    /// seconds: the owner writes a purchase down after paying, and rounds the clock.
    pub const TIME_TOLERANCE: i64 = 30 * 60;

    pub fn candidates(entries: &[TransactionEntry], transfers: &[Transfer]) -> Vec<ScreenshotCandidate> {
        let mut result: Vec<ScreenshotCandidate> = entries
            .iter()
            .filter_map(|entry| {
                let transaction = &entry.transaction;
                if transaction.is_deleted() {
                    return None;
                }
                let account = transaction.payment_method_id?;
                let charged = transaction.account_currency.clone().filter(|c| *c != transaction.currency);
                Some(ScreenshotCandidate {
                    time_zone_id: transaction.time_zone_id.clone(),
                    charged_amount: if charged.is_none() { None } else { transaction.account_amount_e4 },
                    charged_currency: charged,
                    note: transaction.note.clone(),
                    ..ScreenshotCandidate::new(
                        transaction.id,
                        account,
                        transaction.kind,
                        transaction.currency.clone(),
                        transaction.amount_e4,
                        transaction.occurred_at,
                    )
                })
            })
            .collect();
        for transfer in transfers {
            result.push(ScreenshotCandidate {
                is_transfer: true,
                ..ScreenshotCandidate::new(
                    transfer.id,
                    transfer.from_account_id,
                    TransactionKind::Expense,
                    transfer.from_currency.clone(),
                    transfer.from_amount_e4,
                    transfer.occurred_at,
                )
            });
            result.push(ScreenshotCandidate {
                is_transfer: true,
                ..ScreenshotCandidate::new(
                    transfer.id,
                    transfer.to_account_id,
                    TransactionKind::Income,
                    transfer.to_currency.clone(),
                    transfer.to_amount_e4,
                    transfer.arrived_at.unwrap_or(transfer.occurred_at),
                )
            });
        }
        result
    }

    /// Whether an operation carries a time of its own. One typed without a time sits at the
    /// app's noon of its day in the zone it was recorded in; that is no time, and is never read
    /// as 12:00.
    pub fn has_own_time(occurred_at: Instant, zone_id: Option<&str>, calendar: &CalendarContext) -> bool {
        let zone = CalendarContext::in_zone(calendar.zone_recorded_in(zone_id));
        let noon = zone.noon(zone.day_of(occurred_at));
        occurred_at.millis_since(noon).abs() >= 1_000
    }

    /// Exact amount, account and recorded day first. Only without an exact match are the
    /// receipt's tolerances used: up to 5 % of the screenshot's amount and 24 hours either way.
    /// The screenshot's time only orders what fits: first the operations whose own time is
    /// within `TIME_TOLERANCE` of it, then those with no time of their own, then the rest,
    /// nearest first.
    pub fn propose(
        query: &ScreenshotQuery,
        candidates: &[ScreenshotCandidate],
        calendar: &CalendarContext,
    ) -> ScreenshotProposal {
        let none = ScreenshotProposal { matches: Vec::new(), is_similar: false };
        if query.amount.raw <= 0 {
            return none;
        }
        let currency = &query.currency;
        let eligible: Vec<&ScreenshotCandidate> = candidates
            .iter()
            .filter(|c| {
                c.account_id == query.account_id
                    && c.kind == query.kind
                    && c.amount_in(currency).map_or(0, |a| a.raw) > 0
            })
            .collect();
        let moment = |candidate: &ScreenshotCandidate| {
            let zone = CalendarContext::in_zone(calendar.zone_recorded_in(candidate.time_zone_id.as_deref()));
            zone.moment(query.day, query.time.map_or(12, |t| t.hour), query.time.map_or(0, |t| t.minute))
        };
        let distance = |candidate: &ScreenshotCandidate| candidate.occurred_at.millis_since(moment(candidate)).abs();
        let timed = |candidate: &ScreenshotCandidate| {
            Self::has_own_time(candidate.occurred_at, candidate.time_zone_id.as_deref(), calendar)
        };
        // 0: its own time is the screenshot's; 1: no time of its own; 2: another time.
        let rank = |candidate: &ScreenshotCandidate| -> u8 {
            if query.time.is_none() {
                return 0;
            }
            if !timed(candidate) {
                return 1;
            }
            if distance(candidate) <= Self::TIME_TOLERANCE * 1_000 { 0 } else { 2 }
        };
        let ordered = |left: &ScreenshotCandidate, right: &ScreenshotCandidate| -> Ordering {
            rank(left)
                .cmp(&rank(right))
                .then(distance(left).cmp(&distance(right)))
                .then_with(|| left.id.uuid_string().cmp(&right.id.uuid_string()))
        };
        let recorded_day = |candidate: &ScreenshotCandidate| {
            calendar.day_of_recorded(candidate.occurred_at, candidate.time_zone_id.as_deref())
        };
        let mut exact: Vec<ScreenshotCandidate> = eligible
            .iter()
            .filter(|c| c.amount_in(currency) == Some(query.amount) && recorded_day(c) == query.day)
            .map(|c| (*c).clone())
            .collect();
        exact.sort_by(|a, b| ordered(a, b));
        if !exact.is_empty() {
            return ScreenshotProposal { matches: exact, is_similar: false };
        }
        // A date alone cannot establish a 24-hour distance. The screen asks for the clock before
        // offering approximate matches, rather than inventing a moment for the screenshot.
        if query.time.is_none() {
            return none;
        }
        let difference = |candidate: &ScreenshotCandidate| {
            (candidate.amount_in(currency).map_or(0, |a| a.raw) - query.amount.raw).abs()
        };
        // An operation with no time of its own may have been made at any hour of its day: within
        // 24 hours means the day of the screenshot or a neighbouring one.
        let near = |candidate: &ScreenshotCandidate| {
            if !timed(candidate) {
                let days = ReceiptMatch::days_between(query.day, recorded_day(candidate), calendar);
                return days.abs() <= 1;
            }
            distance(candidate) <= ReceiptMatch::WINDOW * 1_000
        };
        let mut similar: Vec<ScreenshotCandidate> = eligible
            .iter()
            .filter(|c| difference(c) <= ReceiptMatch::tolerance(query.amount) && near(c))
            .map(|c| (*c).clone())
            .collect();
        similar.sort_by(|a, b| difference(a).cmp(&difference(b)).then_with(|| ordered(a, b)));
        let is_similar = !similar.is_empty();
        ScreenshotProposal { matches: similar, is_similar }
    }
}
