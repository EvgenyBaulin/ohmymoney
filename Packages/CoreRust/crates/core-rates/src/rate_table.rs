//! Every rate the app knows about, indexed so the rules of currency rates can be applied
//! without a database and without a network:
//!
//! - the rate of an operation is the one published on its own day;
//! - on a day the bank does not publish — a weekend or a holiday — the last rate published
//!   before it applies, and that is the right answer, not a guess. Which days those are only
//!   the bank can say: asked for such a day, it answers with the publication before it;
//! - a day whose rate is already known is never requested again, because the bank blocks
//!   addresses that ask too often;
//! - with no network at all the last known rate is used and the operation is marked
//!   provisional, to be refined once the real rate arrives — before everything the table
//!   holds, the nearest rate it knows;
//! - a rate entered by hand or brought in by an import is never overwritten automatically;
//! - a currency outside ISO 4217 — a custom one, with rates typed by hand — is never asked of
//!   the bank, which publishes none: its rate on a day is the last one typed for that day or
//!   before it, and before the first one there is no rate at all, not a guess.

use std::collections::BTreeMap;

use core_kit::kit::iso_currencies::IsoCurrencies;
use core_kit::model::{Rate, RateSnapshot, RateSource};
use core_kit::{CurrencyCode, DateOnly, Decimal, Uuid};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RateTable {
    /// Rates per currency, ascending by date, at most one per date.
    series: BTreeMap<CurrencyCode, Vec<Rate>>,
    /// Days the bank was asked about and answered with an earlier publication, each with the
    /// date of that publication: its own word that nothing was published in between.
    pub unpublished_days: BTreeMap<DateOnly, DateOnly>,
}

/// The rate to use plus the `rate_provisional` flag that travels with the operation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RateResolution {
    pub rate: Rate,
    pub is_provisional: bool,
}

/// What an operation used for its conversion, reduced to the four facts the rule needs: the
/// currency, the day of the operation, where its rate came from and whether it was marked
/// provisional. `applied_rate_date` is the day of the rate actually used, which tells a stale
/// guess apart from a rate that is already the right one.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RateUsage {
    /// Identifier of the operation, so the caller can map the answer back to its row.
    pub id: Uuid,
    pub currency: CurrencyCode,
    pub day: DateOnly,
    pub source: Option<RateSource>,
    pub is_provisional: bool,
    pub applied_rate_date: Option<DateOnly>,
}

impl RateUsage {
    pub fn new(currency: CurrencyCode, day: DateOnly) -> Self {
        RateUsage { id: Uuid::new_v4(), currency, day, source: None, is_provisional: false, applied_rate_date: None }
    }
}

/// What a provisional operation takes now: the rate the table resolves its day to, and the
/// flag that goes with it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RateRefinement {
    pub usage_id: Uuid,
    pub rate: Rate,
    /// What `resolve` says of the operation's day. A weekday whose own rate is not published
    /// yet takes the rate of the day before and stays provisional; a later run refines it again
    /// or settles it.
    pub is_provisional: bool,
}

impl RateTable {
    pub fn new(rates: &[Rate], unpublished_days: &BTreeMap<DateOnly, DateOnly>) -> Self {
        let mut grouped: BTreeMap<CurrencyCode, BTreeMap<DateOnly, Rate>> = BTreeMap::new();
        for rate in rates {
            let days = grouped.entry(rate.currency.clone()).or_default();
            if let Some(existing) = days.get(&rate.date)
                && !Self::overwrites(existing.source, rate.source)
            {
                continue;
            }
            days.insert(rate.date, rate.clone());
        }
        RateTable {
            series: grouped.into_iter().map(|(currency, days)| (currency, days.into_values().collect())).collect(),
            unpublished_days: unpublished_days.iter().filter(|(day, held)| held < day).map(|(d, h)| (*d, *h)).collect(),
        }
    }

    pub fn from_rates(rates: &[Rate]) -> Self {
        Self::new(rates, &BTreeMap::new())
    }

