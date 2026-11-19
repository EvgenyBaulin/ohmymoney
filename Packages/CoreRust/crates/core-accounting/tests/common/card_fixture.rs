//! The fixture of `CardToCreditCardTests.swift`, shared with `CardOwnBalanceTests.swift`: a debit
//! account with its cards, a second bank, the credit terms and a way to write operations.
#![allow(dead_code)]

use core_accounting::credit_cards::card_to_credit_card::{
    CardPastOperations, CreditCardConversion, CreditCardConversionIssue, CreditCardConversionPlan,
};
use core_kit::model::{
    CashbackRounding, CreditCardTerms, CreditGrace, PaymentCard, PaymentMethod, Transaction, TransactionKind,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Decimal, Instant, Uuid};

/// The ids of this fixture: `CC000000-0000-0000-0000-<number>`.
pub fn cid(number: u64) -> Uuid {
    Uuid::parse(&format!("CC000000-0000-0000-0000-{number:012}")).unwrap()
}

pub fn bank() -> Uuid {
    cid(90)
}
pub fn group() -> Uuid {
    cid(91)
}
pub fn debit() -> PaymentMethod {
    PaymentMethod {
        id: cid(1),
        name: "Т-Банк".into(),
        currency: Some(CurrencyCode::rub()),
        is_default: true,
        group_id: Some(group()),
        sort: 3,
        other_currencies: vec![CurrencyCode::usd()],
        bank_id: Some(bank()),
        cashback_rounding: CashbackRounding::standard(),
        cushion: true,
        main_card_id: Some(cid(11)),
        hidden: false,
        cashback_monthly_cap_e4: Some(AmountE4::whole(5_000)),
        cashback_choice_day: Some(25),
        piggy: true,
        ..Default::default()
    }
}
pub fn black() -> PaymentCard {
    PaymentCard {
        id: cid(11),
        account_id: cid(1),
        name: "Кредитная карта".into(),
        aliases: vec!["Платинум".into()],
        sort: 2,
        last4: Some("1234".into()),
        ..Default::default()
    }
}
pub fn plain() -> PaymentCard {
    PaymentCard { id: cid(12), account_id: cid(1), name: "Блэк".into(), ..Default::default() }
}
pub fn sber() -> PaymentMethod {
    PaymentMethod {
        id: cid(2),
        name: "Сбер".into(),
        currency: Some(CurrencyCode::rub()),
        bank_id: Some(cid(92)),
        ..Default::default()
    }
}
pub fn terms() -> CreditCardTerms {
    CreditCardTerms {
        limit_e4: AmountE4::whole(150_000),
        grace: CreditGrace::Statement { day: 5, pay_days: 25 },
        purchase_rate: Some("29.9".parse::<Decimal>().unwrap()),
        ..Default::default()
    }
}

#[derive(Default)]
pub struct PlanArgs {
    pub past: Option<CardPastOperations>,
    pub name: Option<&'static str>,
    pub accounts: Option<Vec<PaymentMethod>>,
    pub cards: Option<Vec<PaymentCard>>,
    pub terms: Option<CreditCardTerms>,
}

pub fn plan(args: PlanArgs) -> Result<CreditCardConversionPlan, CreditCardConversionIssue> {
    CreditCardConversion::plan(
        cid(11),
        args.terms.unwrap_or_else(terms),
        args.past.unwrap_or(CardPastOperations::All),
        args.name,
        &args.cards.unwrap_or_else(|| vec![black(), plain()]),
        &args.accounts.unwrap_or_else(|| vec![debit(), sber()]),
        cid(5),
        cid(15),
    )
}

pub fn failure(args: PlanArgs) -> Option<CreditCardConversionIssue> {
    plan(args).err()
}

/// The moment of an ISO text such as `2026-02-28T20:30:00Z`.
pub fn instant(iso: &str) -> Instant {
    let seconds: i64 = iso[11..13].parse::<i64>().unwrap() * 3600
        + iso[14..16].parse::<i64>().unwrap() * 60
        + iso[17..19].parse::<i64>().unwrap();
    CalendarContext::utc().start_of_day(DateOnly::from_iso(&iso[..10]).unwrap()).adding_seconds(seconds)
}

pub fn operation(
    number: u64,
    at: &str,
    zone: Option<&str>,
    card: Option<Uuid>,
    external_id: Option<String>,
) -> Transaction {
    Transaction {
        id: cid(100 + number),
        payment_method_id: Some(cid(1)),
        external_id,
        card_id: card,
        time_zone_id: zone.map(String::from),
        ..Transaction::new(TransactionKind::Expense, instant(at), CurrencyCode::rub(), AmountE4::whole(100))
    }
}
