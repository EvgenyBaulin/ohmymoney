//! Port of CoreAccounting/QuickEntry/SplitBar.swift.

use core_kit::kit::decimal_math;
use core_kit::{AmountE4, Decimal};

/// The bar of an operation's amount the owner drags a border along to split it into parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SplitBar {
    pub total: AmountE4,
    /// The stop of the drag.
    pub step: AmountE4,
}

impl SplitBar {
    pub const PREFERRED_STEP: AmountE4 = AmountE4::whole(10);

    /// `None` when the amount cannot be split at all.
    pub fn new(total: AmountE4) -> Option<SplitBar> {
        let step = [Self::PREFERRED_STEP, AmountE4::whole(1), AmountE4::new(100)].into_iter().find(|c| total > *c)?;
        Some(SplitBar { total, step })
    }

    fn last_stop(&self) -> AmountE4 {
        let stops = (self.total.raw - 1) / self.step.raw;
        AmountE4::new(stops * self.step.raw)
    }

    /// The nearest stop to a typed or dragged first part, kept inside the bar.
    pub fn snapped(&self, first: AmountE4) -> AmountE4 {
        let units = decimal_math::round(
            Decimal::from(first.raw).checked_div(Decimal::from(self.step.raw)).unwrap_or(Decimal::ZERO),
            0,
        );
        let raw = decimal_math::int64_rounding(units).unwrap_or(0).saturating_mul(self.step.raw);
        AmountE4::new(raw.max(self.step.raw).min(self.last_stop().raw))
    }

    /// The border at `fraction` of the bar, as the two parts it makes.
    pub fn parts_at_fraction(&self, fraction: Decimal) -> (AmountE4, AmountE4) {
        let clamped = fraction.max(Decimal::ZERO).min(Decimal::ONE);
        let exact = Decimal::from(self.total.raw)
            .checked_mul(clamped)
            .and_then(|v| decimal_math::int64_rounding(v).ok())
            .unwrap_or(0);
        let first = self.snapped(AmountE4::new(exact));
        (first, self.total - first)
    }

    /// A first part typed by the owner, to the unit.
    pub fn parts_exact_first(&self, first: AmountE4) -> Option<(AmountE4, AmountE4)> {
        if first <= AmountE4::ZERO || first >= self.total {
            return None;
        }
        Some((first, self.total - first))
    }

    /// A bar with several borders: the parts they make.
    pub fn parts_at_fractions(&self, fractions: &[Decimal]) -> Option<Vec<AmountE4>> {
        if fractions.is_empty() {
            return Some(vec![self.total]);
        }
        let count = fractions.len() as i64 + 1;
        if count.saturating_mul(self.step.raw) > self.total.raw {
            return None;
        }
        let mut borders: Vec<i64> = fractions.iter().map(|f| self.parts_at_fraction(*f).0.raw).collect();
        borders.sort();
        for index in 1..borders.len() {
            borders[index] = borders[index].max(borders[index - 1] + self.step.raw);
        }
        let mut limit = self.last_stop().raw;
        for index in (0..borders.len()).rev() {
            borders[index] = borders[index].min(limit);
            limit = borders[index] - self.step.raw;
        }
        if !borders.first().is_some_and(|b| *b >= self.step.raw) {
            return None;
        }
        let mut result = Vec::new();
        let mut previous = 0;
        for border in borders {
            result.push(AmountE4::new(border - previous));
            previous = border;
        }
        result.push(AmountE4::new(self.total.raw - previous));
        Some(result)
    }
}
