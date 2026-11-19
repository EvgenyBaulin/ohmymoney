//! Port of CoreAccounting/DebtRules.swift and its extensions (DebtRules+*.swift).

pub mod actions;
pub mod delete;
pub mod edit;
pub mod pledge;
pub mod repayment;
pub mod tranche;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use core_kit::kit::{decimal_math, text};
use core_kit::model::{Debt, DebtDirection, DebtEntry, DebtEntryKind, DebtOrigin, Quality, QualitySource, SystemRole};
use core_kit::{AmountE4, DateOnly, Decimal, Uuid};

pub use actions::DebtActionError;
pub use delete::{DebtDeletion, PaymentMeaning};
pub use edit::DebtJournalEdit;
pub use repayment::{DebtRepaymentOutcome, RepaymentError};

/// What one kind of journal line does to the balance of a debt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DebtEntryEffect {
    /// Plus: the debt grows.
    Increases,
    /// Minus: the debt shrinks.
    Decreases,
    /// Either way — the caller decides and the sign is kept as given.
    Signed,
}

/// Subtotal of one group of journal lines (`group_name`) inside a debt.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DebtGroupTotal {
    pub group_name: Option<String>,
    pub total_e4: AmountE4,
    pub count: usize,
}

/// The expense a debt payment produces: it lives in the system Loans category, in the
/// subcategory of that debt, and starts out `neutral`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LoanExpense {
    pub debt_id: Uuid,
    pub amount_e4: AmountE4,
    pub subcategory_id: Option<Uuid>,
    pub quality: Quality,
    pub quality_source: QualitySource,
}

impl LoanExpense {
    pub fn new(debt_id: Uuid, amount_e4: AmountE4, subcategory_id: Option<Uuid>) -> Self {
        LoanExpense {
            debt_id,
            amount_e4,
            subcategory_id,
            quality: Quality::Neutral,
            quality_source: QualitySource::Category,
        }
    }

    pub fn system_role(&self) -> SystemRole {
        SystemRole::Loans
    }
}

/// What one payment against a debt asks to be written: always a journal line, and an expense
/// only for the debts whose payments are expenses.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DebtPaymentOutcome {
    pub entry: DebtEntry,
    pub expense: Option<LoanExpense>,
}

impl DebtPaymentOutcome {
    pub fn is_expense(&self) -> bool {
        self.expense.is_some()
    }

    /// The journal line is negative, so the payment always reduces the balance by this.
    pub fn reduces_balance_by_e4(&self) -> AmountE4 {
        self.entry.amount_e4.magnitude()
    }
}

/// A debt that a third party paid off, with the money moving into another debt.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DebtTransfer {
    pub out: DebtEntry,
    pub into: DebtEntry,
    /// `true` when the transfer covers everything that was left on the source debt.
    pub closes_source: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DebtError {
    NegativeAmount,
    ShareOutOfRange,
    SameDebt,
    /// A transfer of more than is left on the debt it comes from.
    ExceedsBalance,
}

impl fmt::Display for DebtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            DebtError::NegativeAmount => "A debt entry needs an amount above zero.",
            DebtError::ShareOutOfRange => "A share has to be above zero and at most the whole amount.",
            DebtError::SameDebt => "A debt cannot be transferred into itself.",
            DebtError::ExceedsBalance => "A transfer cannot move more than is left on the debt.",
        })
    }
}

impl std::error::Error for DebtError {}

/// The fields of a journal line `DebtRules::make_entry` builds; what is not given is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDebtEntry {
    pub id: Uuid,
    pub debt_id: Uuid,
    pub kind: DebtEntryKind,
    pub amount_e4: AmountE4,
    pub full_amount_e4: Option<AmountE4>,
    pub share: Option<Decimal>,
    pub date: Option<DateOnly>,
    pub group_name: Option<String>,
    pub description: Option<String>,
    pub transaction_id: Option<Uuid>,
    pub note: Option<String>,
    pub closes_term: bool,
}

impl NewDebtEntry {
    pub fn new(debt_id: Uuid, kind: DebtEntryKind, amount_e4: AmountE4) -> Self {
        NewDebtEntry {
            id: Uuid::new_v4(),
            debt_id,
            kind,
            amount_e4,
            full_amount_e4: None,
            share: None,
            date: None,
            group_name: None,
            description: None,
            transaction_id: None,
            note: None,
            closes_term: false,
        }
    }
}

/// Debts and credits. A journal line carries a signed amount: plus grows the debt, minus reduces
/// it; the balance of a debt is the sum of its lines.
///
/// A debt I already had records each payment as an expense in Loans; something bought on credit
/// here records the expense once, at the purchase, and the payments only reduce the balance.
/// Balances never reach the overview or the analytics: they are not spending.
pub struct DebtRules;

