//! Port of CoreAccounting/ReimbursementResolver.swift.

use std::collections::HashMap;
use std::fmt;

use core_kit::model::{ForWhom, ReimbursementLink, SystemRole};
use core_kit::{AmountE4, CurrencyCode, Uuid};

use crate::my_expenses_rule::{MyExpensesRule, OwedPart};

/// How much of a reimbursement goes to one part I paid for somebody else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReimbursementAllocation {
    pub part_id: Uuid,
    pub amount_e4: AmountE4,
}

/// Money that came back on top of what I paid: the only part of a reimbursement that is income,
/// always in the system Surcharges category — in the currency the money came in, on the account
/// it came onto.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SurchargeIncome {
    /// In `currency`, the currency of the money back.
    pub amount_e4: AmountE4,
    pub currency: CurrencyCode,
    /// The same money in rubles, at the rate of the money back.
    pub amount_rub_e4: AmountE4,
    /// The account the money back came onto; `None` — the main account.
    pub account_id: Option<Uuid>,
}

impl SurchargeIncome {
    /// A surplus in rubles.
    pub fn rubles(amount_e4: AmountE4, account_id: Option<Uuid>) -> Self {
        SurchargeIncome { amount_e4, currency: CurrencyCode::rub(), amount_rub_e4: amount_e4, account_id }
    }

    pub fn system_role(&self) -> SystemRole {
        SystemRole::Surcharges
    }
}

/// A part that was closed for less money than I paid: the difference becomes my expense, in the
/// category of the original part.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShortfallExpense {
    pub part_id: Uuid,
    pub transaction_id: Uuid,
    pub category_id: Option<Uuid>,
    pub for_whom: ForWhom,
    pub amount_e4: AmountE4,
    /// The account the purchase was paid from.
    pub account_id: Option<Uuid>,
}

/// Everything one reimbursement asks the storage layer to write: the distribution, the links,
/// the parts closed, at most one surplus and one shortfall per underpaid part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReimbursementOutcome {
    pub reimbursement_tx_id: Uuid,
    pub allocations: Vec<ReimbursementAllocation>,
    pub links: Vec<ReimbursementLink>,
    pub closed_part_ids: Vec<Uuid>,
    pub surplus: Option<SurchargeIncome>,
    pub shortfalls: Vec<ShortfallExpense>,
}

impl ReimbursementOutcome {
    /// Money that actually reached the parts.
    pub fn allocated_e4(&self) -> AmountE4 {
        AmountE4::sum(self.allocations.iter().map(|a| a.amount_e4))
    }

    pub fn surplus_e4(&self) -> AmountE4 {
        self.surplus.as_ref().map(|s| s.amount_e4).unwrap_or_default()
    }

    pub fn shortfall_total_e4(&self) -> AmountE4 {
        AmountE4::sum(self.shortfalls.iter().map(|s| s.amount_e4))
    }

    /// The reimbursement itself, `allocated + surplus`.
    pub fn received_e4(&self) -> AmountE4 {
        self.allocated_e4() + self.surplus_e4()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReimbursementError {
    NoPartsSelected,
    NegativeAmount,
    DuplicatePart(Uuid),
    UnknownPart(Uuid),
    NegativeAllocation(Uuid),
    /// One part was given more than I paid for it.
    AllocationExceedsPart(Uuid),
    /// The distribution adds up to more than the person actually returned.
    AllocationExceedsAmount,
    /// The operation of this part still converts at a provisional rate.
    ProvisionalRate(Uuid),
    /// The part stopped waiting while the reimbursement was being recorded.
    PartNoLongerOwed(Uuid),
    /// «Списать остаток» on a part no money came back for yet.
    NothingReturnedYet(Uuid),
    /// Writing a whole part off when some money already came back for it.
    PartlyReturned(Uuid),
}

impl fmt::Display for ReimbursementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ReimbursementError::NoPartsSelected => "A reimbursement has to close at least one part.",
            ReimbursementError::NegativeAmount => "A reimbursement cannot be negative.",
            ReimbursementError::DuplicatePart(_) => "The same part was selected twice.",
            ReimbursementError::UnknownPart(_) => "The distribution names a part that was not selected.",
            ReimbursementError::NegativeAllocation(_) => "A part cannot be given a negative share.",
            ReimbursementError::AllocationExceedsPart(_) => "A part cannot be given more than I paid for it.",
            ReimbursementError::AllocationExceedsAmount => "The distribution is larger than the money returned.",
            ReimbursementError::ProvisionalRate(_) => "The rate of this part is still provisional.",
            ReimbursementError::PartNoLongerOwed(_) => "The part is no longer waiting for its money.",
            ReimbursementError::NothingReturnedYet(_) => "Nothing came back for this part yet.",
            ReimbursementError::PartlyReturned(_) => "Some of the money came back for this part already.",
        })
    }
}

impl std::error::Error for ReimbursementError {}

/// Closing the parts I paid for other people. A `reimbursement` is not income: it closes the
/// parts it is linked to, oldest first; what is left over is income in Surcharges, what is
/// missing when the parts are closed anyway becomes my expense in the part's category.
pub struct ReimbursementResolver;

