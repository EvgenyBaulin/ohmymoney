//! Port of CoreKitTests/InterestMathTests.swift — «Interest accrues day by day and rounds once».
//! (`LoanAndDepositTermsTests` of the same file is in `loan_and_deposit_terms_tests.rs`.)
#![allow(non_snake_case)]

mod common;
use common::*;
use core_kit::kit::interest_math::InterestMath;
use core_kit::{AmountE4, DateOnly, Decimal};

fn iso(text: &str) -> DateOnly {
    DateOnly::from_iso(text).unwrap()
}

fn shifted(day: DateOnly, days: i64) -> DateOnly {
    InterestMath::civil(InterestMath::serial(day) + days)
}

fn d(value: i64) -> Decimal {
    Decimal::from(value)
}

#[test]
fn aLeapYearHasThreeHundredSixtySixDays() {
    assert_eq!(InterestMath::day_rate(d(10), iso("2024-02-29")), d(10) / d(100) / d(366));
    assert_eq!(InterestMath::day_rate(d(10), iso("2025-03-01")), d(10) / d(100) / d(365));
    let held = [(iso("2023-12-31"), whole(100_000))];
    let leap = InterestMath::accrue(&held, d(10), iso("2023-12-31"), iso("2024-12-31"));
    assert_eq!(InterestMath::cents(leap), whole(10_000));
    let plain = InterestMath::accrue(&held, d(10), iso("2024-12-31"), iso("2025-12-31"));
    assert_eq!(InterestMath::cents(plain), whole(10_000));
    let across = InterestMath::accrue(&held, d(10), iso("2024-12-30"), iso("2025-01-02"));
    assert_eq!(InterestMath::cents(across), raw(821_200));
}

#[test]
fn moneyEarnsFromTheNextDay() {
    let steps = [(iso("2026-09-10"), whole(365_000)), (iso("2026-09-11"), AmountE4::ZERO)];
    let earned =
        |through: &str| InterestMath::cents(InterestMath::accrue(&steps, d(10), iso("2026-09-09"), iso(through)));
    assert_eq!(earned("2026-09-10"), AmountE4::ZERO);
    assert_eq!(earned("2026-09-11"), whole(100));
    assert_eq!(earned("2026-09-15"), whole(100));
    assert_eq!(InterestMath::accrue(&steps, d(10), iso("2026-09-12"), iso("2026-09-12")), Decimal::ZERO);
    assert_eq!(InterestMath::accrue(&[], d(10), iso("2026-01-01"), iso("2026-12-31")), Decimal::ZERO);
}

#[test]
fn stretchesAddUp() {
    let mut generator = Dice::new(0x1_7E57);
    for _ in 0..200 {
        let start = shifted(iso("2023-06-01"), (generator.next_u64() % 400) as i64);
        let mut steps: Vec<(DateOnly, AmountE4)> = Vec::new();
        for _ in 0..(generator.next_u64() % 6) {
            let from = shifted(start, (generator.next_u64() % 800) as i64);
            steps.push((from, raw((generator.next_u64() % 5_000_000_000) as i64)));
        }
        let percent = d((generator.next_u64() % 2_500) as i64) / d(100);
        let middle = shifted(start, (generator.next_u64() % 500) as i64);
        let end = shifted(middle, (generator.next_u64() % 500) as i64);
        let all = InterestMath::accrue(&steps, percent, start, end);
        let first = InterestMath::accrue(&steps, percent, start, middle);
        let second = InterestMath::accrue(&steps, percent, middle, end);
        let gap = all - first - second;
        assert!(gap.abs() < Decimal::new(1, 12), "{gap}");
        assert_eq!(InterestMath::cents(all), InterestMath::cents(first + second));
    }
}

#[test]
fn theStretchesAreTheDays() {
    let steps =
        [(iso("2024-02-20"), whole(50_000)), (iso("2024-03-05"), whole(80_000)), (iso("2024-12-30"), whole(10_000))];
    let mut by_day = Decimal::ZERO;
    let mut current = iso("2024-02-01");
    while current < iso("2025-01-10") {
        let earns_on = steps.iter().rev().find(|(from, _)| *from <= current).map(|s| s.1).unwrap_or(AmountE4::ZERO);
        current = shifted(current, 1);
        by_day += earns_on.decimal() * InterestMath::day_rate(d(16), current);
    }
    let stretches = InterestMath::accrue(&steps, d(16), iso("2024-02-01"), iso("2025-01-10"));
    assert_eq!(InterestMath::cents(stretches), InterestMath::cents(by_day));
}

