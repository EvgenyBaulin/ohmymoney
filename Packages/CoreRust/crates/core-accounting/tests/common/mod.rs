//! The fixtures the accounting tests share: the Rust side of `CoreAccountingTests/Fixtures.swift`.
#![allow(dead_code)]

use core_accounting::category_tree::CategoryTree;
use core_kit::kit::decimal_math;
use core_kit::model::{
    Category, CategoryKind, Debt, DebtDirection, DebtOrigin, DebtType, ForWhom, PartDraft, Quality, QualitySource,
    ReimbursementStatus, SystemRole, Transaction, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, DateOnly, Instant, Uuid};

/// `00000000-0000-0000-0000-<number>`.
pub fn id(number: u64) -> Uuid {
    Uuid::parse(&format!("00000000-0000-0000-0000-{number:012}")).unwrap()
}

pub fn money(whole: i64) -> AmountE4 {
    AmountE4::whole(whole)
}

/// A plain decimal such as «1250.5»; anything else is a mistake of the test.
pub fn money_text(text: &str) -> Option<AmountE4> {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let plain = !whole.is_empty()
        && whole.chars().all(|c| c.is_ascii_digit())
        && (fraction.is_empty() && !digits.contains('.')
            || (1..=4).contains(&fraction.len()) && fraction.chars().all(|c| c.is_ascii_digit()));
    if !plain {
        return None;
    }
    AmountE4::from_decimal(decimal_math::decimal_from_plain(text)?).ok()
}

pub fn m(text: &str) -> AmountE4 {
    money_text(text).unwrap_or_else(|| panic!("«{text}» is not an amount: write a plain decimal, such as 1250.5"))
}

pub fn day(iso: &str) -> DateOnly {
    DateOnly::from_iso(iso).unwrap_or(DateOnly::new(2026, 1, 1))
}

pub fn moment(iso: &str) -> Instant {
    CalendarContext::utc().start_of_day(day(iso))
}

#[derive(Clone)]
pub struct PartSpec {
    pub category: Option<Uuid>,
    pub for_whom: ForWhom,
    pub reimbursable: bool,
    pub status: Option<ReimbursementStatus>,
    pub debtor: Option<Uuid>,
    pub goal: Option<Uuid>,
    pub quality: Option<Quality>,
    pub quality_source: Option<QualitySource>,
    pub note: Option<String>,
}

impl Default for PartSpec {
    fn default() -> Self {
        PartSpec {
            category: None,
            for_whom: ForWhom::Me,
            reimbursable: false,
            status: None,
            debtor: None,
            goal: None,
            quality: None,
            quality_source: None,
            note: None,
        }
    }
}

pub fn part_with(part_id: Uuid, amount: AmountE4, spec: PartSpec) -> TransactionPart {
    TransactionPart {
        id: part_id,
        transaction_id: id(0),
        category_id: spec.category,
        quality: spec.quality,
        quality_source: spec.quality_source,
        amount_e4: amount,
        for_whom: spec.for_whom,
        reimbursable: spec.reimbursable,
        debtor_person_id: spec.debtor,
        reimbursement_status: if spec.reimbursable {
            Some(spec.status.unwrap_or(ReimbursementStatus::Expected))
        } else {
            spec.status
        },
        goal_id: spec.goal,
        note: spec.note,
        ..TransactionPart::new(id(0), amount)
    }
}

pub fn part(part_id: Uuid, amount: AmountE4, category: Option<Uuid>) -> TransactionPart {
    part_with(part_id, amount, PartSpec { category, ..Default::default() })
}

#[derive(Clone)]
pub struct EntrySpec {
    pub kind: TransactionKind,
    pub on: &'static str,
    pub note: Option<String>,
    pub debt_id: Option<Uuid>,
    pub credit_debt_id: Option<Uuid>,
    pub deleted: bool,
}

impl Default for EntrySpec {
    fn default() -> Self {
        EntrySpec {
            kind: TransactionKind::Expense,
            on: "2026-03-10",
            note: None,
            debt_id: None,
            credit_debt_id: None,
            deleted: false,
        }
    }
}

pub fn entry_with(transaction_id: Uuid, spec: EntrySpec, parts: Vec<TransactionPart>) -> TransactionEntry {
    let parts: Vec<TransactionPart> = parts.into_iter().map(|p| TransactionPart { transaction_id, ..p }).collect();
    let when = moment(spec.on);
    let transaction = Transaction {
        id: transaction_id,
        kind: spec.kind,
        occurred_at: when,
        amount_e4: AmountE4::sum(parts.iter().map(|p| p.amount_e4)),
        amount_rub_e4: AmountE4::sum(parts.iter().map(|p| p.amount_rub_e4)),
        note: spec.note,
        debt_id: spec.debt_id,
        credit_debt_id: spec.credit_debt_id,
        created_at: when,
        updated_at: when,
        deleted_at: if spec.deleted { Some(when) } else { None },
        ..Transaction::new(spec.kind, when, core_kit::CurrencyCode::rub(), AmountE4::ZERO)
    };
    TransactionEntry { transaction, parts }
}

