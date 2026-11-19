//! Port of CoreAccountingTests/BorrowedCardRulesTests.swift: someone else's card, its rules.
//! Synthetic data only.
#![allow(non_snake_case)]

use std::collections::HashSet;

use core_accounting::accounts::borrowed_card_rules::{
    BorrowedCardIssue, BorrowedCardRules, BorrowedIncomeCategoryChoice as Choice, BorrowedTransferPurpose,
};
use core_accounting::transfer_rules::{TransferIssue, TransferRules};
use core_kit::model::{
    BorrowedCardTerms, Category, CategoryKind, CreditCardTerms, CreditGrace, Debt, DebtDirection, DebtType,
    DepositTerms, InterestPeriod, PaymentMethod, TransactionKind, Transfer,
};
use core_kit::{AmountE4, CurrencyCode, Decimal, Instant, Uuid};

fn id(number: u64) -> Uuid {
    Uuid::parse(&format!("B0000000-0000-0000-0000-{number:012}")).unwrap()
}

fn own() -> PaymentMethod {
    PaymentMethod {
        id: id(1),
        name: "Моя".into(),
        currency: Some(CurrencyCode::rub()),
        is_default: true,
        ..Default::default()
    }
}

fn papa() -> PaymentMethod {
    PaymentMethod {
        id: id(2),
        name: "Карта папы".into(),
        currency: Some(CurrencyCode::rub()),
        borrowed: Some(BorrowedCardTerms { person_id: Some(id(90)), ..Default::default() }),
        ..Default::default()
    }
}

fn transfer(from: Uuid, to: Uuid, whole: i64) -> Transfer {
    Transfer {
        id: id(70),
        occurred_at: Instant::from_seconds(1_790_000_000),
        from_account_id: from,
        from_currency: CurrencyCode::rub(),
        from_amount_e4: AmountE4::whole(whole),
        to_account_id: to,
        to_currency: CurrencyCode::rub(),
        to_amount_e4: AmountE4::whole(whole),
        note: Some("на обед".into()),
        ..Default::default()
    }
}

fn category(number: u64, kind: CategoryKind, name: &str, archived: bool, parent: Option<Uuid>) -> Category {
    Category { id: id(number), parent_id: parent, kind, name: name.into(), archived, ..Default::default() }
}

#[test]
fn theTermsMakeTheAccountSomeoneElsesAndTakeItsBalanceAway() {
    assert!(papa().is_borrowed());
    assert!(!papa().has_balance());
    assert!(!own().is_borrowed());
    assert!(own().has_balance());
}

#[test]
fn onlyAnAccountWhoseMoneyNeedNotBeTheOwnersMayBeSomeoneElses() {
    assert_eq!(BorrowedCardRules::issue(&papa()), None);
    assert_eq!(BorrowedCardRules::issue(&own()), None, "the owner's own account is no question");
    assert_eq!(BorrowedCardRules::issue(&PaymentMethod { is_default: true, ..papa() }), Some(BorrowedCardIssue::Main));
    let credit = PaymentMethod {
        credit: Some(CreditCardTerms {
            limit_e4: AmountE4::whole(50_000),
            grace: CreditGrace::FromPurchase { days: 55 },
            ..Default::default()
        }),
        ..papa()
    };
    assert_eq!(BorrowedCardRules::issue(&credit), Some(BorrowedCardIssue::CreditCard));
    let deposit = PaymentMethod {
        interest: Some(DepositTerms { rate: Decimal::from(10), period: InterestPeriod::Monthly, ..Default::default() }),
        ..papa()
    };
    assert_eq!(BorrowedCardRules::issue(&deposit), Some(BorrowedCardIssue::Deposit));
    assert_eq!(BorrowedCardRules::issue(&PaymentMethod { cushion: true, ..papa() }), Some(BorrowedCardIssue::Cushion));
}

