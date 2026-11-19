//! What a statement line becomes in the ledger: its rubles, the operation with its one part, the
//! merge of a bank line into a hand-typed operation, and a transfer between two own accounts.

use core_kit::kit::decimal_math;
use core_kit::kit::travel_day::TravelDay;
use core_kit::model::*;
use core_kit::{AmountE4, CurrencyCode, DateOnly, Decimal, Instant, Money, Uuid, Zone};

use super::statement_duplicates::StatementDedupKey;
use super::statement_model::{ImportedOperation, StatementMoment, StatementOperationKind};
use super::statement_text::fnv1a;

/// The rubles of a line and the rate they came at.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatementRubles {
    pub amount: AmountE4,
    pub rate: Option<Decimal>,
    pub rate_date: Option<DateOnly>,
    pub source: Option<RateSource>,
    pub is_provisional: bool,
}

fn rub() -> CurrencyCode {
    CurrencyCode::new("RUB")
}

/// The rate of a currency on a day, and whether it is only the nearest one known.
pub type RateLookup<'a> = &'a dyn Fn(&CurrencyCode, DateOnly) -> Option<(Decimal, bool)>;

/// The rubles of a line: rubles as they are; a foreign line with the rubles the account moved —
/// those, at the rate they make; otherwise at the rate of the Bank of Russia of the day, or `None`
/// while there is none.
pub fn resolve_rubles(operation: &ImportedOperation, rate: RateLookup<'_>) -> Option<StatementRubles> {
    let magnitude = operation.amount.magnitude();
    if operation.currency == rub() {
        return Some(StatementRubles {
            amount: magnitude,
            rate: None,
            rate_date: None,
            source: None,
            is_provisional: false,
        });
    }
    if operation.account_currency.as_ref() == Some(&rub())
        && let Some(account) = operation.account_amount
        && !magnitude.is_zero()
    {
        let rubles = account.magnitude();
        let per_unit = decimal_math::round(rubles.decimal() / magnitude.decimal(), 6);
        return Some(StatementRubles {
            amount: rubles,
            rate: Some(per_unit),
            rate_date: Some(operation.moment.day),
            source: Some(RateSource::Imported),
            is_provisional: false,
        });
    }
    let (known, provisional) = rate(&operation.currency, operation.moment.day)?;
    if known <= Decimal::ZERO {
        return None;
    }
    let rubles = decimal_math::round(magnitude.decimal() * known, 4);
    let amount = AmountE4::from_decimal(rubles).ok()?;
    Some(StatementRubles {
        amount,
        rate: Some(known),
        rate_date: Some(operation.moment.day),
        source: Some(RateSource::Cbr),
        is_provisional: provisional,
    })
}

/// What the person chose for a line in the preview.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StatementEntryChoice {
    pub category_id: Option<Uuid>,
    pub category_source: CategorySource,
    pub quality: Option<Quality>,
    pub place_id: Option<Uuid>,
    pub card_id: Option<Uuid>,
    pub note: Option<String>,
    pub for_whom: Option<ForWhom>,
    pub for_person_id: Option<Uuid>,
}

impl StatementEntryChoice {
    pub fn new(category_id: Option<Uuid>) -> Self {
        StatementEntryChoice {
            category_id,
            category_source: CategorySource::Imported,
            quality: None,
            place_id: None,
            card_id: None,
            note: None,
            for_whom: None,
            for_person_id: None,
        }
    }
}

/// The moment of a bank's local time in its zone; a line without a time is at noon.
pub fn occurred_at(moment: &StatementMoment, zone_id: &str) -> Instant {
    let zone = Zone::from_identifier(zone_id).unwrap_or_else(TravelDay::moscow_zone);
    let minute = moment.minute_of_day.unwrap_or(12 * 60);
    let days = super::statement_text::civil::day_number(DateOnly::new(moment.day.year, moment.day.month, 1))
        + moment.day.day
        - 1;
    let Some(date) = chrono::DateTime::from_timestamp(days * 86_400, 0) else { return Instant::EPOCH };
    let local = date.naive_utc() + chrono::Duration::minutes(minute);
    Instant::from_seconds(zone.utc_seconds(local))
}

/// An expense when money went out; money in is a refund when the wording says so, else income.
pub fn kind_of(operation: &ImportedOperation) -> TransactionKind {
    if operation.amount.is_negative() {
        return TransactionKind::Expense;
    }
    if operation.kind == StatementOperationKind::PurchaseRefund {
        TransactionKind::Refund
    } else {
        TransactionKind::Income
    }
}

fn recorded_zone(zone_id: &str) -> Option<String> {
    if zone_id == TravelDay::MOSCOW_ID { None } else { Some(zone_id.to_string()) }
}

/// The parts of one new operation from a statement line.
pub struct EntryRequest<'a> {
    pub operation: &'a ImportedOperation,
    pub account_id: Uuid,
    pub account_key: &'a str,
    pub import_id: Option<Uuid>,
    pub zone_id: &'a str,
    pub rubles: &'a StatementRubles,
    pub choice: &'a StatementEntryChoice,
    pub id: Uuid,
    pub now: Instant,
}

