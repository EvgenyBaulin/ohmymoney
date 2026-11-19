//! Port of CoreAccounting/MoneyBack.swift.

use std::collections::HashMap;

use core_kit::kit::decimal_math;
use core_kit::model::{
    CategorySource, Debt, DebtDirection, RateSource, ReimbursementLink, Transaction, TransactionDraft,
    TransactionEntry, TransactionKind,
};
use core_kit::{AmountE4, CoreError, CurrencyCode, DateOnly, Decimal, Instant, Uuid, Zone};

use crate::category_tree::CategoryTree;
use crate::my_expenses_rule::{MyExpensesRule, OwedPart};
use crate::operation_link::OperationLink;
use crate::quality_resolver::{ManualQualityHistory, QualityResolver};
use crate::reimbursement_resolver::{
    ReimbursementAllocation, ReimbursementCompanions, ReimbursementOutcome, SurchargeIncome,
};

/// What is still owed on one part after a money back that does not close it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OwedRemainder {
    pub part_id: Uuid,
    /// In rubles.
    pub remaining_rub_e4: AmountE4,
}

/// Why money back cannot be recorded as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MoneyBackRefusal {
    /// The person owes nothing: the money is income.
    OwesNothing,
    /// The person owes no part, but owes on an open «Мне должны» debt.
    OwesOnDebt(Uuid),
    /// Every part the person owes is on a rate still provisional.
    OnlyProvisional,
    /// The money back's own rate is still provisional and was not typed by hand.
    ProvisionalRate,
    /// The money is more than the parts it can close, while other parts wait on a provisional
    /// rate.
    ProvisionalPartsOwed,
}

/// How a money back is spread over what the person owes, before anything is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoneyBackPlan {
    /// The currency the money came in.
    pub currency: CurrencyCode,
    /// One share per part the money reaches, oldest first; `amount_e4` is the rubles of its link.
    pub allocations: Vec<ReimbursementAllocation>,
    /// The parts that are settled: `returned` from now on.
    pub closes: Vec<Uuid>,
    /// «Останется должен»: what is still owed on every part that stays open, in rubles.
    pub still_owed: Vec<OwedRemainder>,
    /// Money on top of everything owed, in the money back's currency: income in «Доплаты».
    pub surplus: AmountE4,
    pub surplus_rub: AmountE4,
    /// Parts left alone because their rate is still provisional.
    pub skipped_provisional: Vec<Uuid>,
    /// Set when the money back cannot be recorded as it is; nothing else is filled then.
    pub refusal: Option<MoneyBackRefusal>,
}

impl MoneyBackPlan {
    pub fn new(currency: CurrencyCode) -> Self {
        MoneyBackPlan {
            currency,
            allocations: Vec::new(),
            closes: Vec::new(),
            still_owed: Vec::new(),
            surplus: AmountE4::ZERO,
            surplus_rub: AmountE4::ZERO,
            skipped_provisional: Vec::new(),
            refusal: None,
        }
    }

    /// The rubles that reach the parts.
    pub fn allocated_rub_e4(&self) -> AmountE4 {
        AmountE4::sum(self.allocations.iter().map(|a| a.amount_e4))
    }
}

/// Money a person gives back for what I paid for them: it closes the person's parts oldest
/// first, a part covered only partly keeps waiting, money on top of everything owed is income in
/// «Доплаты». A small tolerance keeps the drift of rates from leaving crumbs.
pub struct MoneyBack;

impl MoneyBack {
    /// One ruble.
    pub const TOLERANCE_FLOOR: AmountE4 = AmountE4::whole(1);
    /// Fifty rubles.
    pub const TOLERANCE_CEILING: AmountE4 = AmountE4::whole(50);
    /// One kopeck: money over by less is the rounding of the shares, never income.
    pub const CRUMB: AmountE4 = AmountE4::new(100);

    /// How far the rubles of a part may miss and still be settled: nothing when everything is in
    /// rubles, otherwise 1 % of the part's rubles, between 1 ₽ and 50 ₽.
    pub fn tolerance(part_rub: AmountE4, foreign_involved: bool) -> AmountE4 {
        if !foreign_involved {
            return AmountE4::ZERO;
        }
        let share = part_rub
            .magnitude()
            .decimal()
            .checked_div(Decimal::from(100))
            .and_then(|v| AmountE4::from_decimal(v).ok())
            .unwrap_or(Self::TOLERANCE_CEILING);
        std::cmp::min(std::cmp::max(Self::TOLERANCE_FLOOR, share), Self::TOLERANCE_CEILING)
    }