#[test]
fn moneyOfTheOwnersMayGoOntoSomeoneElsesCardButNotFromOneCardToAnother() {
    let accounts = vec![own(), papa()];
    let validate = |t: &Transfer, accounts: &[PaymentMethod]| TransferRules::validate(t, accounts, &HashSet::new());
    assert_eq!(
        validate(&transfer(own().id, papa().id, 5_000), &accounts),
        None,
        "an advance, a gift or a repayment: the form asks which"
    );
    let mama = PaymentMethod { id: id(3), name: "Карта мамы".into(), ..papa() };
    let mut with_mama = accounts.clone();
    with_mama.push(mama.clone());
    assert_eq!(validate(&transfer(papa().id, mama.id, 5_000), &with_mama), Some(TransferIssue::ToBorrowed));
    assert_eq!(
        validate(&transfer(papa().id, own().id, 5_000), &accounts),
        None,
        "money from the card is allowed: the form writes it as income"
    );
    assert!(BorrowedCardRules::is_income(Some(papa().id), &accounts));
    assert!(!BorrowedCardRules::is_income(Some(own().id), &accounts));
    assert!(!BorrowedCardRules::is_income(None, &accounts));
}

#[test]
fn moneyFromTheCardIsIncomeOnTheAccountItArrivedAt() {
    let category = id(50);
    let draft = BorrowedCardRules::income_draft(&transfer(papa().id, own().id, 5_000), category);
    assert_eq!(draft.kind, TransactionKind::Income);
    assert_eq!(draft.payment_method_id, Some(own().id));
    assert_eq!(draft.amount, AmountE4::whole(5_000));
    assert_eq!(draft.currency, CurrencyCode::rub());
    assert_eq!(draft.note.as_deref(), Some("на обед"));
    assert_eq!(draft.parts.len(), 1);
    assert_eq!(draft.parts[0].category_id, Some(category));
    assert_eq!(draft.parts[0].amount, AmountE4::whole(5_000));
    assert_eq!(draft.parts[0].quality, None, "an income has no rating");
}

#[test]
fn theCategoryTheCardNamesComesFirst() {
    let chosen = category(51, CategoryKind::Income, "От партнёра", false, None);
    let family = category(52, CategoryKind::Income, "Помощь семьи", false, None);
    let mut card = papa();
    card.borrowed.as_mut().unwrap().income_category_id = Some(chosen.id);
    assert_eq!(BorrowedCardRules::income_category(&card, &[family, chosen.clone()]), Choice::Existing(chosen.id));
}

#[test]
fn withoutAChoiceTheDefaultIsFoundByNameAmongIncomeOnly() {
    // The starter set's «Помощь родным» is spending, and its English name is "Family help".
    let spending = category(53, CategoryKind::Expense, "Family help", false, None);
    let family = category(54, CategoryKind::Income, " помощь СЕМЬИ ", false, None);
    assert_eq!(
        BorrowedCardRules::income_category(&papa(), &[spending.clone(), family.clone()]),
        Choice::Existing(family.id)
    );
    assert_eq!(
        BorrowedCardRules::income_category(&papa(), std::slice::from_ref(&spending)),
        Choice::Create(BorrowedCardRules::DEFAULT_INCOME_NAME_KEY.to_string())
    );
    let english = category(55, CategoryKind::Income, "Family help", false, None);
    assert_eq!(BorrowedCardRules::income_category(&papa(), &[spending, english.clone()]), Choice::Existing(english.id));
}

#[test]
fn aChosenCategoryThatIsNoIncomeOrIsGoneFallsBackToTheDefault() {
    let spending = category(56, CategoryKind::Expense, "Кафе", false, None);
    let family = category(57, CategoryKind::Income, "Помощь семьи", false, None);
    let mut card = papa();
    card.borrowed.as_mut().unwrap().income_category_id = Some(spending.id);
    assert_eq!(BorrowedCardRules::income_category(&card, &[spending, family.clone()]), Choice::Existing(family.id));
    card.borrowed.as_mut().unwrap().income_category_id = Some(id(99));
    assert_eq!(BorrowedCardRules::income_category(&card, std::slice::from_ref(&family)), Choice::Existing(family.id));
}

