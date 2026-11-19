//! Port of CoreAccountingTests/CashbackPointsTests.swift: cashback paid as points.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::cards::cashback_account::{CashbackPoints, CashbackPointsIssue};
use core_kit::Uuid;
use core_kit::model::PaymentMethod;

fn t_bank() -> Uuid {
    id(1)
}
fn points() -> Uuid {
    id(2)
}
fn alfa() -> Uuid {
    id(3)
}

fn accounts_with(t_bank_points: Option<Uuid>, alfa_points: Option<Uuid>, points_archived: bool) -> Vec<PaymentMethod> {
    vec![
        PaymentMethod {
            id: t_bank(),
            name: "T-Bank".into(),
            cashback_points_account_id: t_bank_points,
            ..Default::default()
        },
        PaymentMethod { id: points(), name: "Bonus".into(), archived: points_archived, ..Default::default() },
        PaymentMethod {
            id: alfa(),
            name: "Alfa".into(),
            cashback_points_account_id: alfa_points,
            ..Default::default()
        },
    ]
}

fn accounts() -> Vec<PaymentMethod> {
    accounts_with(None, None, false)
}

#[test]
fn anAccountThatNamesNoneHasNothingToCheck() {
    assert!(CashbackPoints::issues(t_bank(), None, &accounts()).is_empty());
}

#[test]
fn aLiveOtherAccountIsFine() {
    assert!(CashbackPoints::issues(t_bank(), Some(points()), &accounts()).is_empty());
}

#[test]
fn anAccountCannotBeItsOwnPointsAccount() {
    assert_eq!(CashbackPoints::issues(t_bank(), Some(t_bank()), &accounts()), vec![CashbackPointsIssue::IsItself]);
}

#[test]
fn anAccountThatIsNotThereOrIsArchived() {
    assert_eq!(CashbackPoints::issues(t_bank(), Some(id(99)), &accounts()), vec![CashbackPointsIssue::NotFound]);
    assert_eq!(
        CashbackPoints::issues(t_bank(), Some(points()), &accounts_with(None, None, true)),
        vec![CashbackPointsIssue::Archived]
    );
}

#[test]
fn aPointsAccountNamedOnceBelongsToThatAccount() {
    assert_eq!(
        CashbackPoints::owners(&accounts_with(Some(points()), None, false)),
        HashMap::from([(points(), t_bank())])
    );
}

#[test]
fn aPointsAccountNamedTwiceBelongsToNobody() {
    assert!(CashbackPoints::owners(&accounts_with(Some(points()), Some(points()), false)).is_empty());
    assert!(CashbackPoints::owners(&accounts()).is_empty());
}

#[test]
fn theChoicesAreTheLiveOthers() {
    let all = accounts_with(None, None, true);
    assert_eq!(CashbackPoints::choices(t_bank(), &all).iter().map(|a| a.id).collect::<Vec<_>>(), vec![alfa()]);
    assert_eq!(
        CashbackPoints::choices(t_bank(), &accounts()).iter().map(|a| a.id).collect::<Vec<_>>(),
        vec![points(), alfa()]
    );
}