    /// All rates, ordered by currency and then by day, so callers get a stable sequence.
    pub fn rates(&self) -> Vec<Rate> {
        self.series.values().flatten().cloned().collect()
    }

    pub fn currencies(&self) -> Vec<CurrencyCode> {
        self.series.keys().cloned().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.series.is_empty()
    }

    /// Whether the bank is ever asked for the currency: every code of ISO 4217 but the ruble. A
    /// custom currency is never one — its code is not ISO by definition — and the bank publishes
    /// nothing but ISO codes.
    pub fn is_asked_of_the_bank(currency: &CurrencyCode) -> bool {
        *currency != CurrencyCode::rub() && IsoCurrencies::contains(currency)
    }

    /// Every rate of the currency, latest first: the history of the rates of a custom currency,
    /// as its list shows it.
    pub fn history(&self, currency: &CurrencyCode) -> Vec<Rate> {
        self.series.get(currency).map(|h| h.iter().rev().cloned().collect()).unwrap_or_default()
    }

    /// The rate that applies to an operation made on `day`: the rate published that day, or,
    /// when the bank published nothing, the last one published before it.
    pub fn rate(&self, currency: &CurrencyCode, day: DateOnly) -> Option<Rate> {
        if *currency == CurrencyCode::rub() {
            return Some(Self::identity(day));
        }
        let history = self.series.get(currency)?;
        let cut = Self::upper_bound(history, day);
        if cut == 0 {
            return None;
        }
        Some(history[cut - 1].clone())
    }

    /// The rate published on exactly that day, with no fallback. This is what decides whether
    /// the day still has to be fetched.
    pub fn published_rate(&self, currency: &CurrencyCode, day: DateOnly) -> Option<Rate> {
        if *currency == CurrencyCode::rub() {
            return Some(Self::identity(day));
        }
        self.rate(currency, day).filter(|rate| rate.date == day)
    }

    /// Whether the day has to be asked for over the network.
    ///
    /// It does not, when its rate is already stored, and it does not either when the bank has
    /// already answered for it with an earlier publication that the table holds: a weekend or a
    /// holiday, where a request would come back with the rate that is already there and only
    /// bring the address closer to being blocked.
    ///
    /// Every other day is asked for, even one between two stored days: nothing but the bank can
    /// tell such a day from a holiday.
    pub fn needs_fetch(&self, currency: &CurrencyCode, day: DateOnly) -> bool {
        if !Self::is_asked_of_the_bank(currency) {
            return false;
        }
        let Some(rate) = self.rate(currency, day) else { return true };
        if rate.date == day {
            return false;
        }
        // The bank said nothing was published after `publication` up to this day. A rate the
        // table holds from then on is what applies; an older one says this currency was never
        // brought in for that publication, and it still has to be.
        let Some(publication) = self.unpublished_days.get(&day) else { return true };
        rate.date < *publication
    }

    /// Rate to apply right now, together with the flag that goes into `rate_provisional`.
    ///
    /// The flag is raised whenever the day's own rate is not in the table and the bank has not
    /// said the day has none: the last known rate is used and the pipeline refines it later. A
    /// weekend the bank answered for resolves to the publication before it with the flag down.
    ///
    /// A day before everything the table holds for the currency takes the nearest rate known,
    /// the first one, provisional. Only a currency with no rate at all resolves to `None`.
    ///
    /// A custom currency is never provisional — no bank will ever refine its rate —, and a day
    /// before its first rate has none: the owner types it.
    pub fn resolve(&self, currency: &CurrencyCode, day: DateOnly) -> Option<RateResolution> {
        if *currency != CurrencyCode::rub() && !Self::is_asked_of_the_bank(currency) {
            return self.rate(currency, day).map(|rate| RateResolution { rate, is_provisional: false });
        }
        let Some(rate) = self.rate(currency, day) else {
            if *currency == CurrencyCode::rub() {
                return None;
            }
            let nearest = self.series.get(currency)?.first()?.clone();
            return Some(RateResolution { rate: nearest, is_provisional: true });
        };
        let is_guess = rate.date != day && self.needs_fetch(currency, day);
        Some(RateResolution { rate, is_provisional: is_guess })
    }

