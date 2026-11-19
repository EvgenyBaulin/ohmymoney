//! Auto entry from texts of banks: SMS and pushes of the four banks the owner named, as they
//! come to the phone. Made up: the shapes are the banks', every digit and every shop is invented.
#![allow(non_snake_case)]

mod common;

use common::bank_samples::{NOT_BANK, auto_entry_samples};
use common::dec;
use core_kit::{AmountE4, CurrencyCode, Instant, Money};
use core_parse::auto_entry::*;
use core_parse::quick_entry::{BankBrand, BankOperation, BankTextParser};

fn amount(value: &str) -> AmountE4 {
    AmountE4::from_decimal(dec(value)).unwrap()
}

fn rub(value: &str) -> Money {
    Money::new(amount(value), CurrencyCode::rub())
}

fn parser() -> BankTextParser {
    BankTextParser::default()
}

fn received() -> Instant {
    Instant::from_seconds(1_800_000_000)
}

fn own(banks: &[&str]) -> Vec<String> {
    banks.iter().map(|b| b.to_string()).collect()
}

// MARK: The four banks

#[test]
fn readsTheText() {
    for sample in auto_entry_samples() {
        let what = sample.text;
        let message = parser().parse_own_banks(sample.text, None, &[]).unwrap_or_else(|| panic!("not read: {what}"));
        assert_eq!(message.bank, sample.bank, "{what}");
        assert_eq!(message.operation, sample.operation, "{what}");
        assert_eq!(message.money.amount, amount(sample.amount), "{what}");
        assert_eq!(message.money.currency, CurrencyCode::new(sample.currency), "{what}");
        assert_eq!(message.merchant.as_deref(), sample.merchant, "{what}");
        assert_eq!(message.card_last4.as_deref(), sample.last4, "{what}");
        assert_eq!(message.balance.map(|b| b.amount), sample.balance.map(amount), "{what}");
    }
}

#[test]
fn eachOfTheFourBanksHasManyTexts() {
    for bank in [BankBrand::Sber, BankBrand::Tbank, BankBrand::Vtb, BankBrand::Alfa] {
        assert!(auto_entry_samples().iter().filter(|s| s.bank == bank).count() >= 7, "{bank:?}");
    }
}

#[test]
fn aLineTypedByHandIsNotABanksText() {
    for text in NOT_BANK {
        assert_eq!(parser().parse_own_banks(text, None, &own(&["Т-Банк", "Озон Банк"])), None, "{text}");
    }
}

// MARK: The owner's banks

#[test]
fn aBankOfTheOwnersAccountsIsNotTheShop() {
    let text = "Пополнение, счет RUB. 2 500 ₽. Озон Банк. Доступно 15 000 ₽";
    let plain = parser().parse_own_banks(text, None, &[]).unwrap();
    assert_eq!(plain.merchant.as_deref(), Some("Озон Банк"));
    let known = parser().parse_own_banks(text, None, &own(&["Озон Банк", "Сбер"])).unwrap();
    assert_eq!(known.merchant, None);
    assert_eq!(known.money.amount, amount("2500"));
}

#[test]
fn aShopIsKeptWhenItIsNoBankOfTheOwner() {
    let message = parser()
        .parse_own_banks("Покупка, карта *7788. 450 ₽. KOFEMANIYA. Доступно 12 300 ₽", None, &own(&["Озон Банк"]))
        .unwrap();
    assert_eq!(message.merchant.as_deref(), Some("KOFEMANIYA"));
}

// MARK: Nothing whole is kept

#[test]
fn theSuggestionKeepsTheFieldsNotTheText() {
    let text = "Покупка, карта *7788. 450 ₽. KOFEMANIYA. Доступно 12 300 ₽. Код 4455 никому";
    let message = parser().parse(text, None).unwrap();
    let suggestion = AutoEntrySuggestion::new(&message, &message.suggested_line(None), received());
    let json = serde_json::to_string(&suggestion).unwrap();
    assert!(!json.contains("Код"));
    assert!(!json.contains("Доступно"));
    assert!(!json.contains(text));
    assert_eq!(suggestion.money, rub("450"));
    assert_eq!(suggestion.balance, Some(rub("12300")));
    assert_eq!(suggestion.card_last4.as_deref(), Some("7788"));
    assert_eq!(suggestion.merchant.as_deref(), Some("KOFEMANIYA"));
    let back: AutoEntrySuggestion = serde_json::from_str(&json).unwrap();
    assert_eq!(back, suggestion);
}