    /// Spreads `received` — in `currency`, `received_rub` in rubles — from `person` over the parts
    /// the person owes, oldest first.
    #[allow(clippy::too_many_arguments)]
    pub fn plan(
        received: AmountE4,
        currency: CurrencyCode,
        received_rub: AmountE4,
        rate_provisional: bool,
        person: Uuid,
        owed: &[OwedPart],
        open_debts: &[Debt],
        debt_balances: &HashMap<Uuid, AmountE4>,
    ) -> MoneyBackPlan {
        let mut waiting: Vec<OwedPart> = owed.iter().filter(|o| o.remaining_rub_e4().raw > 0).cloned().collect();
        waiting.sort_by(MyExpensesRule::oldest_first_order);
        if waiting.is_empty() {
            let debt = open_debts
                .iter()
                .filter(|d| {
                    !d.closed
                        && d.direction == DebtDirection::OwedToMe
                        && d.person_id == Some(person)
                        && debt_balances.get(&d.id).is_none_or(|b| b.raw > 0)
                })
                .min_by(|l, r| (&l.name, l.id).cmp(&(&r.name, r.id)));
            let mut plan = MoneyBackPlan::new(currency);
            plan.refusal =
                Some(debt.map(|d| MoneyBackRefusal::OwesOnDebt(d.id)).unwrap_or(MoneyBackRefusal::OwesNothing));
            return plan;
        }
        if rate_provisional {
            let mut plan = MoneyBackPlan::new(currency);
            plan.refusal = Some(MoneyBackRefusal::ProvisionalRate);
            return plan;
        }
        let skipped: Vec<&OwedPart> = waiting.iter().filter(|o| o.rate_provisional).collect();
        let parts: Vec<&OwedPart> = waiting.iter().filter(|o| !o.rate_provisional).collect();
        if parts.is_empty() {
            let mut plan = MoneyBackPlan::new(currency);
            plan.still_owed = Self::remainders(skipped.iter().copied());
            plan.skipped_provisional = skipped.iter().map(|o| o.part_id).collect();
            plan.refusal = Some(MoneyBackRefusal::OnlyProvisional);
            return plan;
        }

        let rate = if currency == CurrencyCode::rub() || received.is_zero() {
            Decimal::ONE
        } else {
            received_rub.decimal().checked_div(received.decimal()).unwrap_or(Decimal::ONE)
        };
        let mut plan = MoneyBackPlan::new(currency.clone());
        plan.skipped_provisional = skipped.iter().map(|o| o.part_id).collect();
        let mut left = std::cmp::max(received, AmountE4::ZERO);
        // What the parts took, in rubles at the money back's own rate.
        let mut taken_rub = AmountE4::ZERO;
        for part in &parts {
            let need = Self::need(part, &currency, rate);
            let take = std::cmp::min(need, left);
            if take.raw <= 0 && !need.is_zero() {
                plan.still_owed
                    .push(OwedRemainder { part_id: part.part_id, remaining_rub_e4: part.remaining_rub_e4() });
                continue;
            }
            left -= take;
            let link = if take == need {
                part.remaining_rub_e4()
            } else if part.currency != currency && received_rub - taken_rub > AmountE4::ZERO {
                // The part takes the rest of the money: the rest of the rubles received.
                std::cmp::min(received_rub - taken_rub, part.remaining_rub_e4())
            } else {
                Self::rubles(take, part, &currency, rate)
            };
            plan.allocations.push(ReimbursementAllocation { part_id: part.part_id, amount_e4: link });
            taken_rub += if part.currency == currency { Self::convert(take, rate) } else { link };
            let rest = part.remaining_rub_e4() - link;
            let foreign = part.currency != CurrencyCode::rub() || currency != CurrencyCode::rub();
            if take == need || rest <= Self::tolerance(part.amount_rub_e4, foreign) {
                plan.closes.push(part.part_id);
            } else {
                plan.still_owed.push(OwedRemainder { part_id: part.part_id, remaining_rub_e4: rest });
            }
        }
        plan.still_owed.extend(Self::remainders(skipped.iter().copied()));

        // The rubles received less the rubles the parts took, not what is left converted again.
        let surplus_rub =
            if left.is_zero() { AmountE4::ZERO } else { std::cmp::max(received_rub - taken_rub, AmountE4::ZERO) };
        if left.raw > 0 && surplus_rub < Self::CRUMB {
            left = AmountE4::ZERO;
        }
        if left.raw > 0 && !skipped.is_empty() {
            let mut refused = MoneyBackPlan::new(currency);
            refused.still_owed = Self::remainders(waiting.iter());
            refused.skipped_provisional = skipped.iter().map(|o| o.part_id).collect();
            refused.refusal = Some(MoneyBackRefusal::ProvisionalPartsOwed);
            return refused;
        }
        plan.surplus = left;
        plan.surplus_rub = if left.is_zero() { AmountE4::ZERO } else { surplus_rub };
        plan
    }