#[test]
fn anAnnuityIsTheBanksPayment() {
    assert_eq!(InterestMath::annuity(whole(1_000_000), d(12), 12), raw(888_487_900));
    assert_eq!(InterestMath::annuity(whole(100_000), d(10), 12), raw(87_915_900));
    assert_eq!(InterestMath::annuity(whole(500_000), dec("15.5"), 60), raw(120_266_000));
}

#[test]
fn withoutInterestThePaymentIsAShare() {
    assert_eq!(InterestMath::annuity(whole(100_000), d(0), 3), raw(333_333_300));
    assert_eq!(InterestMath::annuity(whole(1_200), d(0), 12), whole(100));
    assert_eq!(InterestMath::annuity(AmountE4::ZERO, d(10), 12), AmountE4::ZERO);
    assert_eq!(InterestMath::annuity(whole(1_000), d(10), 0), AmountE4::ZERO);
}

#[test]
fn centsRoundHalfAwayFromZero() {
    assert_eq!(InterestMath::cents(dec("1.005")), raw(10_100));
    assert_eq!(InterestMath::cents(dec("1.004999")), raw(10_000));
    assert_eq!(InterestMath::cents(dec("-1.005")), raw(-10_100));
}

// The rest of the suite: the grace payment and the dues of a debt.

use core_kit::model::{Debt, DebtDirection, DebtGrace, DebtType, GracePayment};

#[test]
fn aGracePaymentRoundTripsItsWord() {
    for payment in [GracePayment::Interest, GracePayment::Programme, GracePayment::Fixed(AmountE4::whole(1_500))] {
        assert_eq!(GracePayment::from_stored(Some(payment.stored_kind()), payment.fixed_amount()), Some(payment));
    }
    assert_eq!(GracePayment::from_stored(Some("fixed"), None), None);
    assert_eq!(GracePayment::from_stored(Some("fixed"), Some(AmountE4::ZERO)), None);
    assert_eq!(GracePayment::from_stored(Some("holiday"), None), None);
    assert_eq!(GracePayment::from_stored(None, None), None);
}

#[test]
fn theProgrammeAsksAShareByYear() {
    assert_eq!(GracePayment::Programme.interest_share(1), Some(Decimal::from(4) / Decimal::from(10)));
    assert_eq!(GracePayment::Programme.interest_share(2), Some(Decimal::from(6) / Decimal::from(10)));
    assert_eq!(GracePayment::Programme.interest_share(3), Some(Decimal::ONE));
    assert_eq!(GracePayment::Programme.interest_share(7), Some(Decimal::ONE));
    assert_eq!(GracePayment::Interest.interest_share(1), Some(Decimal::ONE));
    assert_eq!(GracePayment::Fixed(AmountE4::whole(1)).interest_share(1), None);
}

#[test]
fn aDebtHasDuesWithADayAndASum() {
    let grace = DebtGrace { main_from: iso("2029-03-01"), payment: GracePayment::Interest };
    let loan = || Debt::new(DebtDirection::IOwe, DebtType::Loan, "L");
    assert!(Debt { monthly_payment_e4: Some(AmountE4::whole(1)), payment_day: Some(5), ..loan() }.has_dues());
    assert!(!Debt { monthly_payment_e4: Some(AmountE4::whole(1)), ..loan() }.has_dues());
    assert!(!Debt { monthly_payment_e4: Some(AmountE4::ZERO), payment_day: Some(5), ..loan() }.has_dues());
    assert!(!Debt { payment_day: Some(5), ..loan() }.has_dues());
    assert!(Debt { payment_day: Some(5), grace: Some(grace), ..loan() }.has_dues());
    assert!(Debt { payment_day: Some(5), repay_months: Some(60), ..loan() }.has_dues());
}