/// The moment is written as Swift writes a `Date`: seconds since 2001, a JSON number.
#[test]
fn theSuggestionKeepsItsMomentInTheFormOfSwift() {
    let message = parser().parse("Покупка, карта *7788. 450 ₽. KOFEMANIYA. Доступно 12 300 ₽", None).unwrap();
    let suggestion = AutoEntrySuggestion::new(&message, "", Instant::from_millis(1_800_000_000_250));
    let json = serde_json::to_string(&suggestion).unwrap();
    assert!(json.contains("\"receivedAt\":821692800.25"), "{json}");
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["receivedAt"] = serde_json::from_str("821692800").unwrap();
    let swift: AutoEntrySuggestion = serde_json::from_value(value).unwrap();
    assert_eq!(swift.received_at, Instant::from_seconds(1_800_000_000));
}

#[test]
fn theSmsAndThePushOfOnePurchaseShareAFingerprint() {
    let sms = parser().parse("MIR-7788 07:55 Покупка 450р KOFEMANIYA Баланс: 12300р", None).unwrap();
    let push = parser().parse("Покупка, карта *7788. 450 ₽. KOFEMANIYA. Доступно 12 300 ₽", None).unwrap();
    let first = AutoEntrySuggestion::new(&sms, "", received());
    let second = AutoEntrySuggestion::new(&push, "", received());
    assert_eq!(first.fingerprint(), second.fingerprint());
    let next = parser().parse("Покупка, карта *7788. 450 ₽. KOFEMANIYA. Доступно 11 850 ₽", None).unwrap();
    assert_ne!(
        AutoEntrySuggestion::new(&next, "", received()).fingerprint(),
        first.fingerprint(),
        "a second coffee leaves another balance"
    );
}

// MARK: Learning from the owner's corrections

#[test]
fn aCorrectedNameIsOfferedNextTime() {
    let mut names = AutoEntryNames::new();
    assert_eq!(names.name("KOFEMANIYA"), None);
    assert!(names.learn("KOFEMANIYA", "Кофемания"));
    assert_eq!(names.name("KOFEMANIYA").as_deref(), Some("Кофемания"));
    assert_eq!(names.name("kofemaniya").as_deref(), Some("Кофемания"), "the key ignores case");
    assert!(!names.learn("KOFEMANIYA", "Кофемания"), "taught once");
    assert_eq!(AutoEntryNames::decoded(names.encoded().as_deref()), names);
}

#[test]
fn theBuiltInNameTeachesNothing() {
    let mut names = AutoEntryNames::new();
    assert!(!names.learn("PYATEROCHKA 4512", "Пятёрочка"));
    assert!(!names.learn("KOFEMANIYA", "   "));
    assert!(!names.learn("12345", "Кафе"), "a key needs a letter");
    assert!(names.names().is_empty());
}

#[test]
fn theListKeepsTheLatestNames() {
    let mut names = AutoEntryNames::new();
    for index in 0..AutoEntryNames::CAPACITY + 5 {
        names.learn(&format!("SHOP{index}"), &format!("Магазин {index}"));
    }
    assert_eq!(names.names().len(), AutoEntryNames::CAPACITY);
    assert_eq!(names.name("SHOP0"), None);
    assert!(names.name(&format!("SHOP{}", AutoEntryNames::CAPACITY + 4)).is_some());
}

#[test]
fn aBrokenListReadsAsEmpty() {
    assert_eq!(AutoEntryNames::decoded(Some("{not json")), AutoEntryNames::new());
    assert_eq!(AutoEntryNames::decoded(None), AutoEntryNames::new());
}

// MARK: What is done

#[test]
fn proposingIsTheDefault() {
    assert_eq!(AutoEntryMode::STANDARD, AutoEntryMode::Propose);
    assert_eq!(AutoEntryPlan::action(AutoEntryMode::Propose, false), AutoEntryAction::Propose);
    assert_eq!(AutoEntryPlan::action(AutoEntryMode::Immediate, false), AutoEntryAction::Write);
}

