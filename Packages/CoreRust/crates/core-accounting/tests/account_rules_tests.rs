//! Port of CoreAccountingTests/AccountRulesTests.swift: rules of the accounts.
#![allow(non_snake_case)]

mod common;

use std::collections::HashMap;

use common::*;
use core_accounting::accounts::account_balances::AccountBalances;
use core_accounting::accounts::account_rules::{AccountGroupIssue, AccountIssue, AccountRules, LegEdit, LegOutcome};
use core_kit::kit::day_rates::{DayRate, DayRates};
use core_kit::model::{
    AccountGroup, BalanceKey, PaymentMethod, PaymentMethodKind, RateSource, ReconciledBalance, Reconciliation,
    ReconciliationKind, Transaction, TransactionDraft, TransactionEntry, TransactionKind, TransactionPart,
};
use core_kit::{AmountE4, CalendarContext, CurrencyCode, Decimal, Uuid};

fn kzt() -> CurrencyCode {
    CurrencyCode::new("KZT")
}

struct Acc {
    number: u64,
    name: &'static str,
    main: bool,
    sort: i64,
    group: Option<Uuid>,
    currency: CurrencyCode,
    others: Vec<CurrencyCode>,
    archived: bool,
}

fn spec(number: u64, name: &'static str) -> Acc {
    Acc {
        number,
        name,
        main: false,
        sort: 0,
        group: None,
        currency: CurrencyCode::rub(),
        others: vec![],
        archived: false,
    }
}

impl Acc {
    fn build(self) -> PaymentMethod {
        PaymentMethod {
            id: id(self.number),
            name: self.name.into(),
            currency: Some(self.currency),
            is_default: self.main,
            archived: self.archived,
            group_id: self.group,
            sort: self.sort,
            other_currencies: self.others,
            ..Default::default()
        }
    }
    fn main(mut self) -> Self {
        self.main = true;
        self
    }
    fn archived(mut self) -> Self {
        self.archived = true;
        self
    }
    fn group(mut self, group: Uuid) -> Self {
        self.group = Some(group);
        self
    }
    fn currency(mut self, currency: CurrencyCode) -> Self {
        self.currency = currency;
        self
    }
    fn others(mut self, others: Vec<CurrencyCode>) -> Self {
        self.others = others;
        self
    }
}

fn account(number: u64, name: &'static str) -> PaymentMethod {
    spec(number, name).build()
}

fn names(list: &[PaymentMethod]) -> Vec<String> {
    list.iter().map(|a| a.name.clone()).collect()
}

fn group(number: u64, name: &str, in_summary: bool, archived: bool) -> AccountGroup {
    AccountGroup { id: id(number), name: name.into(), in_summary, archived, ..Default::default() }
}

// MARK: order

#[test]
fn theMainAccountComesFirstAndTheRestAlphabetically() {
    let list = vec![
        account(1, "Сбер"),
        account(2, "альфа"),
        spec(3, "Т-Банк").main().build(),
        account(4, "Наличные"),
        spec(5, "Архив").archived().build(),
    ];
    assert_eq!(names(&AccountRules::ordered(&list, false)), vec!["Т-Банк", "альфа", "Наличные", "Сбер"]);
    assert_eq!(AccountRules::ordered(&list, true).len(), 5);
}

#[test]
fn theDraggedOrderStaysAndAlphabetizingForgetsIt() {
    let list = vec![account(1, "B"), account(2, "A"), spec(3, "C").main().build()];
    let dragged = AccountRules::reordered(&AccountRules::ordered(&list, false), id(1), 1);
    assert_eq!(dragged.iter().map(|a| a.sort).collect::<Vec<_>>(), vec![1, 2, 3]);
    assert_eq!(names(&AccountRules::ordered(&dragged, false)), vec!["C", "B", "A"]);
    let alphabetical = AccountRules::alphabetized(&dragged);
    assert!(alphabetical.iter().all(|a| a.sort == 0));
    assert_eq!(names(&AccountRules::ordered(&alphabetical, false)), vec!["C", "A", "B"]);
    assert_eq!(AccountRules::sort_for_new_account(&dragged), 4);
    assert_eq!(AccountRules::sort_for_new_account(&alphabetical), 0);
}