pub fn entry(transaction_id: Uuid, parts: Vec<TransactionPart>) -> TransactionEntry {
    entry_with(transaction_id, EntrySpec::default(), parts)
}

pub fn draft_part(part_id: Uuid, amount: AmountE4, category: Option<Uuid>) -> PartDraft {
    PartDraft { id: part_id, category_id: category, amount, ..Default::default() }
}

/// The starting categories of the tests.
pub struct StartingCategories {
    pub tree: CategoryTree,
    pub goals: Uuid,
    pub goals_trip: Uuid,
    pub loans: Uuid,
    pub loans_car: Uuid,
    pub surcharges: Uuid,
    pub unknown: Uuid,
    pub groceries: Uuid,
    pub education: Uuid,
    pub health: Uuid,
    pub pharmacy: Uuid,
    pub car: Uuid,
    pub fines: Uuid,
    pub fuel: Uuid,
    pub other: Uuid,
    pub fees: Uuid,
    pub salary: Uuid,
    pub bonus: Uuid,
}

pub fn category(
    category_id: Uuid,
    parent: Option<Uuid>,
    kind: CategoryKind,
    name: &str,
    quality: Option<Quality>,
    role: Option<SystemRole>,
) -> Category {
    Category {
        id: category_id,
        parent_id: parent,
        kind,
        name: name.to_string(),
        quality,
        system_role: role,
        ..Default::default()
    }
}

impl StartingCategories {
    pub fn new() -> Self {
        let e = CategoryKind::Expense;
        let list = vec![
            category(id(100), None, e, "Goals", Some(Quality::Good), Some(SystemRole::Goals)),
            category(id(101), Some(id(100)), e, "Trip", None, None),
            category(id(102), None, e, "Loans", Some(Quality::Neutral), Some(SystemRole::Loans)),
            category(id(103), Some(id(102)), e, "Car loan", None, None),
            category(id(104), None, CategoryKind::Income, "Surcharges", None, Some(SystemRole::Surcharges)),
            category(id(105), None, e, "Unknown", None, Some(SystemRole::Unknown)),
            category(id(110), None, e, "Groceries", Some(Quality::Neutral), None),
            category(id(111), None, e, "Education", Some(Quality::Good), None),
            category(id(112), None, e, "Health", Some(Quality::Good), None),
            category(id(113), Some(id(112)), e, "Pharmacy", None, None),
            category(id(114), None, e, "Car", Some(Quality::Neutral), None),
            category(id(115), Some(id(114)), e, "Fines", Some(Quality::Bad), None),
            category(id(116), Some(id(114)), e, "Fuel", None, None),
            category(id(117), None, e, "Other", Some(Quality::Neutral), None),
            category(id(118), Some(id(117)), e, "Fees", Some(Quality::Bad), None),
            category(id(119), None, CategoryKind::Income, "Salary", None, None),
            category(id(120), Some(id(119)), CategoryKind::Income, "Bonus", None, None),
        ];
        StartingCategories {
            tree: CategoryTree::new(&list),
            goals: id(100),
            goals_trip: id(101),
            loans: id(102),
            loans_car: id(103),
            surcharges: id(104),
            unknown: id(105),
            groceries: id(110),
            education: id(111),
            health: id(112),
            pharmacy: id(113),
            car: id(114),
            fines: id(115),
            fuel: id(116),
            other: id(117),
            fees: id(118),
            salary: id(119),
            bonus: id(120),
        }
    }
}

pub fn existing_debt(debt_id: Uuid, subcategory: Option<Uuid>) -> Debt {
    Debt {
        id: debt_id,
        direction: DebtDirection::IOwe,
        type_: DebtType::Loan,
        name: "Bank loan".to_string(),
        payments_are_expenses: true,
        origin: DebtOrigin::Existing,
        loans_subcategory_id: subcategory,
        ..Default::default()
    }
}

pub fn purchase_debt(debt_id: Uuid) -> Debt {
    Debt {
        id: debt_id,
        direction: DebtDirection::IOwe,
        type_: DebtType::Installment,
        name: "Laptop in instalments".to_string(),
        payments_are_expenses: false,
        origin: DebtOrigin::Purchase,
        ..Default::default()
    }
}
pub mod card_fixture;
pub mod cashback;
pub mod count_book;
pub mod dice;
pub mod entry_fixture;
pub mod money_back_model;
pub mod rule_book;
