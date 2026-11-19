//! Port of CoreKit/Model/Drafts.swift.

#![allow(unused_imports)]

use crate::kit::prelude::*;
use crate::model::*;

/// What the entry line and the ↓ panel build before anything is written to the database.
/// A draft is always validated first: parts must add up to the total.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionDraft {
    pub kind: TransactionKind,
    pub occurred_at: Instant,
    pub currency: CurrencyCode,
    pub amount: AmountE4,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_expression: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<Decimal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_date: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_source: Option<RateSource>,
    pub rate_provisional: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_method_id: Option<Uuid>,
    /// «Списано со счёта»: what the account moved when it does not hold `currency` — its main
    /// currency and the amount the bank showed. Both `nil` otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_currency: Option<CurrencyCode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_amount: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period_month: Option<MonthKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debt_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credit_debt_id: Option<Uuid>,
    pub parts: Vec<PartDraft>,
    /// The card that paid, a card of `paymentMethodId`; `nil` — the account itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<Uuid>,
    /// The cashback the owner typed, in the currency that moves on the account.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cashback: Option<Money>,
    /// «Разовое»: left out of the averages and forecasts, kept in the totals and the limits. The
    /// panel edits it, so an edit that rebuilds the operation from the draft keeps the mark.
    pub is_one_off: bool,
    /// The warranty and the return term of what was bought, and where the original lies. The panel
    /// edits them, so an edit that rebuilds the operation from the draft keeps them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warranty_until: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warranty_where: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_until: Option<DateOnly>,
    /// The discount, the answer about regret, the wait for a refund and the mileage of a fill-up.
    /// The panel and the questions edit them, so an edit that rebuilds the operation from the draft
    /// keeps them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discount_e4: Option<AmountE4>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regret: Option<PurchaseRegret>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regret_asked_on: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refund_waiting_until: Option<DateOnly>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub odometer_km: Option<i64>,
    /// The merchant category and the commission a bank's text named. The panel edits the code, so
    /// an edit that rebuilds the operation from the draft keeps both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcc: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fee_e4: Option<AmountE4>,
}

impl Default for TransactionDraft {
    fn default() -> Self {
        TransactionDraft {
            kind: TransactionKind::Expense,
            occurred_at: Instant::now(),
            currency: CurrencyCode::rub(),
            amount: AmountE4::ZERO,
            amount_expression: None,
            rate: None,
            rate_date: None,
            rate_source: None,
            rate_provisional: false,
            note: None,
            place_id: None,
            payment_method_id: None,
            account_currency: None,
            account_amount: None,
            period_month: None,
            debt_id: None,
            credit_debt_id: None,
            parts: Vec::new(),
            card_id: None,
            cashback: None,
            is_one_off: false,
            warranty_until: None,
            warranty_where: None,
            return_until: None,
            discount_e4: None,
            regret: None,
            regret_asked_on: None,
            refund_waiting_until: None,
            odometer_km: None,
            mcc: None,
            fee_e4: None,
        }
    }
}

/// One part of a draft: its own category, quality, amount and analytics cuts.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartDraft {
    pub id: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Uuid>,
    pub category_source: CategorySource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<Quality>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality_source: Option<QualitySource>,
    pub amount: AmountE4,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_expression: Option<String>,
    pub for_whom: ForWhom,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_person_id: Option<Uuid>,
    pub reimbursable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub debtor_person_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reimbursement_status: Option<ReimbursementStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// A refund part: the part of a purchase it takes money back from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refund_of_part_id: Option<Uuid>,
    /// The tax deduction the money of the part counts towards; `nil` — none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_deduction: Option<TaxDeductionKind>,
}

impl Default for PartDraft {
    fn default() -> Self {
        PartDraft {
            id: Uuid::new_v4(),
            category_id: None,
            category_source: CategorySource::Manual,
            quality: None,
            quality_source: None,
            amount: AmountE4::ZERO,
            amount_expression: None,
            for_whom: ForWhom::Me,
            for_person_id: None,
            reimbursable: false,
            debtor_person_id: None,
            reimbursement_status: None,
            event_id: None,
            goal_id: None,
            note: None,
            refund_of_part_id: None,
            tax_deduction: None,
        }
    }
}