#[test]
fn theSidebarPutsTheMainSectionFirstAndTheExcludedGroupsLast() {
    let russia = group(80, "Россия", true, false);
    let kazakhstan = group(81, "Казахстан", false, false);
    let abroad = group(82, "Армения", true, false);
    let old = group(83, "Старое", true, true);
    let accounts = vec![
        spec(1, "Сбер").group(russia.id).build(),
        spec(2, "Т-Банк").main().group(russia.id).build(),
        spec(3, "Kaspi").group(kazakhstan.id).currency(kzt()).build(),
        account(4, "Наличные"),
        spec(5, "Ереван").group(abroad.id).build(),
        spec(6, "Потерянная").group(old.id).build(),
    ];
    let sections = AccountRules::sidebar_sections(&accounts, &[kazakhstan, abroad, russia, old]);
    let titles: Vec<Option<&str>> = sections.iter().map(|s| s.group.as_ref().map(|g| g.name.as_str())).collect();
    assert_eq!(titles, vec![Some("Россия"), None, Some("Армения"), Some("Казахстан")]);
    assert_eq!(names(&sections[0].accounts), vec!["Т-Банк", "Сбер"]);
    assert_eq!(names(&sections[1].accounts), vec!["Наличные", "Потерянная"]);
}

#[test]
fn withTheMainAccountInNoGroupThoseAccountsComeFirst() {
    let russia = group(80, "Россия", true, false);
    let sections = AccountRules::sidebar_sections(
        &[spec(1, "Сбер").group(russia.id).build(), spec(2, "Наличные").main().build()],
        &[russia],
    );
    let titles: Vec<Option<&str>> = sections.iter().map(|s| s.group.as_ref().map(|g| g.name.as_str())).collect();
    assert_eq!(titles, vec![None, Some("Россия")]);
}

#[test]
fn theMainAccountPassesToTheMostUsed() {
    let list = vec![spec(1, "Main").main().build(), account(2, "B"), account(3, "A"), account(4, "Z")];
    let live = HashMap::from([(id(1), 50), (id(4), 9), (id(2), 3)]);
    assert_eq!(AccountRules::main_hand_over_candidate(id(1), &list, &live), Some(id(4)));
    assert_eq!(AccountRules::main_hand_over_candidate(id(1), &list, &HashMap::new()), Some(id(3)));
    assert_eq!(AccountRules::main_hand_over_candidate(id(1), &[spec(1, "Main").main().build()], &HashMap::new()), None);
}

// MARK: a new operation

#[test]
fn theAccountOfANewOperation() {
    let f = AccountRules::account_for_new_operation;
    assert_eq!(f(Some(id(1)), Some(id(2)), Some(id(3)), Some(id(4))), Some(id(1)));
    assert_eq!(f(None, Some(id(2)), Some(id(3)), Some(id(4))), Some(id(2)));
    assert_eq!(f(None, None, Some(id(3)), Some(id(4))), Some(id(3)));
    assert_eq!(f(None, None, None, Some(id(4))), Some(id(4)));
}

/// Typed wins; an account the owner chose gives its main currency; the account that came by
/// itself does not, and the default currency applies.
#[test]
fn theCurrencyOfANewOperation() {
    let freedom = spec(1, "Freedom").currency(CurrencyCode::eur()).others(vec![CurrencyCode::usd()]).build();
    assert_eq!(AccountRules::currency_for_new_operation(Some(kzt()), Some(&freedom), CurrencyCode::rub()), kzt());
    assert_eq!(
        AccountRules::currency_for_new_operation(None, Some(&freedom), CurrencyCode::rub()),
        CurrencyCode::eur()
    );
    assert_eq!(AccountRules::currency_for_new_operation(None, None, CurrencyCode::usd()), CurrencyCode::usd());
    assert_eq!(AccountRules::leg_currency(&CurrencyCode::usd(), &freedom), None);
    assert_eq!(AccountRules::leg_currency(&kzt(), &freedom), Some(CurrencyCode::eur()));
}

