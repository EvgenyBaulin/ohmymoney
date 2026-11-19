//! Port of Settings19Tests.swift.
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::{dec, whole};
use core_kit::model::{
    AllocationSettings, Debt, DebtDirection, DebtOrigin, DebtSettings, DebtSteps, DebtType, MonthRestTarget,
    NPDOverrides, NPDReference, SelfEmploymentSettings,
};
use core_kit::{AmountE4, DateOnly, Decimal, MonthKey, Uuid};

fn stored(values: BTreeMap<String, Option<String>>) -> BTreeMap<String, String> {
    values.into_iter().filter_map(|(k, v)| v.map(|v| (k, v))).collect()
}

fn pairs(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[test]
fn nothingWrittenIsTheDefault() {
    let empty = BTreeMap::new();
    assert_eq!(SelfEmploymentSettings::from_stored_values(&empty), SelfEmploymentSettings::standard());
    assert_eq!(AllocationSettings::from_stored_values(&empty), AllocationSettings::standard());
    assert_eq!(DebtSettings::from_stored_values(&empty), DebtSettings::standard());
    assert_eq!(SelfEmploymentSettings::standard().reference(), NPDReference::law());
    assert!(stored(SelfEmploymentSettings::standard().stored_values()).is_empty());
    assert!(stored(AllocationSettings::standard().stored_values()).is_empty());
    assert!(stored(DebtSettings::standard().stored_values()).is_empty());
}

#[test]
fn theLawAsTheAppKnowsIt() {
    let law = NPDReference::law();
    assert!(law.individuals_rate == Decimal::from(4) && law.organizations_rate == Decimal::from(6));
    assert!(law.individuals_cut == Decimal::from(1) && law.organizations_cut == Decimal::from(2));
    assert_eq!(law.deduction_total_e4, whole(10_000));
    assert_eq!(law.year_limit_e4, whole(2_400_000));
    assert!(law.due_day == 28 && law.remind_days_before == 3);
    assert_eq!(law.minimum_tax_e4, whole(100));
}

#[test]
fn selfEmploymentReadsBackWhatIsWritten() {
    let settings = SelfEmploymentSettings {
        enabled: true,
        offered: true,
        deduction_left_e4: Some(AmountE4::new(73_451_234)),
        deduction_left_on: Some(DateOnly::new(2026, 10, 12)),
        tax_account_id: Some(Uuid::new_v4()),
        tax_category_id: Some(Uuid::new_v4()),
        return_category_id: Some(Uuid::new_v4()),
        overrides: NPDOverrides {
            individuals_rate: Some(dec("3.5")),
            due_day: Some(25),
            minimum_tax_e4: Some(whole(50)),
            ..NPDOverrides::none()
        },
    };
    let back = SelfEmploymentSettings::from_stored_values(&stored(settings.stored_values()));
    assert_eq!(back, settings);
    assert_eq!(back.reference().individuals_rate, dec("3.5"));
    assert_eq!(back.reference().organizations_rate, Decimal::from(6));
    assert_eq!(back.reference().due_day, 25);
    let keys: BTreeSet<String> = settings.stored_values().into_keys().collect();
    let expected: BTreeSet<String> = SelfEmploymentSettings::STORAGE_KEYS.iter().map(|k| k.to_string()).collect();
    assert_eq!(keys, expected);
}

#[test]
fn aDamagedValueKeepsTheDefault() {
    let settings = SelfEmploymentSettings::from_stored_values(&pairs(&[
        (SelfEmploymentSettings::ENABLED_KEY, "maybe"),
        (SelfEmploymentSettings::DEDUCTION_LEFT_KEY, "-5"),
        (SelfEmploymentSettings::DEDUCTION_LEFT_ON_KEY, "2026-02-30"),
        (SelfEmploymentSettings::TAX_ACCOUNT_KEY, "not an id"),
        (SelfEmploymentSettings::INDIVIDUALS_RATE_KEY, "150"),
        (SelfEmploymentSettings::DUE_DAY_KEY, "40"),
    ]));
    assert_eq!(settings, SelfEmploymentSettings::standard());
    let debts = DebtSettings::from_stored_values(&pairs(&[
        (DebtSettings::LADDER_EXTRA_KEY, "lots"),
        (DebtSettings::NUDGE_TEMPLATE_KEY, "  \n"),
        (DebtSettings::LADDER_ACCOUNTS_OUT_KEY, "x, 00000000-0000-0000-0000-000000000000"),
    ]));
    assert!(debts.ladder_extra_e4.is_none() && debts.nudge_template.is_none());
    assert_eq!(debts.ladder_accounts_out, vec![Uuid::parse("00000000-0000-0000-0000-000000000000").unwrap()]);
    let allocation = AllocationSettings::from_stored_values(&pairs(&[
        (AllocationSettings::MONTH_REST_TARGET_KEY, "goal:nothing"),
        (AllocationSettings::MONTH_REST_DONE_KEY, "2026-10-01"),
    ]));
    assert_eq!(allocation, AllocationSettings::standard());
}

#[test]
fn theAllocationAndTheDebtsReadBackWhatIsWritten() {
    let goal = Uuid::new_v4();
    let allocation = AllocationSettings {
        earnings_category_id: Some(Uuid::new_v4()),
        cushion_account_id: Some(Uuid::new_v4()),
        month_rest_target: Some(MonthRestTarget::Goal(goal)),
        month_rest_done: Some(MonthKey { year: 2026, month: 9 }),
        declined: vec![Uuid::new_v4(), Uuid::new_v4()],
    };
    assert_eq!(AllocationSettings::from_stored_values(&stored(allocation.stored_values())), allocation);
    assert_eq!(
        allocation.stored_values().get(AllocationSettings::MONTH_REST_TARGET_KEY),
        Some(&Some(format!("goal:{}", goal.uuid_string())))
    );
    assert_eq!(MonthRestTarget::from_stored_value("cushion"), Some(MonthRestTarget::Cushion));
    let debts = DebtSettings {
        ladder_extra_e4: Some(whole(15_000)),
        ladder_accounts_out: vec![Uuid::new_v4()],
        nudge_template: Some("{имя}, верни {сумма}".into()),
        credit_interest_category_id: Some(Uuid::new_v4()),
    };
    assert_eq!(DebtSettings::from_stored_values(&stored(debts.stored_values())), debts);
    assert_eq!(debts.stored_values().get(DebtSettings::LADDER_EXTRA_KEY), Some(&Some("15000".to_string())));
}

#[test]
fn stepsGiveADebtDues() {
    let old = Debt::new(DebtDirection::IOwe, DebtType::Loan, "Old");
    assert!(!old.has_dues());
    assert!(!old.is_instalment_plan() && old.prepay_any_day && !old.pledge && !old.terms_reviewed);
    let mut plan =
        Debt { origin: DebtOrigin::Purchase, ..Debt::new(DebtDirection::IOwe, DebtType::Installment, "Phone") };
    plan.parts = Some(4);
    plan.steps = Some(DebtSteps { every_days: 14, first_due: DateOnly::new(2026, 10, 12) });
    assert!(plan.is_instalment_plan() && plan.has_dues());
}