impl TransactionDraft {
    pub fn from_entry(entry: &TransactionEntry) -> Self {
        let t = &entry.transaction;
        TransactionDraft {
            kind: t.kind,
            occurred_at: t.occurred_at,
            currency: t.currency.clone(),
            amount: t.amount_e4,
            amount_expression: t.amount_expr.clone(),
            rate: t.rate,
            rate_date: t.rate_date,
            rate_source: t.rate_source,
            rate_provisional: t.rate_provisional,
            note: t.note.clone(),
            place_id: t.place_id,
            payment_method_id: t.payment_method_id,
            account_currency: t.account_currency.clone(),
            account_amount: t.account_amount_e4,
            period_month: t.period_month,
            debt_id: t.debt_id,
            credit_debt_id: t.credit_debt_id,
            parts: entry.parts.iter().map(PartDraft::from_part).collect(),
            card_id: t.card_id,
            cashback: t.cashback.clone(),
            is_one_off: t.is_one_off,
            warranty_until: t.warranty_until,
            warranty_where: t.warranty_where.clone(),
            return_until: t.return_until,
            discount_e4: t.discount_e4,
            regret: t.regret,
            regret_asked_on: t.regret_asked_on,
            refund_waiting_until: t.refund_waiting_until,
            odometer_km: t.odometer_km,
            mcc: t.mcc.clone(),
            fee_e4: t.fee_e4,
        }
    }

    pub fn unallocated(&self) -> AmountE4 {
        self.amount - AmountE4::sum(self.parts.iter().map(|p| p.amount))
    }

    pub fn is_balanced(&self) -> bool {
        !self.parts.is_empty() && self.unallocated().is_zero()
    }

    /// One part takes the whole amount: a draft without parts gets one, a single part follows
    /// the amount.
    pub fn normalize_single_part(&mut self) {
        if self.parts.is_empty() {
            self.parts = vec![PartDraft { amount: self.amount, ..Default::default() }];
        } else if self.parts.len() == 1 {
            self.parts[0].amount = self.amount;
        }
    }

    /// The operation the draft describes, written on a device in `time_zone` at `now`. The
    /// rubles come from `rubles_converter`, or from the ruble leg the bank showed; the rubles of
    /// the parts are split from that total so rounding never loses a unit.
    pub fn materialize(
        &self,
        id: Uuid,
        now: Instant,
        time_zone: &crate::kit::zone::Zone,
        rubles_converter: &dyn Fn(AmountE4) -> Result<AmountE4, CoreError>,
    ) -> Result<TransactionEntry, CoreError> {
        let mut rate = self.rate;
        let mut rate_source = self.rate_source;
        let mut rate_provisional = self.rate_provisional;
        let total_rub = if let Some(leg) = self.ruble_leg() {
            let prefill =
                rate.and_then(|r| self.amount.decimal().checked_mul(r).and_then(|v| AmountE4::from_decimal(v).ok()));
            if prefill != Some(leg) && !self.amount.is_zero() {
                rate = leg.decimal().checked_div(self.amount.decimal()).map(|v| decimal_math::round(v, 6));
                rate_source = Some(RateSource::Manual);
                rate_provisional = false;
            }
            leg
        } else {
            rubles_converter(self.amount)?
        };
        let warranty_place =
            self.warranty_where.as_deref().map(text::trimmed).filter(|w| !w.is_empty()).map(str::to_string);
        let transaction = Transaction {
            id,
            kind: self.kind,
            occurred_at: self.occurred_at,
            currency: self.currency.clone(),
            amount_e4: self.amount,
            amount_expr: self.amount_expression.clone(),
            rate,
            rate_date: self.rate_date,
            rate_source,
            rate_provisional,
            amount_rub_e4: total_rub,
            note: self.note.clone(),
            place_id: self.place_id,
            payment_method_id: self.payment_method_id,
            account_currency: self.account_currency.clone(),
            account_amount_e4: self.account_amount,
            period_month: self.period_month,
            debt_id: self.debt_id,
            credit_debt_id: self.credit_debt_id,
            created_at: now,
            updated_at: now,
            card_id: self.card_id,
            cashback: self.cashback.clone(),
            time_zone_id: crate::kit::travel_day::TravelDay::recorded_id(time_zone),
            is_one_off: self.is_one_off,
            warranty_until: self.warranty_until,
            warranty_where: warranty_place,
            return_until: self.return_until,
            discount_e4: self.discount_e4,
            regret: self.regret,
            regret_asked_on: self.regret_asked_on,
            refund_waiting_until: self.refund_waiting_until,
            odometer_km: self.odometer_km,
            mcc: MerchantCode::normalized(self.mcc.as_deref()),
            fee_e4: self.fee_e4,
            ..Default::default()
        };
        let amounts: Vec<AmountE4> = self.parts.iter().map(|p| p.amount).collect();
        let shares = total_rub.allocated(&amounts, self.amount);
        let parts = self.parts.iter().zip(shares).map(|(part, rubles)| part.materialize(id, rubles)).collect();
        Ok(TransactionEntry { transaction, parts })
    }