// MARK: «Списано со счёта»

fn rates() -> DayRates {
    DayRates::new(HashMap::from([
        (CurrencyCode::usd(), vec![DayRate::new(day("2026-03-01"), Decimal::from(90))]),
        (CurrencyCode::eur(), vec![DayRate::new(day("2026-03-01"), Decimal::from(100))]),
        (kzt(), vec![DayRate::new(day("2026-03-01"), Decimal::from(18) / Decimal::from(100))]),
    ]))
}

#[test]
fn nothingIsChargedApartOnAnAccountThatHoldsTheCurrency() {
    let cash = spec(1, "Cash").others(vec![CurrencyCode::usd()]).build();
    assert_eq!(
        AccountRules::prefill_leg(
            money(50),
            &CurrencyCode::usd(),
            Some(Decimal::from(90)),
            day("2026-03-02"),
            &cash,
            &rates()
        ),
        None
    );
}

/// A leg in rubles is the operation's own rubles, at its own rate.
#[test]
fn aRubleChargeIsTheOperationsRubles() {
    let card = account(1, "Card");
    assert_eq!(
        AccountRules::prefill_leg(
            money(50),
            &CurrencyCode::usd(),
            Some(Decimal::from(912_345) / Decimal::from(10_000)),
            day("2026-03-02"),
            &card,
            &rates()
        ),
        Some(m("4561.725"))
    );
}

#[test]
fn anyOtherChargeGoesThroughRublesAtTheRatesOfTheDay() {
    let tenge = spec(1, "Tenge").currency(kzt()).build();
    assert_eq!(
        AccountRules::prefill_leg(
            money(10),
            &CurrencyCode::usd(),
            Some(Decimal::from(90)),
            day("2026-03-02"),
            &tenge,
            &rates()
        ),
        Some(money(5000))
    );
    assert_eq!(
        AccountRules::prefill_leg(money(900), &CurrencyCode::rub(), None, day("2026-03-02"), &tenge, &rates()),
        Some(money(5000))
    );
    let no_rate = spec(2, "Lari").currency(CurrencyCode::new("GEL")).build();
    assert_eq!(
        AccountRules::prefill_leg(
            money(10),
            &CurrencyCode::usd(),
            Some(Decimal::from(90)),
            day("2026-03-02"),
            &no_rate,
            &rates()
        ),
        None
    );
    assert_eq!(AccountRules::cross_convert(money(10), Decimal::from(90), Decimal::ZERO), None);
}

fn usd_dinner(leg: Option<i64>, source: RateSource, rate: Decimal) -> TransactionEntry {
    let transaction = Transaction {
        id: id(9),
        rate: Some(rate),
        rate_source: Some(source),
        amount_rub_e4: money(4500),
        payment_method_id: Some(id(1)),
        account_currency: leg.map(|_| CurrencyCode::rub()),
        account_amount_e4: leg.map(money),
        ..Transaction::new(TransactionKind::Expense, moment("2026-03-02"), CurrencyCode::usd(), money(50))
    };
    TransactionEntry { transaction, parts: vec![TransactionPart::new(id(9), money(50))] }
}

fn edit_of(before: &TransactionEntry, after: &TransactionDraft, account: &PaymentMethod, rates: &DayRates) -> LegEdit {
    AccountRules::leg_after_edit(before, after, account, rates, &CalendarContext::utc())
}

fn rub_edit(outcome: LegOutcome, amount: i64) -> LegEdit {
    LegEdit::new(outcome, Some(CurrencyCode::rub()), Some(money(amount)))
}

#[test]
fn anUntouchedChargeIsWorkedOutAgainAfterAnEdit() {
    let before = usd_dinner(Some(4500), RateSource::Cbr, Decimal::from(90));
    let mut after = TransactionDraft::from_entry(&before);
    after.amount = money(60);
    assert_eq!(edit_of(&before, &after, &account(1, "Card"), &rates()), rub_edit(LegOutcome::Prefilled, 5400));
}