#[test]
fn aDuplicateIsNeitherWrittenNorOffered() {
    for mode in AutoEntryMode::ALL {
        assert_eq!(AutoEntryPlan::action(*mode, true), AutoEntryAction::SkipDuplicate);
    }
    assert_eq!(
        AutoEntryPlan::notice(AutoEntryAction::SkipDuplicate, false, HiddenAccountNotices::Full, false, true),
        AutoEntryNotice::None
    );
}

#[test]
fn aWriteTheLineWouldStopForIsOffered() {
    assert_eq!(AutoEntryPlan::after_write(true), AutoEntryAction::Write);
    assert_eq!(AutoEntryPlan::after_write(false), AutoEntryAction::Propose);
}

#[test]
fn noticesKeepTheOwnersPrivacy() {
    for action in [AutoEntryAction::Write, AutoEntryAction::Propose] {
        let notice = |hidden: bool, policy: HiddenAccountNotices, amounts_hidden: bool, always: bool| {
            AutoEntryPlan::notice(action, hidden, policy, amounts_hidden, always)
        };
        use HiddenAccountNotices::*;
        assert_eq!(notice(false, Silent, false, false), AutoEntryNotice::Named { says_amount: true });
        assert_eq!(notice(false, Silent, true, false), AutoEntryNotice::Named { says_amount: false });
        assert_eq!(notice(false, Full, true, true), AutoEntryNotice::Named { says_amount: true });
        assert_eq!(notice(true, Silent, false, false), AutoEntryNotice::None);
        assert_eq!(notice(true, Anonymous, false, false), AutoEntryNotice::Anonymous);
        assert_eq!(notice(true, Full, true, false), AutoEntryNotice::Named { says_amount: true });
    }
}

// MARK: The balance

fn compare(
    reported: Option<Money>,
    ledger: Option<&str>,
    includes: bool,
    operation: BankOperation,
    paid: Money,
    credit: bool,
) -> Option<BankBalanceMismatch> {
    BankBalanceCheck::compare(reported.as_ref(), ledger.map(amount), includes, operation, &paid, credit)
}

#[test]
fn aBalanceThatAgreesSaysNothing() {
    // 12 750 in the books, a coffee of 450 not written yet: the bank's 12 300 agrees.
    assert_eq!(compare(Some(rub("12300")), Some("12750"), false, BankOperation::Purchase, rub("450"), false), None);
    assert_eq!(compare(Some(rub("12300")), Some("12300"), true, BankOperation::Purchase, rub("450"), false), None);
    assert_eq!(compare(Some(rub("15000")), Some("12500"), false, BankOperation::TransferIn, rub("2500"), false), None);
}

#[test]
fn aBalanceThatDiffersIsAHint() {
    let mismatch =
        compare(Some(rub("12300")), Some("12600"), false, BankOperation::Purchase, rub("450"), false).unwrap();
    assert_eq!(mismatch.bank, rub("12300"));
    assert_eq!(mismatch.ledger, rub("12150"));
    assert_eq!(mismatch.difference(), amount("150"));
}

#[test]
fn aCreditCardOrAMissingBalanceIsNotCompared() {
    assert_eq!(compare(Some(rub("100000")), Some("-5000"), false, BankOperation::Purchase, rub("450"), true), None);
    assert_eq!(compare(None, Some("5000"), false, BankOperation::Purchase, rub("450"), false), None);
    assert_eq!(compare(Some(rub("5000")), None, false, BankOperation::Purchase, rub("450"), false), None);
}

#[test]
fn aForeignPurchaseIsNotCompared() {
    // Dollars spent from a ruble card: the rubles it took are the bank's rate, unknown here.
    let dollars = Money::new(amount("15"), CurrencyCode::usd());
    assert_eq!(compare(Some(rub("30000")), Some("31000"), false, BankOperation::Purchase, dollars, false), None);
}

// MARK: The same text twice

#[test]
fn theSameTextWithinMinutesRepeats() {
    let mut recent = AutoEntryRecent::new();
    let first = recent.repeats("a", received());
    let again = recent.repeats("a", received().adding_seconds(30));
    let other = recent.repeats("b", received().adding_seconds(40));
    let later = recent.repeats("a", received().adding_seconds(AutoEntryRecent::WINDOW_SECONDS + 60));
    assert!(!first);
    assert!(again);
    assert!(!other);
    assert!(!later);
}
