//! `MoneyBackRuleModel` of `MoneyBackRuleModel.swift`: an independent model of how money back is
//! shared out, written from the rule rather than from the code, for the property tests.
#![allow(dead_code)]

use core_accounting::money_back::{MoneyBackPlan, MoneyBackRefusal, OwedRemainder};
use core_accounting::my_expenses_rule::OwedPart;
use core_accounting::reimbursement_resolver::ReimbursementAllocation;
use core_kit::model::{Debt, DebtDirection};
use core_kit::{AmountE4, CurrencyCode, Uuid};

use super::dice::MoneyDice;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MoneyBackRuleModel {
    pub allocations: Vec<ReimbursementAllocation>,
    pub closes: Vec<Uuid>,
    pub still_owed: Vec<OwedRemainder>,
    pub surplus: AmountE4,
    pub surplus_rub: AmountE4,
    pub skipped_provisional: Vec<Uuid>,
    pub refusal: Option<MoneyBackRefusal>,
}

impl From<&MoneyBackPlan> for MoneyBackRuleModel {
    fn from(plan: &MoneyBackPlan) -> Self {
        MoneyBackRuleModel {
            allocations: plan.allocations.clone(),
            closes: plan.closes.clone(),
            still_owed: plan.still_owed.clone(),
            surplus: plan.surplus,
            surplus_rub: plan.surplus_rub,
            skipped_provisional: plan.skipped_provisional.clone(),
            refusal: plan.refusal,
        }
    }
}

impl MoneyBackRuleModel {
    pub fn drift(part_rub: AmountE4, foreign: bool) -> AmountE4 {
        if !foreign {
            return AmountE4::ZERO;
        }
        let percent = MoneyDice::scaled(part_rub.magnitude(), AmountE4::new(1), AmountE4::new(100));
        AmountE4::whole(1).max(percent).min(AmountE4::whole(50))
    }

    pub fn need(part: &OwedPart, currency: &CurrencyCode, received: AmountE4, received_rub: AmountE4) -> AmountE4 {
        if part.currency == *currency {
            if part.amount_rub_e4.is_zero() {
                return part.amount_e4;
            }
            let back = MoneyDice::scaled(part.returned_rub_e4, part.amount_e4, part.amount_rub_e4);
            return AmountE4::ZERO.max(part.amount_e4 - back);
        }
        if *currency == CurrencyCode::rub() {
            part.remaining_rub_e4()
        } else {
            MoneyDice::scaled(part.remaining_rub_e4(), received, received_rub)
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn plan(
        received: AmountE4,
        currency: &CurrencyCode,
        received_rub: AmountE4,
        rate_provisional: bool,
        person: Uuid,
        owed: &[OwedPart],
        open_debts: &[Debt],
    ) -> MoneyBackRuleModel {
        let mut model = MoneyBackRuleModel::default();
        let mut waiting: Vec<OwedPart> = owed.iter().filter(|o| o.remaining_rub_e4().raw > 0).cloned().collect();
        waiting.sort_by_key(|a| (a.occurred_at, a.part_id.to_string()));
        if waiting.is_empty() {
            let mut debts: Vec<&Debt> = open_debts
                .iter()
                .filter(|d| !d.closed && d.direction == DebtDirection::OwedToMe && d.person_id == Some(person))
                .collect();
            debts.sort_by(|a, b| (&a.name, a.id.to_string()).cmp(&(&b.name, b.id.to_string())));
            model.refusal = Some(
                debts.first().map(|d| MoneyBackRefusal::OwesOnDebt(d.id)).unwrap_or(MoneyBackRefusal::OwesNothing),
            );
            return model;
        }
        if rate_provisional {
            model.refusal = Some(MoneyBackRefusal::ProvisionalRate);
            return model;
        }
        let passed: Vec<&OwedPart> = waiting.iter().filter(|p| p.rate_provisional).collect();
        let parts: Vec<&OwedPart> = waiting.iter().filter(|p| !p.rate_provisional).collect();
        model.skipped_provisional = passed.iter().map(|p| p.part_id).collect();
        let passed_remainders: Vec<OwedRemainder> = passed
            .iter()
            .map(|p| OwedRemainder { part_id: p.part_id, remaining_rub_e4: p.remaining_rub_e4() })
            .collect();
        if parts.is_empty() {
            model.still_owed = passed_remainders;
            model.refusal = Some(MoneyBackRefusal::OnlyProvisional);
            return model;
        }
        let in_rubles = *currency == CurrencyCode::rub();
        let rubles = |take: AmountE4, part: &OwedPart| -> AmountE4 {
            if part.currency == *currency {
                return MoneyDice::scaled(take, part.amount_rub_e4, part.amount_e4);
            }
            if in_rubles { take } else { MoneyDice::scaled(take, received_rub, received) }
        };
        let mut needed_before = AmountE4::ZERO;
        let mut taken_rub = AmountE4::ZERO;
        for part in &parts {
            let needed = Self::need(part, currency, received, received_rub);
            let available = AmountE4::ZERO.max(received - needed_before);
            let take = needed.min(available);
            needed_before += needed;
            if !(take.raw > 0 || needed.is_zero()) {
                model
                    .still_owed
                    .push(OwedRemainder { part_id: part.part_id, remaining_rub_e4: part.remaining_rub_e4() });
                continue;
            }
            let rest_rub = received_rub - taken_rub;
            let link = if take == needed {
                part.remaining_rub_e4()
            } else if part.currency != *currency && rest_rub > AmountE4::ZERO {
                rest_rub.min(part.remaining_rub_e4())
            } else {
                rubles(take, part)
            };
            model.allocations.push(ReimbursementAllocation { part_id: part.part_id, amount_e4: link });
            taken_rub += if part.currency != *currency {
                link
            } else if in_rubles {
                take
            } else {
                MoneyDice::scaled(take, received_rub, received)
            };
            let rest = part.remaining_rub_e4() - link;
            let foreign = part.currency != CurrencyCode::rub() || !in_rubles;
            if take == needed || rest <= Self::drift(part.amount_rub_e4, foreign) {
                model.closes.push(part.part_id);
            } else {
                model.still_owed.push(OwedRemainder { part_id: part.part_id, remaining_rub_e4: rest });
            }
        }
        model.still_owed.extend(passed_remainders);
        let mut over = AmountE4::ZERO.max(received - needed_before);
        let over_rub = if in_rubles { over } else { AmountE4::ZERO.max(received_rub - taken_rub) };
        if over.raw > 0 && over_rub < AmountE4::new(100) {
            over = AmountE4::ZERO;
        }
        if over.raw > 0 && !passed.is_empty() {
            return MoneyBackRuleModel {
                still_owed: waiting
                    .iter()
                    .map(|p| OwedRemainder { part_id: p.part_id, remaining_rub_e4: p.remaining_rub_e4() })
                    .collect(),
                skipped_provisional: passed.iter().map(|p| p.part_id).collect(),
                refusal: Some(MoneyBackRefusal::ProvisionalPartsOwed),
                ..Default::default()
            };
        }
        model.surplus = over;
        model.surplus_rub = if over.is_zero() { AmountE4::ZERO } else { over_rub };
        model
    }
}