#[test]
fn aTypedChargeIsKeptAndTheEditorAsksToCheckIt() {
    let before = usd_dinner(Some(4635), RateSource::Manual, Decimal::from(927) / Decimal::from(10));
    let mut after = TransactionDraft::from_entry(&before);
    after.amount = money(60);
    assert_eq!(edit_of(&before, &after, &account(1, "Card"), &rates()), rub_edit(LegOutcome::KeptTyped, 4635));
}

/// A refund taken back from a purchase carries the purchase's rate, 90, but the card was credited
/// at the rate of the refund's day, 95: 40 dollars were 3 800. Cut to 30 dollars, the charge is
/// worked out again at 95 — 2 850 —, never at the purchase's rate.
#[test]
fn aRefundsChargeFollowsTheRateOfItsOwnDay() {
    let refund_day = day("2026-03-20");
    let rates = DayRates::new(HashMap::from([(
        CurrencyCode::usd(),
        vec![DayRate::new(day("2026-03-01"), Decimal::from(90)), DayRate::new(refund_day, Decimal::from(95))],
    )]));
    let transaction = Transaction {
        id: id(9),
        rate: Some(Decimal::from(90)),
        rate_source: Some(RateSource::Manual),
        amount_rub_e4: money(3600),
        payment_method_id: Some(id(1)),
        account_currency: Some(CurrencyCode::rub()),
        account_amount_e4: Some(money(3800)),
        ..Transaction::new(TransactionKind::Refund, moment("2026-03-20"), CurrencyCode::usd(), money(40))
    };
    let before = TransactionEntry {
        transaction,
        parts: vec![TransactionPart {
            amount_rub_e4: money(3600),
            refund_of_part_id: Some(id(77)),
            ..TransactionPart::new(id(9), money(40))
        }],
    };
    let mut after = TransactionDraft::from_entry(&before);
    after.amount = money(30);
    after.parts[0].amount = money(30);
    assert_eq!(edit_of(&before, &after, &account(1, "Card"), &rates), rub_edit(LegOutcome::Prefilled, 2850));
    // A figure typed from the statement stays, and the editor asks to check it.
    let mut typed = before.clone();
    typed.transaction.account_amount_e4 = Some(money(3790));
    assert_eq!(edit_of(&typed, &after, &account(1, "Card"), &rates), rub_edit(LegOutcome::KeptTyped, 3790));
}

#[test]
fn aChargeIsClearedOnAnAccountThatHoldsTheCurrencyAndKeptWhenNothingChanged() {
    let before = usd_dinner(Some(4500), RateSource::Cbr, Decimal::from(90));
    let mut moved = TransactionDraft::from_entry(&before);
    moved.payment_method_id = Some(id(2));
    let cash = spec(2, "Cash").others(vec![CurrencyCode::usd()]).build();
    assert_eq!(edit_of(&before, &moved, &cash, &rates()).outcome, LegOutcome::Cleared);
    let mut renamed = TransactionDraft::from_entry(&before);
    renamed.note = Some("dinner".into());
    assert_eq!(edit_of(&before, &renamed, &account(1, "Card"), &rates()), rub_edit(LegOutcome::Kept, 4500));
}

// MARK: saving an account

fn balances(
    entries: &[TransactionEntry],
    anchored: &[(BalanceKey, i64)],
    accounts: &[PaymentMethod],
) -> AccountBalances {
    let c = StartingCategories::new();
    let reconciliation = Reconciliation {
        id: id(90),
        date: day("2026-03-01"),
        reconciled_at: Some(moment("2026-03-01")),
        actual_total_rub_e4: AmountE4::ZERO,
        kind: ReconciliationKind::Opening,
        ..Default::default()
    };
    let counted: Vec<ReconciledBalance> = anchored
        .iter()
        .map(|(key, amount)| ReconciledBalance {
            reconciliation_id: id(90),
            account_id: key.account_id,
            currency: key.currency.clone(),
            actual_e4: money(*amount),
            ..Default::default()
        })
        .collect();
    AccountBalances::build(
        entries,
        &[],
        &[],
        &HashMap::new(),
        &[reconciliation],
        &counted,
        accounts,
        &c.tree,
        moment("2026-03-31"),
        &CalendarContext::utc(),
    )
}