    /// The draft as an edit of `original`: its id, and what belongs to the record kept.
    pub fn materialize_updating(
        &self,
        original: &TransactionEntry,
        now: Instant,
        time_zone: &crate::kit::zone::Zone,
        rubles_converter: &dyn Fn(AmountE4) -> Result<AmountE4, CoreError>,
    ) -> Result<TransactionEntry, CoreError> {
        Ok(self.materialize(original.id(), now, time_zone, rubles_converter)?.rebased(original))
    }

    /// The rubles the bank showed for an operation in another currency on a ruble account —
    /// unless a part refunds another, whose rubles follow the original's.
    fn ruble_leg(&self) -> Option<AmountE4> {
        if self.account_currency != Some(CurrencyCode::rub())
            || self.currency == CurrencyCode::rub()
            || self.parts.iter().any(|p| p.refund_of_part_id.is_some())
        {
            return None;
        }
        self.account_amount
    }
}

impl PartDraft {
    pub fn from_part(part: &TransactionPart) -> Self {
        PartDraft {
            id: part.id,
            category_id: part.category_id,
            category_source: part.category_source,
            quality: part.quality,
            quality_source: part.quality_source,
            amount: part.amount_e4,
            amount_expression: None,
            for_whom: part.for_whom,
            for_person_id: part.for_person_id,
            reimbursable: part.reimbursable,
            debtor_person_id: part.debtor_person_id,
            reimbursement_status: part.reimbursement_status,
            event_id: part.event_id,
            goal_id: part.goal_id,
            note: part.note.clone(),
            refund_of_part_id: part.refund_of_part_id,
            tax_deduction: part.tax_deduction,
        }
    }

    pub fn materialize(&self, transaction_id: Uuid, amount_rub: AmountE4) -> TransactionPart {
        TransactionPart {
            id: self.id,
            transaction_id,
            category_id: self.category_id,
            category_source: self.category_source,
            quality: self.quality,
            quality_source: self.quality_source,
            amount_e4: self.amount,
            amount_rub_e4: amount_rub,
            for_whom: self.for_whom,
            for_person_id: self.for_person_id,
            reimbursable: self.reimbursable,
            debtor_person_id: self.debtor_person_id,
            reimbursement_status: if self.reimbursable {
                Some(self.reimbursement_status.unwrap_or(ReimbursementStatus::Expected))
            } else {
                None
            },
            event_id: self.event_id,
            goal_id: self.goal_id,
            note: self.note.clone(),
            refund_of_part_id: self.refund_of_part_id,
            tax_deduction: self.tax_deduction,
        }
    }
}
