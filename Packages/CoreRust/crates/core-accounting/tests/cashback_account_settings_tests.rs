//! Port of CoreAccountingTests/CashbackAccountSettingsTests.swift: the cashback settings of an
//! account, as the sheet holds them.
#![allow(non_snake_case)]

use core_accounting::cards::cashback_account::CashbackAccountSettings;
use core_kit::model::{CashbackPayout, CashbackRounding, Direction, PaymentMethod, PaymentMethodKind, Precision};
use core_kit::{CurrencyCode, Uuid};

fn named(name: &str) -> PaymentMethod {
    PaymentMethod { name: name.into(), ..Default::default() }
}

#[test]
fn anAccountStartsWithTheDefaults() {
    let settings = CashbackAccountSettings::of(&named("Sber"));
    assert_eq!(settings, CashbackAccountSettings::default());
    assert_eq!(settings.rounding, CashbackRounding::standard());
    assert!(settings.payout.is_none() && settings.points_account_id.is_none());
}

#[test]
fn theSettingsAreReadFromTheAccount() {
    let points = Uuid::new_v4();
    let account = PaymentMethod {
        cashback_rounding: CashbackRounding { precision: Precision::Cents, direction: Direction::Up },
        cashback_payout: CashbackPayout::later(10),
        cashback_points_account_id: Some(points),
        ..named("Black")
    };
    let settings = CashbackAccountSettings::of(&account);
    assert_eq!(settings.rounding, account.cashback_rounding);
    assert_eq!(settings.payout, CashbackPayout::later(10));
    assert_eq!(settings.points_account_id, Some(points));
    assert!(!settings.differs(&account));
}

#[test]
fn theyAreAppliedToAnAccountAndNothingElseChanges() {
    let account = PaymentMethod {
        kind: PaymentMethodKind::Account,
        currency: Some(CurrencyCode::usd()),
        aliases: vec!["blk".into()],
        is_default: true,
        sort: 3,
        other_currencies: vec![CurrencyCode::rub()],
        bank_id: Some(Uuid::new_v4()),
        ..named("Black")
    };
    let mut settings = CashbackAccountSettings::of(&account);
    settings.rounding.direction = Direction::Down;
    settings.payout = Some(CashbackPayout::IMMEDIATELY);
    assert!(settings.differs(&account));
    let applied = settings.applied(&account);
    assert_eq!(applied.cashback_rounding.direction, Direction::Down);
    assert_eq!(applied.cashback_payout, Some(CashbackPayout::IMMEDIATELY));
    let mut restored = applied.clone();
    restored.cashback_rounding = account.cashback_rounding.clone();
    restored.cashback_payout = account.cashback_payout.clone();
    assert_eq!(restored, account, "only the cashback fields differ");
    assert!(!settings.differs(&applied));
}