    /// The records a plan asks to write: a link for every part the money reached, the parts it
    /// settles, and the surplus. Money back spread automatically is never short.
    pub fn outcome(
        plan: &MoneyBackPlan,
        reimbursement_tx_id: Uuid,
        account_id: Option<Uuid>,
        make_id: &mut dyn FnMut() -> Uuid,
    ) -> ReimbursementOutcome {
        let links = plan
            .allocations
            .iter()
            .map(|a| ReimbursementLink {
                id: make_id(),
                reimbursement_tx_id,
                part_id: a.part_id,
                amount_e4: a.amount_e4,
            })
            .collect();
        let surplus = (plan.surplus.raw > 0).then(|| SurchargeIncome {
            amount_e4: plan.surplus,
            currency: plan.currency.clone(),
            amount_rub_e4: plan.surplus_rub,
            account_id,
        });
        ReimbursementOutcome {
            reimbursement_tx_id,
            allocations: plan.allocations.clone(),
            links,
            closed_part_ids: plan.closes.clone(),
            surplus,
            shortfalls: Vec::new(),
        }
    }

    /// The income a surplus is written as: in Surcharges (`category_id`), in the currency the
    /// money came in, on the account it came onto, keyed `reimb:<money back>:surplus`.
    #[allow(clippy::too_many_arguments)]
    pub fn surplus_entry(
        surplus: &SurchargeIncome,
        money_back_id: Uuid,
        moment: Instant,
        now: Instant,
        rate: Option<Decimal>,
        rate_date: Option<DateOnly>,
        category_id: Uuid,
        note: Option<&str>,
        id: Uuid,
        time_zone: &Zone,
    ) -> Result<TransactionEntry, CoreError> {
        let foreign = surplus.currency != CurrencyCode::rub() && !surplus.amount_e4.is_zero();
        let mut draft = TransactionDraft {
            kind: TransactionKind::Income,
            occurred_at: moment,
            currency: surplus.currency.clone(),
            amount: surplus.amount_e4,
            rate: if foreign {
                rate.or_else(|| {
                    surplus
                        .amount_rub_e4
                        .decimal()
                        .checked_div(surplus.amount_e4.decimal())
                        .map(|r| decimal_math::round(r, 6))
                })
            } else {
                None
            },
            rate_date: if foreign { rate_date } else { None },
            rate_source: if foreign { Some(RateSource::Manual) } else { None },
            payment_method_id: surplus.account_id,
            ..Default::default()
        };
        draft.normalize_single_part();
        draft.parts[0].category_id = Some(category_id);
        draft.parts[0].category_source = CategorySource::System;
        draft.note = note.map(str::to_string);
        let rubles = surplus.amount_rub_e4;
        let mut entry = draft.materialize(id, now, time_zone, &|_| Ok(rubles))?;
        entry.transaction.external_id = Some(ReimbursementCompanions::surplus_key(money_back_id));
        Ok(entry)
    }

