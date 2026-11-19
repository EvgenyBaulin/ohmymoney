//! Port of CoreAccountingTests/EntryStopChoicesTests.swift: what ↓ and ↑ walk while Enter's stop
//! for a category stands: nothing chosen first, then what the chips suggest, then the other
//! categories of the menu in its order, and last the categories of the app.
#![allow(non_snake_case)]

mod common;

use common::entry_fixture::*;
use core_accounting::entry_completeness::EntryCompleteness;
use core_kit::Uuid;
use core_kit::model::Category;

fn menu(ids: &[Uuid]) -> Vec<Category> {
    let tree = tree();
    ids.iter().filter_map(|id| tree.get(*id).cloned()).collect()
}

/// The menu as the picker lists it: Goals and Loans stand where the dictionary put them, among
/// the owner's own categories.
fn expense_menu() -> Vec<Category> {
    menu(&[goals(), cafe(), transport(), loans(), home(), unknown()])
}

fn choices(suggested: &[Uuid], menu: &[Category]) -> Vec<Option<Uuid>> {
    EntryCompleteness::stop_choices(suggested, menu, &tree())
}

#[test]
fn withoutSuggestionsTheMenuGoesInItsOrderAndTheAppLast() {
    assert_eq!(
        choices(&[], &expense_menu()),
        vec![None, Some(cafe()), Some(transport()), Some(home()), Some(goals()), Some(loans()), Some(unknown())]
    );
}

/// The chips come first, in their order; a category that is a chip is not walked again where the
/// menu has it, and a subcategory is a stop of its own.
#[test]
fn suggestionsComeFirstInTheirOrder() {
    assert_eq!(
        choices(&[home(), taxi()], &expense_menu()),
        vec![
            None,
            Some(home()),
            Some(taxi()),
            Some(cafe()),
            Some(transport()),
            Some(goals()),
            Some(loans()),
            Some(unknown())
        ]
    );
}

/// A chip that is a category of the app is a chip: it comes with the chips, not at the end.
#[test]
fn aSuggestedCategoryOfTheAppIsWalkedWithTheChips() {
    assert_eq!(
        choices(&[unknown()], &expense_menu()),
        vec![None, Some(unknown()), Some(cafe()), Some(transport()), Some(home()), Some(goals()), Some(loans())]
    );
}

#[test]
fn incomeKeepsItsOwnCategoriesOfTheApp() {
    let income = menu(&[surcharges(), salary()]);
    assert_eq!(choices(&[], &income), vec![None, Some(salary()), Some(surcharges())]);
}

#[test]
fn anEmptyMenuHasOnlyNothingChosen() {
    assert_eq!(choices(&[], &[]), vec![None]);
}
