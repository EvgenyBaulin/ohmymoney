//! Port of CoreAccounting/PayingFor.swift.

use core_kit::model::{ForWhom, PartDraft, TransactionDraft, TransactionKind};
use core_kit::{AmountE4, Uuid};

/// «За кого» of the ↓ panel: whom an expense was paid for, in the four ways people say it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PayingFor {
    /// Себе: one part, mine.
    Me,
    /// За другого: one part for the person — owed back (`pays_back`) or a gift.
    Somebody(Uuid, bool),
    /// Пополам: my half and the person's, which is owed back.
    Half(Uuid),
    /// Поровну: my share and one equal share owed back by each of the people.
    Evenly(Vec<Uuid>),
}

impl PayingFor {
    /// How many people share the bill, me included.
    pub fn share_count(&self) -> usize {
        match self {
            PayingFor::Me | PayingFor::Somebody(..) => 1,
            PayingFor::Half(_) => 2,
            PayingFor::Evenly(people) => people.len() + 1,
        }
    }
}

/// What a choice of «За кого» comes to, in money: what I paid, what is mine and what each person
/// owes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PayingForOutcome {
    pub paid: AmountE4,
    pub mine: AmountE4,
    pub owed: Vec<(Uuid, AmountE4)>,
    /// Paid for somebody as a gift: nobody owes anything, and it is not mine either.
    pub gift_for: Option<Uuid>,
}

pub struct PayingForRules;

impl PayingForRules {
    /// The draft with its parts laid out for `choice`. The first part is the template; the shares
    /// are equal and add up to the total, the extra units going to my share. Nothing changes for
    /// a draft that cannot be paid for somebody.
    pub fn laying(choice: &PayingFor, draft: &TransactionDraft) -> TransactionDraft {
        let Some(first) = draft.parts.first() else { return draft.clone() };
        if draft.kind != TransactionKind::Expense || first.refund_of_part_id.is_some() || first.goal_id.is_some() {
            return draft.clone();
        }
        let mut template = first.clone();
        template.amount_expression = None;
        template.reimbursable = false;
        template.debtor_person_id = None;
        template.reimbursement_status = None;
        let mut result = draft.clone();
        match choice {
            PayingFor::Me => {
                template.amount = draft.amount;
                if template.for_person_id.is_some() && template.for_whom == ForWhom::Other {
                    template.for_person_id = None;
                    template.for_whom = ForWhom::Me;
                }
                result.parts = vec![template];
            }
            PayingFor::Somebody(person, pays_back) => {
                template.amount = draft.amount;
                if *pays_back {
                    template.reimbursable = true;
                    template.debtor_person_id = Some(*person);
                } else {
                    template.for_whom = ForWhom::Other;
                    template.for_person_id = Some(*person);
                }
                result.parts = vec![template];
            }
            PayingFor::Half(person) => result.parts = Self::shares(draft.amount, &template, &[*person]),
            PayingFor::Evenly(people) => result.parts = Self::shares(draft.amount, &template, people),
        }
        result
    }

    fn shares(total: AmountE4, template: &PartDraft, people: &[Uuid]) -> Vec<PartDraft> {
        let amounts = total.split(people.len() as i64 + 1);
        let mut parts = vec![PartDraft { amount: amounts[0], ..template.clone() }];
        for (index, person) in people.iter().enumerate() {
            parts.push(PartDraft {
                id: Uuid::new_v4(),
                amount: amounts[index + 1],
                reimbursable: true,
                debtor_person_id: Some(*person),
                ..template.clone()
            });
        }
        parts
    }

    /// The choice the parts of a draft say, when they say one of the four.
    pub fn reading(draft: &TransactionDraft) -> Option<PayingFor> {
        let parts = &draft.parts;
        let first = parts.first()?;
        if parts.len() == 1 {
            if first.reimbursable
                && let Some(person) = first.debtor_person_id
            {
                return Some(PayingFor::Somebody(person, true));
            }
            if !first.reimbursable
                && first.for_whom == ForWhom::Other
                && let Some(person) = first.for_person_id
            {
                return Some(PayingFor::Somebody(person, false));
            }
            return if first.reimbursable { None } else { Some(PayingFor::Me) };
        }
        let rest = &parts[1..];
        let amounts: Vec<AmountE4> = parts.iter().map(|p| p.amount).collect();
        if first.reimbursable
            || !rest.iter().all(|p| p.reimbursable && p.debtor_person_id.is_some())
            || amounts != draft.amount.split(parts.len() as i64)
            || !rest.iter().all(|p| p.category_id == first.category_id)
        {
            return None;
        }
        let people: Vec<Uuid> = rest.iter().filter_map(|p| p.debtor_person_id).collect();
        Some(if people.len() == 1 { PayingFor::Half(people[0]) } else { PayingFor::Evenly(people) })
    }

    /// What the choice comes to for `total`.
    pub fn outcome(choice: &PayingFor, total: AmountE4) -> PayingForOutcome {
        match choice {
            PayingFor::Me => PayingForOutcome { paid: total, mine: total, owed: vec![], gift_for: None },
            PayingFor::Somebody(person, pays_back) => {
                if *pays_back {
                    PayingForOutcome { paid: total, mine: AmountE4::ZERO, owed: vec![(*person, total)], gift_for: None }
                } else {
                    PayingForOutcome { paid: total, mine: AmountE4::ZERO, owed: vec![], gift_for: Some(*person) }
                }
            }
            PayingFor::Half(person) => {
                let amounts = total.split(2);
                PayingForOutcome { paid: total, mine: amounts[0], owed: vec![(*person, amounts[1])], gift_for: None }
            }
            PayingFor::Evenly(people) => {
                let amounts = total.split(people.len() as i64 + 1);
                PayingForOutcome {
                    paid: total,
                    mine: amounts[0],
                    owed: people.iter().enumerate().map(|(i, p)| (*p, amounts[i + 1])).collect(),
                    gift_for: None,
                }
            }
        }
    }
}