    /// «Списать остаток»: what is left of a part some money already came back for becomes my
    /// spending — an expense in rubles of what is left, in the part's category, from the account
    /// the purchase was paid from, keyed `writeoff:<part>:<operation>`.
    #[allow(clippy::too_many_arguments)]
    pub fn remainder_write_off(
        part: &OwedPart,
        occurred_at: Instant,
        operation_id: Uuid,
        tree: &CategoryTree,
        history: &ManualQualityHistory,
        now: Instant,
        time_zone: &Zone,
    ) -> TransactionEntry {
        let remaining = part.remaining_rub_e4();
        let mut draft = TransactionDraft {
            kind: TransactionKind::Expense,
            occurred_at,
            currency: CurrencyCode::rub(),
            amount: remaining,
            note: part.note.clone(),
            payment_method_id: part.account_id,
            ..Default::default()
        };
        draft.normalize_single_part();
        draft.parts[0].category_id = part.category_id;
        draft.parts[0].category_source = CategorySource::System;
        draft.parts[0].for_whom = part.for_whom;
        draft.parts[0].for_person_id = part.for_person_id.or(part.debtor_person_id);
        draft.parts[0].event_id = part.event_id;
        let decision = QualityResolver::resolve(None, part.category_id, part.note.as_deref(), tree, history);
        draft.parts[0].quality = Some(decision.quality);
        draft.parts[0].quality_source = Some(decision.source);
        let mut entry =
            draft.materialize(operation_id, now, time_zone, &|a| Ok(a)).unwrap_or_else(|_| TransactionEntry {
                transaction: Transaction {
                    id: operation_id,
                    kind: TransactionKind::Expense,
                    occurred_at,
                    amount_e4: remaining,
                    amount_rub_e4: remaining,
                    created_at: now,
                    updated_at: now,
                    ..Default::default()
                },
                parts: Vec::new(),
            });
        entry.transaction.external_id = Some(Self::write_off_key(part.part_id, operation_id));
        entry
    }

    /// The key a remainder written off keeps in `external_id`.
    pub fn write_off_key(part: Uuid, operation: Uuid) -> String {
        OperationLink::RemainderWriteOff {
            part: part.uuid_string().to_lowercase(),
            operation: operation.uuid_string().to_lowercase(),
        }
        .external_id()
    }

    /// What is left of the part, in `currency`.
    fn need(part: &OwedPart, currency: &CurrencyCode, rate: Decimal) -> AmountE4 {
        if part.currency == *currency {
            if part.amount_rub_e4.is_zero() {
                return part.amount_e4;
            }
            let rounded = part
                .returned_rub_e4
                .decimal()
                .checked_mul(part.amount_e4.decimal())
                .and_then(|v| v.checked_div(part.amount_rub_e4.decimal()))
                .and_then(|v| AmountE4::from_decimal(v).ok())
                .unwrap_or_default();
            return std::cmp::max(AmountE4::ZERO, part.amount_e4 - rounded);
        }
        if rate <= Decimal::ZERO {
            return part.remaining_rub_e4();
        }
        part.remaining_rub_e4()
            .decimal()
            .checked_div(rate)
            .and_then(|v| AmountE4::from_decimal(v).ok())
            .unwrap_or(part.remaining_rub_e4())
    }

    /// The rubles of `take` for the part: at the part's own rate when it was bought in that
    /// currency, at the money back's rate otherwise.
    fn rubles(take: AmountE4, part: &OwedPart, currency: &CurrencyCode, rate: Decimal) -> AmountE4 {
        if part.currency == *currency && !part.amount_e4.is_zero() {
            let exact = take
                .decimal()
                .checked_mul(part.amount_rub_e4.decimal())
                .and_then(|v| v.checked_div(part.amount_e4.decimal()))
                .and_then(|v| AmountE4::from_decimal(v).ok())
                .unwrap_or_default();
            return std::cmp::min(exact, part.remaining_rub_e4());
        }
        std::cmp::min(Self::convert(take, rate), part.remaining_rub_e4())
    }

    fn convert(amount: AmountE4, rate: Decimal) -> AmountE4 {
        amount.decimal().checked_mul(rate).and_then(|v| AmountE4::from_decimal(v).ok()).unwrap_or_default()
    }

    fn remainders<'a>(parts: impl Iterator<Item = &'a OwedPart>) -> Vec<OwedRemainder> {
        parts.map(|o| OwedRemainder { part_id: o.part_id, remaining_rub_e4: o.remaining_rub_e4() }).collect()
    }
}
