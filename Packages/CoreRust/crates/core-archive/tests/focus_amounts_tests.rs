//! A Focus filter switches «Скрыть суммы» only: on with the Focus, back off with its end —
//! unless the owner had hidden the amounts before it began.
#![allow(non_snake_case)]

use core_archive::privacy::FocusAmounts;

#[test]
fn theFocusHidesAndItsEndShows() {
    let mut focus = FocusAmounts::default();
    assert!(focus.apply(true, false));
    assert!(focus.focus_hid);
    assert!(!focus.apply(false, true));
    assert!(!focus.focus_hid);
}

/// Hidden by hand before the Focus: they stay hidden when it ends.
#[test]
fn amountsHiddenByHandStayHidden() {
    let mut focus = FocusAmounts::default();
    assert!(focus.apply(true, true));
    assert!(!focus.focus_hid);
    assert!(focus.apply(false, true));
}

/// A Focus that does not ask to hide changes nothing.
#[test]
fn aFocusThatDoesNotAskChangesNothing() {
    let mut focus = FocusAmounts::default();
    assert!(!focus.apply(false, false));
    assert!(focus.apply(false, true));
}

/// Shown by hand during the Focus: its end does not hide them again or touch them.
#[test]
fn theOwnerTakesTheSwitchBack() {
    let mut focus = FocusAmounts::default();
    focus.apply(true, false);
    focus.owner_changed();
    assert!(!focus.apply(false, false));
}

#[test]
fn theStateTravelsAsJSON() {
    let mut focus = FocusAmounts::default();
    focus.apply(true, false);
    let data = serde_json::to_string(&focus).unwrap();
    assert_eq!(data, r#"{"focusHid":true}"#);
    assert_eq!(serde_json::from_str::<FocusAmounts>(&data).unwrap(), focus);
}