    /// What an answer to a request for `day` says about that day: the publication that holds on
    /// it when the bank published nothing of its own — `None` when the answer says nothing of the
    /// kind. Only the bank's own answer counts, and only for a day not after `today` in Moscow.
    pub fn publication_holding(day: DateOnly, answer: &RateSnapshot, today: DateOnly) -> Option<DateOnly> {
        (answer.source == RateSource::Cbr && answer.date < day && day <= today).then_some(answer.date)
    }

    /// Folds a freshly fetched snapshot into the table.
    ///
    /// A manual rate and a rate that arrived with an import are protected and stay untouched.
    /// Between the two automatic sources the bank itself wins, so a mirror reading never
    /// replaces an official one for the same day.
    pub fn merging(&self, snapshot: &RateSnapshot) -> RateTable {
        let mut merged = self.series.clone();
        for rate in snapshot.rates.values() {
            let history = merged.entry(rate.currency.clone()).or_default();
            let cut = Self::upper_bound(history, rate.date);
            if cut > 0 && history[cut - 1].date == rate.date {
                if !Self::overwrites(history[cut - 1].source, rate.source) {
                    continue;
                }
                history[cut - 1] = rate.clone();
            } else {
                history.insert(cut, rate.clone());
            }
        }
        RateTable { series: merged, unpublished_days: self.unpublished_days.clone() }
    }

    /// Convenience for loading a cache row by row; the same precedence rules apply.
    pub fn merging_rates(&self, rates: &[Rate]) -> RateTable {
        rates.iter().fold(self.clone(), |table, rate| {
            let snapshot = RateSnapshot {
                date: rate.date,
                rates: BTreeMap::from([(rate.currency.clone(), rate.clone())]),
                source: rate.source,
            };
            table.merging(&snapshot)
        })
    }

    /// `true` when a rate from `incoming` may replace one already stored from `existing`.
    pub fn overwrites(existing: RateSource, incoming: RateSource) -> bool {
        if existing.is_protected() {
            return false;
        }
        !(existing == RateSource::Cbr && incoming == RateSource::CbrMirror)
    }

    /// Which provisional operations the table can now refine or settle, as a pure function:
    /// same inputs, same answer, no clock and no storage. Only an operation marked provisional,
    /// in a currency other than the ruble, whose rate is not a manual one and did not come with
    /// an import, is looked at. It gets an answer when the rate is of another day than the one
    /// it carries, or when it is the one it carries and the table now knows it is final.
    pub fn refinement(usages: &[RateUsage], table: &RateTable) -> Vec<RateRefinement> {
        usages
            .iter()
            .filter_map(|usage| {
                if !usage.is_provisional || usage.currency == CurrencyCode::rub() {
                    return None;
                }
                if usage.source.is_some_and(RateSource::is_protected) {
                    return None;
                }
                let resolved = table.resolve(&usage.currency, usage.day)?;
                if Some(resolved.rate.date) == usage.applied_rate_date && resolved.is_provisional {
                    return None;
                }
                Some(RateRefinement {
                    usage_id: usage.id,
                    rate: resolved.rate,
                    is_provisional: resolved.is_provisional,
                })
            })
            .collect()
    }

    /// The ruble converts to itself; keeping it here spares every caller a special case.
    fn identity(day: DateOnly) -> Rate {
        Rate {
            date: day,
            currency: CurrencyCode::rub(),
            rub_per_unit: Decimal::ONE,
            nominal: 1,
            source: RateSource::Cbr,
            fetched_at: None,
        }
    }

    /// Number of rates dated on or before `day`.
    fn upper_bound(history: &[Rate], day: DateOnly) -> usize {
        history.partition_point(|rate| rate.date <= day)
    }
}
