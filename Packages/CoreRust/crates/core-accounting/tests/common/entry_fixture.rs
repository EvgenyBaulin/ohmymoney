//! The fixture of `EntryCompletenessTests.swift`, shared with `EntryStopChoicesTests.swift`: a
//! small category tree and the drafts the entry line may leave a gap in.
#![allow(dead_code)]

use super::{draft_part, id, money};
use core_accounting::category_tree::CategoryTree;
use core_accounting::entry_completeness::EntryGap;
use core_kit::Uuid;
use core_kit::model::{
    Category, CategoryKind, CategorySource, PartDraft, SystemRole, TransactionDraft, TransactionKind,
};

pub fn cafe() -> Uuid {
    id(101)
}
pub fn transport() -> Uuid {
    id(102)
}
pub fn taxi() -> Uuid {
    id(103)
}
pub fn bus() -> Uuid {
    id(104)
}
pub fn home() -> Uuid {
    id(105)
}
pub fn home_old() -> Uuid {
    id(106)
}
pub fn goals() -> Uuid {
    id(107)
}
pub fn goal_sub() -> Uuid {
    id(108)
}
pub fn loans() -> Uuid {
    id(109)
}
pub fn unknown() -> Uuid {
    id(110)
}
pub fn salary() -> Uuid {
    id(111)
}
pub fn surcharges() -> Uuid {
    id(112)
}
pub fn stranger() -> Uuid {
    id(199)
}

fn cat(
    category_id: Uuid,
    parent: Option<Uuid>,
    kind: CategoryKind,
    name: &str,
    archived: bool,
    role: Option<SystemRole>,
) -> Category {
    Category {
        id: category_id,
        parent_id: parent,
        kind,
        name: name.into(),
        archived,
        system_role: role,
        ..Default::default()
    }
}

pub fn categories() -> Vec<Category> {
    let e = CategoryKind::Expense;
    vec![
        cat(cafe(), None, e, "Cafe", false, None),
        cat(transport(), None, e, "Transport", false, None),
        cat(taxi(), Some(transport()), e, "Taxi", false, None),
        cat(bus(), Some(transport()), e, "Bus", false, None),
        cat(home(), None, e, "Home", false, None),
        cat(home_old(), Some(home()), e, "Old", true, None),
        cat(goals(), None, e, "Goals", false, Some(SystemRole::Goals)),
        cat(goal_sub(), Some(goals()), e, "Trip", false, None),
        cat(loans(), None, e, "Loans", false, Some(SystemRole::Loans)),
        cat(unknown(), None, e, "Unknown", false, Some(SystemRole::Unknown)),
        cat(salary(), None, CategoryKind::Income, "Salary", false, None),
        cat(surcharges(), None, CategoryKind::Income, "Surcharges", false, Some(SystemRole::Surcharges)),
    ]
}

pub fn tree() -> CategoryTree {
    CategoryTree::new(&categories())
}

pub struct DraftSpec {
    pub kind: TransactionKind,
    pub category: Option<Uuid>,
    pub source: CategorySource,
    pub goal: Option<Uuid>,
    pub debt: Option<Uuid>,
    pub refund_of: Option<Uuid>,
    pub parts: usize,
}

impl Default for DraftSpec {
    fn default() -> Self {
        DraftSpec {
            kind: TransactionKind::Expense,
            category: None,
            source: CategorySource::Manual,
            goal: None,
            debt: None,
            refund_of: None,
            parts: 1,
        }
    }
}

pub fn draft(spec: DraftSpec) -> TransactionDraft {
    let one = PartDraft {
        category_id: spec.category,
        category_source: spec.source,
        amount: money(250),
        goal_id: spec.goal,
        refund_of_part_id: spec.refund_of,
        ..Default::default()
    };
    let mut all = vec![one];
    if spec.parts > 1 {
        all.push(draft_part(Uuid::new_v4(), money(100), None));
    }
    TransactionDraft {
        kind: spec.kind,
        amount: money(if spec.parts > 1 { 350 } else { 250 }),
        debt_id: spec.debt,
        parts: all,
        ..Default::default()
    }
}

pub struct Case {
    pub name: &'static str,
    pub draft: TransactionDraft,
    pub gap: Option<EntryGap>,
}

pub fn cases() -> Vec<Case> {
    use CategorySource::*;
    use TransactionKind::*;
    let d = |kind, category, source| draft(DraftSpec { kind, category, source, ..Default::default() });
    let plain = |category, source| d(Expense, category, source);
    vec![
        Case { name: "no category", draft: draft(DraftSpec::default()), gap: Some(EntryGap::Category) },
        Case { name: "income with no category", draft: d(Income, None, Manual), gap: Some(EntryGap::Category) },
        Case { name: "a refund with no category", draft: d(Refund, None, Manual), gap: Some(EntryGap::Category) },
        Case {
            name: "a category of the other kind",
            draft: d(Income, Some(cafe()), Manual),
            gap: Some(EntryGap::Category),
        },
        Case {
            name: "top level with children, the model's",
            draft: plain(Some(transport()), Model),
            gap: Some(EntryGap::Subcategory),
        },
        Case { name: "top level with children, history's", draft: plain(Some(transport()), History), gap: None },
        Case { name: "top level with children, the owner's", draft: plain(Some(transport()), Manual), gap: None },
        Case { name: "top level with children, a template's", draft: plain(Some(transport()), Template), gap: None },
        Case { name: "a subcategory", draft: plain(Some(taxi()), Model), gap: None },
        Case { name: "top level without children", draft: plain(Some(cafe()), Model), gap: None },
        Case { name: "top level whose children are archived", draft: plain(Some(home()), Model), gap: None },
        Case { name: "Goals", draft: plain(Some(goals()), Model), gap: None },
        Case { name: "Loans", draft: plain(Some(loans()), Model), gap: None },
        Case { name: "Unknown", draft: plain(Some(unknown()), Model), gap: None },
        Case { name: "Surcharges", draft: d(Income, Some(surcharges()), Model), gap: None },
        Case { name: "a goal named", draft: draft(DraftSpec { goal: Some(id(300)), ..Default::default() }), gap: None },
        Case { name: "under a goal's subcategory", draft: plain(Some(goal_sub()), Manual), gap: None },
        Case {
            name: "a payment on a debt",
            draft: draft(DraftSpec { debt: Some(id(301)), ..Default::default() }),
            gap: None,
        },
        Case {
            name: "a refund of a purchase",
            draft: draft(DraftSpec { kind: Refund, refund_of: Some(id(302)), ..Default::default() }),
            gap: None,
        },
        Case { name: "money back", draft: d(Reimbursement, None, Manual), gap: None },
        Case {
            name: "a split with an uncategorised part",
            draft: draft(DraftSpec { parts: 2, ..Default::default() }),
            gap: None,
        },
        Case { name: "a category the tree does not know", draft: plain(Some(stranger()), Manual), gap: None },
        Case { name: "income filed", draft: d(Income, Some(salary()), Manual), gap: None },
    ]
}
