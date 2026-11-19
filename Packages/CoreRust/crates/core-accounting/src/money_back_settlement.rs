//! Port of CoreAccounting/MoneyBackSettlement.swift.

use std::collections::{HashMap, HashSet};

use core_kit::model::ReimbursementStatus;
use core_kit::{AmountE4, CurrencyCode, Instant, Uuid};

use crate::accounts::account_balances::AccountBalances;
use crate::money_back::MoneyBack;

/// One live link of a money back to the part, in rubles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SettlementLink {
    pub id: Uuid,
    pub money_back_id: Uuid,
    pub amount_rub_e4: AmountE4,
}

/// A live money back as the re-balancing needs it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MoneyBackState {
    pub id: Uuid,
    pub occurred_at: Instant,
    pub currency: CurrencyCode,
    pub amount_e4: AmountE4,
    pub amount_rub_e4: AmountE4,
    /// The rubles of its live surplus; zero when it has none.
    pub surplus_rub_e4: AmountE4,
}

/// The owner's own spending on the part: a shortfall or a remainder written off, in rubles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SettlementCompanion {
    pub id: Uuid,
    pub amount_rub_e4: AmountE4,
}

/// A part paid for somebody else, with its new rubles and what settled it so far.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PartState {
    pub part_id: Uuid,
    /// The part's rubles as they are now.
    pub amount_rub_e4: AmountE4,
    pub status: ReimbursementStatus,
    /// A currency other than rubles is involved: the tolerance of rate drift applies.
    pub foreign_involved: bool,
    pub links: Vec<SettlementLink>,
    pub companions: Vec<SettlementCompanion>,
    /// The currency the part was paid in.
    pub currency: CurrencyCode,
    /// The part's rubles before they changed; `None` when unknown.
    pub previous_amount_rub_e4: Option<AmountE4>,
}

impl PartState {
    pub fn new(
        part_id: Uuid,
        amount_rub_e4: AmountE4,
        status: ReimbursementStatus,
        foreign_involved: bool,
        links: Vec<SettlementLink>,
    ) -> Self {
        PartState {
            part_id,
            amount_rub_e4,
            status,
            foreign_involved,
            links,
            companions: Vec::new(),
            currency: CurrencyCode::rub(),
            previous_amount_rub_e4: None,
        }
    }
}

/// What changes; everything not named stays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettlementOutcome {
    pub status: ReimbursementStatus,
    /// Link → its new rubles.
    pub links: HashMap<Uuid, AmountE4>,
    /// Money back → the new rubles of its surplus; zero: the surplus goes.
    pub surplus_rub: HashMap<Uuid, AmountE4>,
    /// Companion → its new rubles; zero: it goes.
    pub companions: HashMap<Uuid, AmountE4>,
    /// The status the part came in with, to tell a change of it.
    pub status_before: ReimbursementStatus,
}

impl SettlementOutcome {
    pub fn new(status: ReimbursementStatus) -> Self {
        SettlementOutcome {
            status,
            links: HashMap::new(),
            surplus_rub: HashMap::new(),
            companions: HashMap::new(),
            status_before: status,
        }
    }

    pub fn is_unchanged(&self) -> bool {
        self.status == self.status_before
            && self.links.is_empty()
            && self.surplus_rub.is_empty()
            && self.companions.is_empty()
    }
}

/// What money back that already came in means once the part it closed changes its rubles: the
/// links, the surplus of each money back and the owner's own spending on the part are balanced
/// again. A part still waiting that the money now covers closes; a closed part that got cheaper
/// lowers the owner's spending then gives to the surpluses, newest money back first; one that
/// got dearer takes from those surpluses, then from the owner's spending, or waits again. Money
/// back in the part's own currency follows the part's rubles in proportion.
pub struct MoneyBackSettlement;