fn validate(
    account: &PaymentMethod,
    previous: Option<&PaymentMethod>,
    balances: &AccountBalances,
    enabled: &[CurrencyCode],
    others: &[PaymentMethod],
) -> Vec<AccountIssue> {
    AccountRules::validate(account, previous, balances, enabled, others, &[])
}

#[test]
fn aNameIsNeededAndMustBeFree() {
    let others = vec![
        PaymentMethod {
            id: id(2), name: "Сбер".into(), aliases: vec!["сбербанк".into()], ..Default::default()
        },
        spec(3, "Old").archived().build(),
    ];
    let empty = balances(&[], &[], &others);
    let enabled = [CurrencyCode::rub()];
    let check = |name: &'static str| validate(&account(1, name), None, &empty, &enabled, &others);
    assert_eq!(check("  "), vec![AccountIssue::EmptyName]);
    assert_eq!(check(" сбер "), vec![AccountIssue::NameTaken]);
    assert_eq!(check("Сбербанк"), vec![AccountIssue::NameTaken]);
    assert_eq!(check("old"), vec![]);
    assert!(check("Т-Банк").is_empty());
}

/// The words of a clash name the account in the way: «Card» against «Cash», whose other name is
/// «card», is a clash with «Cash» by its other name; a clash by name wins over one by other name;
/// the account itself, an empty name and a free one clash with nobody.
#[test]
fn theRivalIsNamedByItsOtherName() {
    let cash = PaymentMethod {
        id: id(2),
        name: "Cash".into(),
        kind: PaymentMethodKind::Cash,
        aliases: vec!["card".into()],
        ..Default::default()
    };
    let old = spec(3, "Old Visa").archived().build();
    let visa = PaymentMethod {
        id: id(4),
        name: "Visa".into(),
        aliases: vec!["Old Visa".into(), "Кошелёк".into()],
        ..Default::default()
    };
    let others = vec![cash.clone(), old.clone(), visa.clone()];

    let (by_other_name, flagged) = AccountRules::rival(" CARD ", id(1), &others).unwrap();
    assert_eq!(by_other_name.id, cash.id);
    assert!(flagged);

    let (by_name, flagged) = AccountRules::rival("old visa", id(1), &others).unwrap();
    assert_eq!(by_name.id, old.id, "the name of an archived account is taken by it");
    assert!(!flagged, "a clash by name wins over the other name of «Visa»");

    let (folded, flagged) = AccountRules::rival("кошелек", id(1), &others).unwrap();
    assert!(folded.id == visa.id && flagged, "«ё» and «е» are one letter");

    assert!(AccountRules::rival("Cash", cash.id, &others).is_none());
    assert!(AccountRules::rival("card", cash.id, &others).is_none());
    assert!(AccountRules::rival("  ", id(1), &others).is_none());
    assert!(AccountRules::rival("Т-Банк", id(1), &others).is_none());
}

/// «Ё» and «е» are one letter to a name, as the entry line reads them: «Ёлка» is the same account
/// as «Елка», and a name taken by another account's other name stays taken.
#[test]
fn aNameWrittenWithЁOrЕIsTheSameName() {
    let others = vec![
        PaymentMethod { id: id(2), name: "Елка".into(), ..Default::default() },
        PaymentMethod {
            id: id(3),
            name: "Кошелек".into(),
            aliases: vec!["зелёная карта".into()],
            ..Default::default()
        },
    ];
    let empty = balances(&[], &[], &others);
    let enabled = [CurrencyCode::rub()];
    for name in ["Ёлка", "ёлка", " ЁЛКА ", "Кошелёк", "Зеленая карта"] {
        assert_eq!(
            validate(&account(1, name), None, &empty, &enabled, &others),
            vec![AccountIssue::NameTaken],
            "{name}"
        );
    }
    assert!(validate(&account(1, "Ёж"), None, &empty, &enabled, &others).is_empty());
}