impl ReimbursementResolver {
    /// Spreads the returned money over the parts, oldest first. Parts the money did not reach are
    /// still listed, with a zero share.
    pub fn allocate(amount_e4: AmountE4, parts: &[OwedPart]) -> Vec<ReimbursementAllocation> {
        let mut left = std::cmp::max(amount_e4, AmountE4::ZERO);
        let mut ordered: Vec<&OwedPart> = parts.iter().collect();
        ordered.sort_by(|l, r| MyExpensesRule::oldest_first_order(l, r));
        ordered
            .into_iter()
            .map(|part| {
                let share = std::cmp::min(left, std::cmp::max(part.amount_e4, AmountE4::ZERO));
                left -= share;
                ReimbursementAllocation { part_id: part.part_id, amount_e4: share }
            })
            .collect()
    }

    /// Turns a reimbursement into the records to write. `allocation` is the hand-corrected
    /// distribution; without it the automatic one is used. Every selected part is closed.
    pub fn resolve(
        reimbursement_tx_id: Uuid,
        amount_e4: AmountE4,
        parts: &[OwedPart],
        allocation: Option<&[ReimbursementAllocation]>,
        account_id: Option<Uuid>,
        make_id: &mut dyn FnMut() -> Uuid,
    ) -> Result<ReimbursementOutcome, ReimbursementError> {
        if parts.is_empty() {
            return Err(ReimbursementError::NoPartsSelected);
        }
        if amount_e4.is_negative() {
            return Err(ReimbursementError::NegativeAmount);
        }
        let mut by_id: HashMap<Uuid, &OwedPart> = HashMap::new();
        for part in parts {
            if by_id.insert(part.part_id, part).is_some() {
                return Err(ReimbursementError::DuplicatePart(part.part_id));
            }
            if part.rate_provisional {
                return Err(ReimbursementError::ProvisionalRate(part.part_id));
            }
        }
        let mut ordered: Vec<OwedPart> = parts.to_vec();
        ordered.sort_by(MyExpensesRule::oldest_first_order);
        let automatic;
        let given = match allocation {
            Some(given) => given,
            None => {
                automatic = Self::allocate(amount_e4, &ordered);
                &automatic
            }
        };
        let allocations = Self::normalize(given, &ordered, &by_id, amount_e4)?;

        let mut links = Vec::with_capacity(allocations.len());
        let mut shortfalls = Vec::new();
        for allocated in &allocations {
            let Some(part) = by_id.get(&allocated.part_id) else { continue };
            links.push(ReimbursementLink {
                id: make_id(),
                reimbursement_tx_id,
                part_id: part.part_id,
                amount_e4: allocated.amount_e4,
            });
            let missing = part.amount_e4 - allocated.amount_e4;
            if missing.raw > 0 {
                shortfalls.push(ShortfallExpense {
                    part_id: part.part_id,
                    transaction_id: part.transaction_id,
                    category_id: part.category_id,
                    for_whom: part.for_whom,
                    amount_e4: missing,
                    account_id: part.account_id,
                });
            }
        }
        let allocated = AmountE4::sum(allocations.iter().map(|a| a.amount_e4));
        let left = amount_e4 - allocated;
        let surplus = (left.raw > 0).then(|| SurchargeIncome::rubles(left, account_id));
        Ok(ReimbursementOutcome {
            reimbursement_tx_id,
            closed_part_ids: allocations.iter().map(|a| a.part_id).collect(),
            allocations,
            links,
            surplus,
            shortfalls,
        })
    }

    /// Validates a hand-made distribution and puts it back into «oldest first» order, with a
    /// zero share for any selected part the caller left out.
    fn normalize(
        allocation: &[ReimbursementAllocation],
        ordered: &[OwedPart],
        by_id: &HashMap<Uuid, &OwedPart>,
        amount_e4: AmountE4,
    ) -> Result<Vec<ReimbursementAllocation>, ReimbursementError> {
        let mut shares: HashMap<Uuid, AmountE4> = HashMap::new();
        for entry in allocation {
            let Some(part) = by_id.get(&entry.part_id) else {
                return Err(ReimbursementError::UnknownPart(entry.part_id));
            };
            if entry.amount_e4.is_negative() {
                return Err(ReimbursementError::NegativeAllocation(entry.part_id));
            }
            if entry.amount_e4 > part.amount_e4 {
                return Err(ReimbursementError::AllocationExceedsPart(entry.part_id));
            }
            if shares.insert(entry.part_id, entry.amount_e4).is_some() {
                return Err(ReimbursementError::DuplicatePart(entry.part_id));
            }
        }
        if AmountE4::sum(shares.values().copied()) > amount_e4 {
            return Err(ReimbursementError::AllocationExceedsAmount);
        }
        Ok(ordered
            .iter()
            .map(|p| ReimbursementAllocation {
                part_id: p.part_id,
                amount_e4: shares.get(&p.part_id).copied().unwrap_or_default(),
            })
            .collect())
    }
}

/// The key a surplus or a shortfall keeps in `external_id`, pointing back at the reimbursement
/// that produced it. Ids are written in lower case.
pub struct ReimbursementCompanions;

impl ReimbursementCompanions {
    /// Everything a reimbursement produced starts with this.
    pub fn key_prefix(reimbursement_id: Uuid) -> String {
        format!("reimb:{}:", reimbursement_id.uuid_string().to_lowercase())
    }

    pub fn surplus_key(reimbursement_id: Uuid) -> String {
        Self::key_prefix(reimbursement_id) + "surplus"
    }

    pub fn shortfall_key(reimbursement_id: Uuid, part_id: Uuid) -> String {
        Self::key_prefix(reimbursement_id) + "shortfall:" + &part_id.uuid_string().to_lowercase()
    }
}