impl DebtRules {
    pub fn effect(kind: DebtEntryKind) -> DebtEntryEffect {
        match kind {
            DebtEntryKind::Borrowed | DebtEntryKind::TransferIn => DebtEntryEffect::Increases,
            DebtEntryKind::Payment | DebtEntryKind::Offset | DebtEntryKind::TransferOut => DebtEntryEffect::Decreases,
            DebtEntryKind::Adjustment => DebtEntryEffect::Signed,
        }
    }

    /// Puts the sign of the kind on an amount the UI collected without one.
    pub fn signed_amount(amount: AmountE4, kind: DebtEntryKind) -> AmountE4 {
        match Self::effect(kind) {
            DebtEntryEffect::Increases => amount.magnitude(),
            DebtEntryEffect::Decreases => -amount.magnitude(),
            DebtEntryEffect::Signed => amount,
        }
    }

    /// The balance left on a debt: plus means it is still owed.
    pub fn balance<'a>(entries: impl IntoIterator<Item = &'a DebtEntry>) -> AmountE4 {
        AmountE4::sum(entries.into_iter().map(|e| e.amount_e4))
    }

    pub fn balance_of(debt_id: Uuid, entries: &[DebtEntry]) -> AmountE4 {
        Self::balance(entries.iter().filter(|e| e.debt_id == debt_id))
    }

    /// Subtotals per group, in the order the groups first appear in the journal.
    pub fn group_totals(entries: &[DebtEntry]) -> Vec<DebtGroupTotal> {
        let mut order: Vec<Option<String>> = Vec::new();
        let mut totals: HashMap<Option<String>, (AmountE4, usize)> = HashMap::new();
        for entry in entries {
            let slot = totals.entry(entry.group_name.clone()).or_insert_with(|| {
                order.push(entry.group_name.clone());
                (AmountE4::ZERO, 0)
            });
            slot.0 += entry.amount_e4;
            slot.1 += 1;
        }
        order
            .into_iter()
            .map(|group_name| {
                let (total_e4, count) = totals.get(&group_name).copied().unwrap_or_default();
                DebtGroupTotal { group_name, total_e4, count }
            })
            .collect()
    }

    /// Totals for the two lists of the Debts section, by direction.
    pub fn balances(debts: &[Debt], entries: &[DebtEntry]) -> BTreeMap<DebtDirection, AmountE4> {
        let mut by_debt: HashMap<Uuid, AmountE4> = HashMap::new();
        for entry in entries {
            *by_debt.entry(entry.debt_id).or_default() += entry.amount_e4;
        }
        let mut totals = BTreeMap::new();
        for debt in debts.iter().filter(|d| !d.closed) {
            let balance = by_debt.get(&debt.id).copied().unwrap_or_default();
            *totals.entry(debt.direction).or_insert(AmountE4::ZERO) += balance;
        }
        totals
    }

    /// «The whole thing was 1 000 000 and my share is a half» — the amount of the line.
    pub fn share(full_amount: AmountE4, share: Decimal) -> Result<AmountE4, DebtError> {
        if share <= Decimal::ZERO || share > Decimal::ONE {
            return Err(DebtError::ShareOutOfRange);
        }
        if full_amount.is_negative() {
            return Err(DebtError::NegativeAmount);
        }
        full_amount
            .decimal()
            .checked_mul(share)
            .and_then(|v| AmountE4::from_decimal(v).ok())
            .ok_or(DebtError::NegativeAmount)
    }

    /// Builds a journal line, applying the sign of its kind. The group, the description and the
    /// note are kept without the spaces around them, and one of spaces alone is none.
    pub fn make_entry(fields: NewDebtEntry) -> DebtEntry {
        DebtEntry {
            id: fields.id,
            debt_id: fields.debt_id,
            group_name: Self::cleaned(fields.group_name.as_deref()),
            date: fields.date,
            description: Self::cleaned(fields.description.as_deref()),
            full_amount_e4: fields.full_amount_e4,
            share: fields.share,
            amount_e4: Self::signed_amount(fields.amount_e4, fields.kind),
            kind: fields.kind,
            transaction_id: fields.transaction_id,
            note: Self::cleaned(fields.note.as_deref()),
            closes_term: fields.closes_term && fields.kind == DebtEntryKind::Payment,
            ..Default::default()
        }
    }

    /// A text as it is stored: without the spaces and line breaks around it, `None` when
    /// nothing is left.
    pub fn cleaned(text: Option<&str>) -> Option<String> {
        let trimmed = text::trimmed(text?);
        if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
    }

    /// A line for a share of a full amount: «full 1 000 000, share 1/2».
    pub fn make_share_entry(
        id: Uuid,
        debt_id: Uuid,
        kind: DebtEntryKind,
        full_amount_e4: AmountE4,
        share: Decimal,
        date: Option<DateOnly>,
        group_name: Option<&str>,
        description: Option<&str>,
        note: Option<&str>,
    ) -> Result<DebtEntry, DebtError> {
        let amount = Self::share(full_amount_e4, share)?;
        Ok(Self::make_entry(NewDebtEntry {
            id,
            full_amount_e4: Some(full_amount_e4),
            share: Some(share),
            date,
            group_name: group_name.map(str::to_string),
            description: description.map(str::to_string),
            note: note.map(str::to_string),
            ..NewDebtEntry::new(debt_id, kind, amount)
        }))
    }

    /// The first line of a debt the Debts section creates: a signed `adjustment` for a debt that
    /// already existed, a `borrowed` line only when the money changes hands now.
    pub fn opening(
        debt: &Debt,
        balance: AmountE4,
        date: Option<DateOnly>,
        money_moved_now: bool,
        description: Option<&str>,
        entry_id: Uuid,
    ) -> Result<DebtEntry, DebtError> {
        if balance.raw <= 0 {
            return Err(DebtError::NegativeAmount);
        }
        let kind = if money_moved_now { DebtEntryKind::Borrowed } else { DebtEntryKind::Adjustment };
        Ok(Self::make_entry(NewDebtEntry {
            id: entry_id,
            date,
            description: description.map(str::to_string),
            ..NewDebtEntry::new(debt.id, kind, balance)
        }))
    }

    /// «Add entry» when the debt grew without any money reaching me: a positive `adjustment`.
    pub fn growth(
        debt: &Debt,
        amount_e4: AmountE4,
        full_amount_e4: Option<AmountE4>,
        share: Option<Decimal>,
        date: Option<DateOnly>,
        group_name: Option<&str>,
        description: Option<&str>,
        entry_id: Uuid,
    ) -> Result<DebtEntry, DebtError> {
        let amount = match (full_amount_e4, share) {
            (Some(full), Some(share)) => Self::share(full, share)?,
            _ => amount_e4,
        };
        if amount.raw <= 0 {
            return Err(DebtError::NegativeAmount);
        }
        Ok(Self::make_entry(NewDebtEntry {
            id: entry_id,
            full_amount_e4,
            share,
            date,
            group_name: group_name.map(str::to_string),
            description: description.map(str::to_string),
            ..NewDebtEntry::new(debt.id, DebtEntryKind::Adjustment, amount)
        }))
    }

    /// A debt I already had records its payments as expenses, a purchase made here does not.
    pub fn default_payments_are_expenses(origin: DebtOrigin) -> bool {
        origin == DebtOrigin::Existing
    }

    /// Is the purchase itself an expense? It is, unless the debt records its payments as
    /// expenses instead: exactly one of the two sides counts.
    pub fn purchase_is_expense(debt: &Debt) -> bool {
        !Self::payment_is_expense(debt)
    }

    /// A payment is an expense only on a debt I owe.
    pub fn payment_is_expense(debt: &Debt) -> bool {
        debt.payments_are_expenses && debt.direction == DebtDirection::IOwe
    }

    /// One payment against a debt. It always reduces the balance; it is also an expense in
    /// Loans when the debt records its payments that way.
    pub fn payment(
        debt: &Debt,
        amount_e4: AmountE4,
        date: Option<DateOnly>,
        transaction_id: Option<Uuid>,
        group_name: Option<&str>,
        description: Option<&str>,
        closes_term: bool,
        entry_id: Uuid,
    ) -> Result<DebtPaymentOutcome, DebtError> {
        if amount_e4.raw <= 0 {
            return Err(DebtError::NegativeAmount);
        }
        let entry = Self::make_entry(NewDebtEntry {
            id: entry_id,
            date,
            group_name: group_name.map(str::to_string),
            description: description.map(str::to_string),
            transaction_id,
            closes_term,
            ..NewDebtEntry::new(debt.id, DebtEntryKind::Payment, amount_e4)
        });
        if !Self::payment_is_expense(debt) {
            return Ok(DebtPaymentOutcome { entry, expense: None });
        }
        let expense = LoanExpense::new(debt.id, amount_e4.magnitude(), debt.loans_subcategory_id);
        Ok(DebtPaymentOutcome { entry, expense: Some(expense) })
    }

    /// I paid something for the creditor, so the debt shrinks without a payment.
    pub fn offset(
        debt: &Debt,
        amount_e4: AmountE4,
        date: Option<DateOnly>,
        transaction_id: Option<Uuid>,
        group_name: Option<&str>,
        description: Option<&str>,
        entry_id: Uuid,
    ) -> Result<DebtEntry, DebtError> {
        if amount_e4.raw <= 0 {
            return Err(DebtError::NegativeAmount);
        }
        Ok(Self::make_entry(NewDebtEntry {
            id: entry_id,
            date,
            group_name: group_name.map(str::to_string),
            description: description.map(str::to_string),
            transaction_id,
            ..NewDebtEntry::new(debt.id, DebtEntryKind::Offset, amount_e4)
        }))
    }

    /// The opening line of something bought on credit: the debt starts at the price.
    pub fn credit_purchase_opening(
        debt: &Debt,
        amount_e4: AmountE4,
        date: Option<DateOnly>,
        transaction_id: Option<Uuid>,
        description: Option<&str>,
        entry_id: Uuid,
    ) -> Result<DebtEntry, DebtError> {
        if amount_e4.raw <= 0 {
            return Err(DebtError::NegativeAmount);
        }
        Ok(Self::make_entry(NewDebtEntry {
            id: entry_id,
            date,
            description: description.map(str::to_string),
            transaction_id,
            ..NewDebtEntry::new(debt.id, DebtEntryKind::Borrowed, amount_e4)
        }))
    }

    /// The operations that point at a debt without paying it: an `offset` or more `borrowed`.
    pub fn not_payments<'a>(journal: impl IntoIterator<Item = &'a DebtEntry>) -> HashSet<Uuid> {
        journal
            .into_iter()
            .filter(|e| e.kind == DebtEntryKind::Offset || e.kind == DebtEntryKind::Borrowed)
            .filter_map(|e| e.transaction_id)
            .collect()
    }

    /// «Уже списано до сверки» of a debt's due date: a `payment` line of min(monthly payment,
    /// balance) dated the due date, with no operation and no account. `None` when nothing is
    /// left, there is no monthly payment, or a due of its own sum was given no `owed`.
    pub fn settled_by_count(
        debt: &Debt,
        due: DateOnly,
        balance: AmountE4,
        owed: Option<AmountE4>,
        entry_id: Uuid,
    ) -> Option<DebtEntry> {
        if balance.raw <= 0 {
            return None;
        }
        let rest = match debt.monthly_payment_e4 {
            Some(monthly) if monthly.raw > 0 && debt.grace.is_none() && debt.repay_months.is_none() => {
                std::cmp::min(monthly, owed.unwrap_or(monthly))
            }
            _ => {
                if debt.has_dues() {
                    owed?
                } else {
                    return None;
                }
            }
        };
        if rest.raw <= 0 {
            return None;
        }
        Some(Self::make_entry(NewDebtEntry {
            id: entry_id,
            date: Some(due),
            closes_term: true,
            ..NewDebtEntry::new(debt.id, DebtEntryKind::Payment, std::cmp::min(rest, balance))
        }))
    }

    /// A third party paid off one debt and the amount moved into another one. The source always
    /// loses the money; the destination gains it when it runs the same way, loses it otherwise.
    pub fn transfer(
        source: &Debt,
        destination: &Debt,
        amount_e4: AmountE4,
        source_balance_e4: Option<AmountE4>,
        date: Option<DateOnly>,
        group_name: Option<&str>,
        description: Option<&str>,
        note: Option<&str>,
        out_id: Uuid,
        into_id: Uuid,
    ) -> Result<DebtTransfer, DebtError> {
        if amount_e4.raw <= 0 {
            return Err(DebtError::NegativeAmount);
        }
        if source.id == destination.id {
            return Err(DebtError::SameDebt);
        }
        if let Some(balance) = source_balance_e4
            && amount_e4 > balance
        {
            return Err(DebtError::ExceedsBalance);
        }
        let line = |id: Uuid, debt_id: Uuid, kind: DebtEntryKind| {
            Self::make_entry(NewDebtEntry {
                id,
                date,
                group_name: group_name.map(str::to_string),
                description: description.map(str::to_string),
                note: note.map(str::to_string),
                ..NewDebtEntry::new(debt_id, kind, amount_e4)
            })
        };
        let out = line(out_id, source.id, DebtEntryKind::TransferOut);
        let into_kind = if source.direction == destination.direction {
            DebtEntryKind::TransferIn
        } else {
            DebtEntryKind::TransferOut
        };
        let into = line(into_id, destination.id, into_kind);
        let closes = match source_balance_e4 {
            Some(balance) => (balance + out.amount_e4).raw <= 0,
            None => true,
        };
        Ok(DebtTransfer { out, into, closes_source: closes })
    }

    /// `decimal_math::parse` for the actions.
    pub(crate) fn parse_decimal(text: &str) -> Option<Decimal> {
        decimal_math::parse(text)
    }
}
