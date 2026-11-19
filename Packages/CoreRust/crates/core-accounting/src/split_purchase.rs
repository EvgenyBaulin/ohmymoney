//! Port of CoreAccounting/SplitPurchase.swift.

use core_kit::model::SplitPayment;
use core_kit::{AmountE4, CalendarContext, DateOnly, Decimal, string_enum};

string_enum! {
    pub enum SplitInterval {
        TwoWeeks = "twoWeeks",
        Month = "month",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SplitIssue {
    InvalidCount,
    InvalidPayment,
    InvalidDates,
    BelowPrice,
}

/// A service instalment schedule: its price is spent at purchase, its commission at payments.
pub struct SplitPurchase;

impl SplitPurchase {
    pub fn schedule(
        payment: AmountE4,
        count: i64,
        first: DateOnly,
        every: SplitInterval,
    ) -> Result<Vec<SplitPayment>, SplitIssue> {
        if !(2..=120).contains(&count) {
            return Err(SplitIssue::InvalidCount);
        }
        if payment.raw <= 0 {
            return Err(SplitIssue::InvalidPayment);
        }
        Ok((0..count)
            .map(|index| {
                let day = if every == SplitInterval::TwoWeeks {
                    CalendarContext::utc().adding_days(index * 14, first)
                } else {
                    Self::adding_months(index, first)
                };
                SplitPayment { day, amount_e4: payment, ..Default::default() }
            })
            .collect())
    }

    /// The same day `months` later, clipped to the length of that month.
    fn adding_months(months: i64, day: DateOnly) -> DateOnly {
        let total = day.year * 12 + (day.month - 1) + months;
        let year = total / 12;
        let month = total % 12 + 1;
        let length = match month {
            2 => {
                if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                    29
                } else {
                    28
                }
            }
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        DateOnly::new(year, month, day.day.min(length))
    }

    /// The schedule must cover the purchase. No fee or principal is invented to fill a shortfall.
    pub fn markup(price: AmountE4, payments: &[SplitPayment]) -> Result<AmountE4, SplitIssue> {
        if !(2..=120).contains(&payments.len()) {
            return Err(SplitIssue::InvalidCount);
        }
        if price.raw <= 0 || !payments.iter().all(|p| p.amount_e4.raw > 0) {
            return Err(SplitIssue::InvalidPayment);
        }
        if !payments.windows(2).all(|w| w[0].day < w[1].day) {
            return Err(SplitIssue::InvalidDates);
        }
        let mut total = Decimal::ZERO;
        for payment in payments {
            total = total.checked_add(payment.amount_e4.decimal()).ok_or(SplitIssue::InvalidPayment)?;
        }
        if total < price.decimal() {
            return Err(SplitIssue::BelowPrice);
        }
        let total_amount = AmountE4::from_decimal(total).map_err(|_| SplitIssue::InvalidPayment)?;
        Ok(total_amount - price)
    }
}