#[test]
fn anArchivedCategoryComesBackRatherThanASecondIsMade() {
    let parent = category(58, CategoryKind::Income, "Семья", true, None);
    let chosen = category(59, CategoryKind::Income, "От папы", false, Some(parent.id));
    let mut card = papa();
    card.borrowed.as_mut().unwrap().income_category_id = Some(chosen.id);
    assert_eq!(
        BorrowedCardRules::income_category(&card, &[parent.clone(), chosen.clone()]),
        Choice::Revive(chosen.id, Some(parent.id))
    );
    let archived_family = category(60, CategoryKind::Income, "Помощь семьи", true, None);
    assert_eq!(
        BorrowedCardRules::income_category(&papa(), std::slice::from_ref(&archived_family)),
        Choice::Revive(archived_family.id, None)
    );
}

#[test]
fn aGiftGoesToACategoryOfGiftsOfTheOwnersSpending() {
    let income = category(61, CategoryKind::Income, "Подарки", false, None);
    assert_eq!(
        BorrowedCardRules::gift_category(std::slice::from_ref(&income)),
        Choice::Create(BorrowedCardRules::GIFT_NAME_KEY.to_string()),
        "an income category of the same name is no category of spending"
    );
    let live = category(62, CategoryKind::Expense, " gifts ", false, None);
    assert_eq!(BorrowedCardRules::gift_category(&[income, live.clone()]), Choice::Existing(live.id));
    let archived = category(63, CategoryKind::Expense, "Подарки", true, None);
    assert_eq!(BorrowedCardRules::gift_category(std::slice::from_ref(&archived)), Choice::Revive(archived.id, None));
    let draft = BorrowedCardRules::gift_draft(&transfer(own().id, papa().id, 700), live.id);
    assert_eq!(draft.kind, TransactionKind::Expense);
    assert_eq!(draft.payment_method_id, Some(own().id));
    assert_eq!(draft.amount, AmountE4::whole(700));
    assert_eq!(draft.parts[0].category_id, Some(live.id));
    assert_eq!(draft.note.as_deref(), Some("на обед"));
}

#[test]
fn aRepaymentPaysTheOpenDebtToThePersonWhoseCardItIs() {
    let debt = |number: u64,
                direction: DebtDirection,
                person: Option<Uuid>,
                name: &str,
                currency: CurrencyCode,
                closed: bool| Debt {
        id: id(number),
        direction,
        type_: DebtType::Loan,
        name: name.into(),
        person_id: person,
        currency,
        closed,
        ..Default::default()
    };
    let person = id(90);
    let rub = CurrencyCode::rub;
    let debts = vec![
        debt(80, DebtDirection::OwedToMe, Some(person), "Долг", rub(), false),
        debt(81, DebtDirection::IOwe, Some(id(91)), "Долг", rub(), false),
        debt(82, DebtDirection::IOwe, Some(person), "Долг", rub(), true),
        debt(83, DebtDirection::IOwe, Some(person), "Долг", CurrencyCode::usd(), false),
        debt(84, DebtDirection::IOwe, Some(person), "Б", rub(), false),
        debt(85, DebtDirection::IOwe, Some(person), "А", rub(), false),
    ];
    assert_eq!(BorrowedCardRules::debt_to_repay(&papa(), &rub(), &debts).map(|d| d.id), Some(id(85)));
    assert_eq!(BorrowedCardRules::debt_to_repay(&papa(), &CurrencyCode::usd(), &debts).map(|d| d.id), Some(id(83)));
    assert!(BorrowedCardRules::debt_to_repay(&papa(), &CurrencyCode::eur(), &debts).is_none());
    let mut unsaid = papa();
    unsaid.borrowed.as_mut().unwrap().person_id = None;
    assert!(BorrowedCardRules::debt_to_repay(&unsaid, &rub(), &debts).is_none());
    assert_eq!(
        BorrowedTransferPurpose::ALL.to_vec(),
        vec![BorrowedTransferPurpose::Advance, BorrowedTransferPurpose::Gift, BorrowedTransferPurpose::DebtRepayment]
    );
}