#[test]
fn theCurrenciesMustBeOnAndEachListedOnce() {
    let freedom = spec(1, "Freedom")
        .currency(CurrencyCode::eur())
        .others(vec![CurrencyCode::usd(), CurrencyCode::eur(), kzt()])
        .build();
    let issues = validate(
        &freedom,
        None,
        &balances(&[], &[], &[]),
        &[CurrencyCode::rub(), CurrencyCode::eur(), CurrencyCode::usd()],
        &[],
    );
    assert_eq!(issues, vec![AccountIssue::DuplicateCurrency, AccountIssue::CurrencyNotEnabled(kzt())]);
}

#[test]
fn aCurrencyWithMoneyStaysOnTheAccount() {
    let before = spec(1, "Cash").others(vec![CurrencyCode::usd(), CurrencyCode::eur()]).build();
    let after = account(1, "Cash");
    let known = balances(
        &[],
        &[(BalanceKey::new(id(1), CurrencyCode::usd()), 20), (BalanceKey::new(id(1), CurrencyCode::eur()), 0)],
        std::slice::from_ref(&before),
    );
    assert_eq!(
        validate(&after, Some(&before), &known, &[CurrencyCode::rub(), CurrencyCode::usd(), CurrencyCode::eur()], &[]),
        vec![AccountIssue::RemovesCurrencyWithMoney(CurrencyCode::usd())]
    );
}

#[test]
fn archivingNeedsNoMoneyAnotherMainAndAnotherLiveAccount() {
    let main = spec(1, "Main").main().build();
    let archived_main = PaymentMethod { archived: true, ..main.clone() };
    let known = balances(&[], &[(BalanceKey::new(id(1), CurrencyCode::rub()), 500)], std::slice::from_ref(&main));
    assert_eq!(
        validate(&archived_main, Some(&main), &known, &[CurrencyCode::rub()], &[]),
        vec![AccountIssue::ArchivesWithMoney, AccountIssue::ArchivesMain, AccountIssue::ArchivesLastLiveAccount]
    );

    let empty = balances(&[], &[], std::slice::from_ref(&main));
    let other = account(2, "Other");
    let archived_other = PaymentMethod { archived: true, ..other.clone() };
    assert!(validate(&archived_other, Some(&other), &empty, &[CurrencyCode::rub()], &[main]).is_empty());
}

/// A key with movements but never counted: its money is not known, so it is not taken for zero.
#[test]
fn moneyNobodyCountedStillCounts() {
    let card = spec(1, "Card").others(vec![CurrencyCode::usd()]).build();
    let spent = TransactionEntry {
        transaction: Transaction {
            id: id(9),
            payment_method_id: Some(id(1)),
            ..Transaction::new(TransactionKind::Expense, moment("2026-03-02"), CurrencyCode::usd(), money(5))
        },
        parts: vec![TransactionPart::new(id(9), money(5))],
    };
    assert_eq!(
        validate(
            &account(1, "Card"),
            Some(&card),
            &balances(&[spent], &[], std::slice::from_ref(&card)),
            &[CurrencyCode::rub(), CurrencyCode::usd()],
            &[]
        ),
        vec![AccountIssue::RemovesCurrencyWithMoney(CurrencyCode::usd())]
    );
}

#[test]
fn theMainAccountNeverSitsInAGroupOutOfTheSummary() {
    let kazakhstan = group(81, "Казахстан", false, false);
    let main = spec(1, "Kaspi").main().group(kazakhstan.id).build();
    assert_eq!(
        AccountRules::validate(&main, None, &balances(&[], &[], &[]), &[CurrencyCode::rub()], &[], &[kazakhstan]),
        vec![AccountIssue::MainInExcludedGroup]
    );
    let mut switched = group(80, "Россия", true, false);
    let in_russia = spec(2, "Сбер").main().group(switched.id).build();
    assert!(AccountRules::validate_group(&switched, std::slice::from_ref(&in_russia)).is_empty());
    switched.in_summary = false;
    assert_eq!(AccountRules::validate_group(&switched, &[in_russia]), vec![AccountGroupIssue::HoldsMain]);
    let blank = AccountGroup { name: " ".into(), ..Default::default() };
    assert_eq!(AccountRules::validate_group(&blank, &[]), vec![AccountGroupIssue::EmptyName]);
}