impl MoneyBackSettlement {
    /// The part balanced again against the money that came back for it.
    pub fn settle(part: &PartState, money_backs: &HashMap<Uuid, MoneyBackState>) -> SettlementOutcome {
        let before = part.status;
        if part.status == ReimbursementStatus::WrittenOff || part.links.is_empty() {
            return SettlementOutcome::new(part.status);
        }
        let in_units: Vec<&SettlementLink> = if part.currency == CurrencyCode::rub() {
            Vec::new()
        } else {
            part.links
                .iter()
                .filter(|l| money_backs.get(&l.money_back_id).is_some_and(|m| m.currency == part.currency))
                .collect()
        };
        let unit_link_ids: HashSet<Uuid> = in_units.iter().map(|l| l.id).collect();
        let in_rubles: Vec<&SettlementLink> = part.links.iter().filter(|l| !unit_link_ids.contains(&l.id)).collect();
        let mut unit_shares: HashMap<Uuid, AmountE4> = HashMap::new();
        let mut units_cover = AmountE4::sum(in_units.iter().map(|l| l.amount_rub_e4));
        if let Some(previous) = part.previous_amount_rub_e4
            && !in_units.is_empty()
            && previous.raw > 0
            && previous != part.amount_rub_e4
        {
            let was = units_cover;
            // All of the part covered stays all of it, to the unit.
            let now = if was == previous {
                part.amount_rub_e4
            } else {
                was.decimal()
                    .checked_mul(part.amount_rub_e4.decimal())
                    .and_then(|v| v.checked_div(previous.decimal()))
                    .and_then(|v| AmountE4::from_decimal(v).ok())
                    .unwrap_or(was)
            };
            let weights: Vec<AmountE4> = in_units.iter().map(|l| l.amount_rub_e4).collect();
            let shares = now.allocated(&weights, was);
            for (link, share) in in_units.iter().zip(shares) {
                if share != link.amount_rub_e4 {
                    unit_shares.insert(link.id, share);
                }
            }
            units_cover = now;
        }
        if in_rubles.is_empty() {
            let mut outcome = SettlementOutcome::new(part.status);
            outcome.links = unit_shares;
            outcome.status_before = before;
            return outcome;
        }

        // What is left of the part to the money in rubles or in a third currency.
        let price = std::cmp::max(part.amount_rub_e4 - units_cover, AmountE4::ZERO);
        let covered = AmountE4::sum(in_rubles.iter().map(|l| l.amount_rub_e4));
        let own = AmountE4::sum(part.companions.iter().map(|c| c.amount_rub_e4));
        let tolerance = MoneyBack::tolerance(part.amount_rub_e4, part.foreign_involved);

        let mut links: HashMap<Uuid, AmountE4> = HashMap::new();
        for link in &in_rubles {
            links.entry(link.id).or_insert(link.amount_rub_e4);
        }
        let mut surpluses: HashMap<Uuid, AmountE4> = HashMap::new();
        for link in &in_rubles {
            surpluses.insert(
                link.money_back_id,
                money_backs.get(&link.money_back_id).map(|m| m.surplus_rub_e4).unwrap_or_default(),
            );
        }
        // The part's links, the newest money back first.
        let mut newest_first: Vec<&SettlementLink> = in_rubles.clone();
        newest_first.sort_by(|first, second| {
            let a_at =
                money_backs.get(&first.money_back_id).map(|m| m.occurred_at).unwrap_or(AccountBalances::DISTANT_PAST);
            let b_at =
                money_backs.get(&second.money_back_id).map(|m| m.occurred_at).unwrap_or(AccountBalances::DISTANT_PAST);
            (b_at, second.money_back_id, second.id).cmp(&(a_at, first.money_back_id, first.id))
        });
        let mut companions: HashMap<Uuid, AmountE4> = HashMap::new();
        for companion in &part.companions {
            companions.entry(companion.id).or_insert(companion.amount_rub_e4);
        }

        /// Takes `amount` off the links, newest first, into their money backs' surpluses.
        fn give_back(
            amount: AmountE4,
            newest_first: &[&SettlementLink],
            links: &mut HashMap<Uuid, AmountE4>,
            surpluses: &mut HashMap<Uuid, AmountE4>,
        ) {
            let mut left = amount;
            for link in newest_first {
                if left.raw <= 0 {
                    break;
                }
                let has = links.get(&link.id).copied().unwrap_or_default();
                let take = std::cmp::min(has, left);
                if take.raw <= 0 {
                    continue;
                }
                links.insert(link.id, has - take);
                *surpluses.entry(link.money_back_id).or_default() += take;
                left -= take;
            }
        }

        let mut status = part.status;
        match part.status {
            ReimbursementStatus::WrittenOff => {}
            ReimbursementStatus::Expected => {
                if price <= covered {
                    status = ReimbursementStatus::Returned;
                    give_back(covered - price, &newest_first, &mut links, &mut surpluses);
                } else if price - covered <= tolerance {
                    status = ReimbursementStatus::Returned;
                }
            }
            ReimbursementStatus::Returned => {
                let need = price - covered - own;
                if need.raw < 0 {
                    let mut cheaper = -need;
                    for companion in &part.companions {
                        if cheaper.raw <= 0 {
                            break;
                        }
                        let has = companions.get(&companion.id).copied().unwrap_or_default();
                        let take = std::cmp::min(has, cheaper);
                        companions.insert(companion.id, has - take);
                        cheaper -= take;
                    }
                    give_back(cheaper, &newest_first, &mut links, &mut surpluses);
                } else if need.raw > 0 {
                    let mut dearer = need;
                    let mut taken: HashSet<Uuid> = HashSet::new();
                    for link in &newest_first {
                        if dearer.raw <= 0 || taken.contains(&link.money_back_id) {
                            continue;
                        }
                        taken.insert(link.money_back_id);
                        let spare = surpluses.get(&link.money_back_id).copied().unwrap_or_default();
                        let take = std::cmp::min(spare, dearer);
                        if take.raw <= 0 {
                            continue;
                        }
                        surpluses.insert(link.money_back_id, spare - take);
                        *links.entry(link.id).or_default() += take;
                        dearer -= take;
                    }
                    if dearer > tolerance {
                        if let Some(first) = part.companions.first() {
                            *companions.entry(first.id).or_default() += dearer;
                        } else {
                            status = ReimbursementStatus::Expected;
                        }
                    }
                }
            }
        }

        let mut outcome = SettlementOutcome::new(status);
        outcome.status_before = before;
        outcome.links = unit_shares;
        for link in &in_rubles {
            let now = links.get(&link.id).copied();
            if now != Some(link.amount_rub_e4) {
                outcome.links.insert(link.id, now.unwrap_or_default());
            }
        }
        for (money_back_id, surplus) in &surpluses {
            if *surplus != money_backs.get(money_back_id).map(|m| m.surplus_rub_e4).unwrap_or_default() {
                outcome.surplus_rub.insert(*money_back_id, *surplus);
            }
        }
        for companion in &part.companions {
            let now = companions.get(&companion.id).copied();
            if now != Some(companion.amount_rub_e4) {
                outcome.companions.insert(companion.id, now.unwrap_or_default());
            }
        }
        outcome
    }

    /// A surplus of `rub` rubles in the money back's own currency, at its own rate.
    pub fn surplus_amount(rub: AmountE4, money_back: &MoneyBackState) -> AmountE4 {
        if money_back.currency == CurrencyCode::rub()
            || money_back.amount_e4.raw <= 0
            || money_back.amount_rub_e4.raw <= 0
        {
            return rub;
        }
        rub.decimal()
            .checked_mul(money_back.amount_e4.decimal())
            .and_then(|v| v.checked_div(money_back.amount_rub_e4.decimal()))
            .and_then(|v| AmountE4::from_decimal(v).ok())
            .unwrap_or(rub)
    }
}
