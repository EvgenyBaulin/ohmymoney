//! Port of CoreSample/SampleExpectations.swift.

use std::collections::BTreeMap;

use core_kit::model::{Quality, ReimbursementStatus};
use core_kit::{AmountE4, MonthKey, Uuid};

/// Parts of purchases paid for somebody else, by what became of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ForOthers {
    pub paid: AmountE4,
    /// What reimbursements brought back for these parts, in rubles.
    pub returned: AmountE4,
    pub written_off: AmountE4,
    pub waiting: AmountE4,
    /// How much less than a part came back before it was closed.
    pub shortfall: AmountE4,
}

/// The known answers of one month.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Month {
    /// My expenses of the operations dated in the month.
    pub my_expenses: AmountE4,
    /// The same money by top-level category; the `None` key holds the parts without one.
    pub by_root_category: BTreeMap<Option<Uuid>, AmountE4>,
    /// The same money by quality: the stored one, or the one the rules give a part that has none.
    pub by_quality: BTreeMap<Quality, AmountE4>,
    pub for_others: ForOthers,
    /// Income that belongs to the month.
    pub income: AmountE4,
    /// The surplus of reimbursements — income in Surcharges — that belongs to the month.
    pub surplus: AmountE4,
    /// Cashback that belongs to the month, by the payment method it came to.
    pub cashback_by_method: BTreeMap<Uuid, AmountE4>,
}

/// The answers the synthetic history is known to have, month by month.
///
/// The generator keeps them itself while it writes each operation: it knows what it meant by it —
/// my purchase, a refund, a part for a friend that will be written off, a payment on something
/// bought in instalments — and adds the money to the right figure there and then. Nothing here
/// reads the operations back through a rule of the app, so the analytics can be checked against
/// it rather than against themselves. Deleted operations add nothing.
///
/// Spending figures belong to the month of the date; income to the month it is for
/// (`period_month`, otherwise the month of the date); the money paid for others to the month of
/// the purchase, whenever it came back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct SampleExpectations {
    months: BTreeMap<MonthKey, Month>,
}

impl SampleExpectations {
    /// The answers of `month`; an empty month when nothing was recorded for it.
    pub fn month(&self, month: MonthKey) -> Month {
        self.months.get(&month).cloned().unwrap_or_default()
    }

    /// Every month with something recorded, oldest first.
    pub fn months(&self) -> &BTreeMap<MonthKey, Month> {
        &self.months
    }

    /// Every month something was recorded for, oldest first.
    pub fn month_keys(&self) -> Vec<MonthKey> {
        self.months.keys().copied().collect()
    }

    fn entry(&mut self, month: MonthKey) -> &mut Month {
        self.months.entry(month).or_default()
    }

    /// My spending of `amount` in `month` under its root category and quality (a refund comes
    /// with a minus).
    pub fn spend(&mut self, amount: AmountE4, month: MonthKey, root: Option<Uuid>, quality: Quality) {
        let entry = self.entry(month);
        entry.my_expenses += amount;
        *entry.by_root_category.entry(root).or_default() += amount;
        *entry.by_quality.entry(quality).or_default() += amount;
    }

    /// A part bought for somebody else. A written-off part is my spending too, and the caller adds
    /// it through `spend`; a returned one is settled by `settle`.
    pub(crate) fn pay_for_others(&mut self, amount: AmountE4, month: MonthKey, status: ReimbursementStatus) {
        let entry = self.entry(month);
        entry.for_others.paid += amount;
        match status {
            ReimbursementStatus::Expected => entry.for_others.waiting += amount,
            ReimbursementStatus::WrittenOff => entry.for_others.written_off += amount,
            ReimbursementStatus::Returned => {}
        }
    }

    /// A reimbursement closed a part bought in `month`: what its link carries came back, the rest
    /// of the part is the shortfall.
    pub(crate) fn settle(&mut self, returned: AmountE4, shortfall: AmountE4, month: MonthKey) {
        let entry = self.entry(month);
        entry.for_others.returned += returned;
        entry.for_others.shortfall += shortfall;
    }

    /// Money back covered only some of a part bought in `month`: what came back is returned, and
    /// the part waits for the rest of it — no shortfall, since it is still owed.
    pub(crate) fn settle_partly(&mut self, returned: AmountE4, month: MonthKey) {
        let entry = self.entry(month);
        entry.for_others.returned += returned;
        entry.for_others.waiting -= returned;
    }

    pub(crate) fn receive(&mut self, amount: AmountE4, month: MonthKey, cashback_to: Option<Uuid>, is_surplus: bool) {
        let entry = self.entry(month);
        entry.income += amount;
        if let Some(method) = cashback_to {
            *entry.cashback_by_method.entry(method).or_default() += amount;
        }
        if is_surplus {
            entry.surplus += amount;
        }
    }
}