/// The operation a statement line becomes, with one part.
pub fn entry(request: EntryRequest<'_>) -> TransactionEntry {
    let EntryRequest { operation, account_id, account_key, import_id, zone_id, rubles, choice, id, now } = request;
    let kind = kind_of(operation);
    let magnitude = operation.amount.magnitude();
    let (account_currency, account_amount) = match (&operation.account_currency, operation.account_amount) {
        (Some(currency), Some(amount)) if *currency != operation.currency => {
            (Some(currency.clone()), Some(amount.magnitude()))
        }
        _ => (None, None),
    };
    let note = choice
        .note
        .clone()
        .or_else(|| operation.merchant.clone())
        .or_else(|| operation.counterparty.name.clone())
        .unwrap_or_else(|| operation.description.clone());
    let cashback = match operation.cashback_accrued {
        Some(accrued) if kind == TransactionKind::Expense && !accrued.is_zero() => Some(Money::new(
            accrued.magnitude(),
            operation.account_currency.clone().unwrap_or_else(|| operation.currency.clone()),
        )),
        _ => None,
    };
    let transaction = Transaction {
        id,
        kind,
        occurred_at: occurred_at(&operation.moment, zone_id),
        currency: operation.currency.clone(),
        amount_e4: magnitude,
        rate: rubles.rate,
        rate_date: rubles.rate_date,
        rate_source: rubles.source,
        rate_provisional: rubles.is_provisional,
        amount_rub_e4: rubles.amount,
        note: Some(note),
        place_id: choice.place_id,
        payment_method_id: Some(account_id),
        account_currency,
        account_amount_e4: account_amount,
        import_batch_id: import_id,
        created_at: now,
        updated_at: now,
        card_id: choice.card_id,
        cashback,
        time_zone_id: recorded_zone(zone_id),
        source: Some("statement".to_string()),
        bank_status: Some(operation.status.raw_value().to_string()),
        posted_on: operation.posted_on,
        dedup_key: Some(StatementDedupKey::of(account_key, operation).value),
        mcc: MerchantCode::normalized(operation.mcc.as_deref()),
        ..Transaction::default()
    };
    let part = TransactionPart {
        transaction_id: id,
        category_id: choice.category_id,
        category_source: choice.category_source,
        quality: if kind.has_quality() { choice.quality } else { None },
        quality_source: if kind.has_quality() && choice.quality.is_some() {
            Some(QualitySource::Category)
        } else {
            None
        },
        amount_e4: magnitude,
        amount_rub_e4: rubles.amount,
        for_whom: choice.for_whom.unwrap_or(ForWhom::Me),
        for_person_id: choice.for_person_id,
        ..TransactionPart::default()
    };
    TransactionEntry { transaction, parts: vec![part] }
}

/// The source the move from another application writes on its operations.
pub const MIGRATION_SOURCE: &str = "migration";

/// A hand-typed operation completed by its bank line: the bank's sum, rubles, rate, time (when the
/// line has one), status, posting day and key; everything the owner wrote stays.
pub fn merged(
    existing: &TransactionEntry,
    operation: &ImportedOperation,
    account_key: &str,
    zone_id: &str,
    rubles: &StatementRubles,
    now: Instant,
) -> TransactionEntry {
    let mut entry = existing.clone();
    let magnitude = operation.amount.magnitude();
    let transaction = &mut entry.transaction;
    transaction.amount_e4 = magnitude;
    transaction.amount_rub_e4 = rubles.amount;
    transaction.rate = rubles.rate;
    transaction.rate_date = rubles.rate_date;
    transaction.rate_source = rubles.source;
    transaction.rate_provisional = rubles.is_provisional;
    if operation.moment.minute_of_day.is_some() {
        transaction.occurred_at = occurred_at(&operation.moment, zone_id);
        transaction.time_zone_id = recorded_zone(zone_id);
    }
    transaction.bank_status = Some(operation.status.raw_value().to_string());
    transaction.posted_on = operation.posted_on;
    transaction.dedup_key = Some(StatementDedupKey::of(account_key, operation).value);
    transaction.updated_at = now;
    // An operation moved in from another app, once a bank line has completed it, is the bank's: it
    // is not offered to the next statement as a hand-typed one again.
    if transaction.source.as_deref() == Some(MIGRATION_SOURCE) {
        transaction.source = Some("statement".to_string());
    }
    if entry.parts.len() == 1 {
        entry.parts[0].amount_e4 = magnitude;
        entry.parts[0].amount_rub_e4 = rubles.amount;
    }
    entry
}

/// The external id of a transfer made of two statement lines: the same pair gives the same id.
pub fn transfer_external_id(
    outgoing: &ImportedOperation,
    from_account: Uuid,
    incoming: &ImportedOperation,
    to_account: Uuid,
    ordinal: i64,
) -> String {
    let out = StatementDedupKey::of(&from_account.uuid_string(), outgoing).value;
    let into = StatementDedupKey::of(&to_account.uuid_string(), incoming).value;
    format!("stmt:{}", fnv1a(&[out, into, ordinal.to_string()].join("|")))
}

/// The transfer two statement lines of own accounts make.
#[allow(clippy::too_many_arguments)]
pub fn transfer(
    outgoing: &ImportedOperation,
    from_account: Uuid,
    incoming: &ImportedOperation,
    to_account: Uuid,
    zone_id: &str,
    now: Instant,
    ordinal: i64,
    id: Uuid,
) -> Transfer {
    Transfer {
        id,
        occurred_at: occurred_at(&outgoing.moment, zone_id),
        from_account_id: from_account,
        from_currency: outgoing.currency.clone(),
        from_amount_e4: outgoing.amount.magnitude(),
        to_account_id: to_account,
        to_currency: incoming.currency.clone(),
        to_amount_e4: incoming.amount.magnitude(),
        created_at: now,
        updated_at: now,
        external_id: Some(transfer_external_id(outgoing, from_account, incoming, to_account, ordinal)),
        arrived_at: if incoming.moment.day > outgoing.moment.day {
            Some(occurred_at(&incoming.moment, zone_id))
        } else {
            None
        },
        time_zone_id: recorded_zone(zone_id),
        ..Transfer::default()
    }
}
