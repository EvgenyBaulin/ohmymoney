//! ExportTables row functions round-trip through CSVWriter and CSVReader.
#![allow(non_snake_case, clippy::needless_update)]

mod common;

use std::collections::BTreeMap;

use core_csv::csv_reader;
use core_csv::csv_writer::CsvWriter;
use core_csv::export_tables::{self, ExportRow, ExportTable};
use core_kit::kit::decimal_math;
use core_kit::model::*;
use core_kit::{AmountE4, CalendarContext, CurrencyCode, DateOnly, Decimal, Instant, MonthKey, Uuid};

/// Writes one table with a single data row, reads it back, and checks that the row has the same
/// column count as the header.
fn round_trip(table: ExportTable, row: Vec<String>) -> BTreeMap<String, String> {
    assert_eq!(row.len(), table.columns.len(), "{}", table.file_name);
    let mut writer = CsvWriter::new(table.columns);
    writer.append(&row).unwrap();
    let maps = csv_reader::dictionaries(&writer.data()).unwrap();
    assert_eq!(maps.len(), 1);
    maps.into_iter().next().unwrap()
}

fn read<T: ExportRow>(table: ExportTable, record: &T) -> BTreeMap<String, String> {
    round_trip(table, export_tables::row(record))
}

fn dec(text: &str) -> Decimal {
    decimal_math::foundation_decimal(text).unwrap()
}

fn rub() -> CurrencyCode {
    CurrencyCode::new("RUB")
}

fn usd() -> CurrencyCode {
    CurrencyCode::new("USD")
}

fn utc(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> Instant {
    CalendarContext::utc().moment(DateOnly::new(year, month, day), hour, minute).adding_seconds(second)
}

/// Every value of the credits and the allocation reads back as written: amounts as decimal
/// strings, flags as words, the grace period of a card in its own columns.
#[test]
fn theRowsOfTheCreditsReadBack() {
    let account = PaymentMethod {
        name: "Кредитка, «Т»".into(),
        kind: PaymentMethodKind::Card,
        credit: Some(CreditCardTerms {
            limit_e4: AmountE4::whole(150_000),
            grace: CreditGrace::Statement { day: 5, pay_days: 25 },
            purchase_rate: Some(dec("29.9")),
            min_floor_e4: Some(AmountE4::whole(600)),
            cash_without_grace: true,
            ..CreditCardTerms::default()
        }),
        main_card_id: Some(Uuid::new_v4()),
        ..PaymentMethod::default()
    };
    let row = read(export_tables::PAYMENT_METHODS, &account);
    assert_eq!(row["credit_limit"], "150000");
    assert_eq!(row["credit_grace"], "statement");
    assert_eq!(row["credit_statement_day"], "5");
    assert_eq!(row["credit_pay_days"], "25");
    assert_eq!(row["credit_grace_days"], "");
    assert_eq!(row["credit_purchase_rate"], "29.9");
    assert_eq!(row["credit_min_floor"], "600");
    assert_eq!(row["credit_cash_no_grace"], "true");
    assert_eq!(row["main_card_id"], account.main_card_id.unwrap().uuid_string());
    let plain =
        read(export_tables::PAYMENT_METHODS, &PaymentMethod { name: "Cash".into(), ..PaymentMethod::default() });
    assert!(plain["credit_limit"].is_empty() && plain["credit_cash_no_grace"] == "false");

    let debt = Debt {
        direction: DebtDirection::IOwe,
        type_: DebtType::Installment,
        name: "Телефон".into(),
        origin: DebtOrigin::Purchase,
        steps: Some(DebtSteps { every_days: 14, first_due: DateOnly::new(2026, 10, 12) }),
        parts: Some(4),
        markup_e4: Some(AmountE4::whole(600)),
        terms_reviewed: true,
        ..Debt::default()
    };
    let row = read(export_tables::DEBTS, &debt);
    assert_eq!(row["step_days"], "14");
    assert_eq!(row["first_due_on"], "2026-10-12");
    assert_eq!(row["parts"], "4");
    assert_eq!(row["markup"], "600");
    assert_eq!(row["prepay_any_day"], "true");
    assert_eq!(row["in_ladder"], "");
    assert_eq!(row["pledge"], "false");
    assert_eq!(row["terms_reviewed"], "true");

    let rule = AllocationRule {
        target: AllocationTarget::Cushion(None),
        amount: AllocationAmount::Fixed(AmountE4::whole(5_000), usd()),
        sort: 2,
        ..AllocationRule::default()
    };
    let row = read(export_tables::ALLOCATION_RULES, &rule);
    assert_eq!(row["target"], "cushion");
    assert_eq!(row["mode"], "fixed");
    assert_eq!(row["percent"], "");
    assert_eq!(row["amount"], "5000");
    assert_eq!(row["currency"], "USD");
    let percent = AllocationRule {
        target: AllocationTarget::Goal(Uuid::new_v4()),
        amount: AllocationAmount::Percent(dec("10.5")),
        ..AllocationRule::default()
    };
    let row = read(export_tables::ALLOCATION_RULES, &percent);
    assert!(row["mode"] == "percent" && row["percent"] == "10.5");

    assert_eq!(
        round_trip(export_tables::SETTINGS, export_tables::setting_row("debts.nudgeTemplate", "{имя},\n«верни»"))["value"],
        "{имя},\n«верни»"
    );
}

#[test]
fn transactionRoundTrips() {
    let occurred_at = utc(2026, 9, 17, 14, 3, 0);
    let transaction = Transaction {
        kind: TransactionKind::Expense,
        occurred_at,
        currency: rub(),
        amount_e4: AmountE4::new(-12_345_678),
        amount_expr: Some("1000+600, \"tax\"".into()),
        rate: Some(dec("92.3456")),
        rate_date: Some(DateOnly::new(2026, 9, 17)),
        rate_source: Some(RateSource::Cbr),
        rate_provisional: true,
        amount_rub_e4: AmountE4::whole(1500),
        note: Some("кофе\nи булочка".into()),
        place_id: Some(Uuid::new_v4()),
        payment_method_id: Some(Uuid::new_v4()),
        period_month: Some(MonthKey::new(2026, 9)),
        created_at: occurred_at,
        updated_at: utc(2026, 9, 17, 14, 3, 20),
        ..Transaction::default()
    };
    let row = read(export_tables::TRANSACTIONS, &transaction);
    assert_eq!(row["account_currency"], "");
    assert_eq!(row["account_amount"], "");
    assert_eq!(row["id"], transaction.id.uuid_string());
    assert_eq!(row["kind"], "expense");
    assert_eq!(row["occurred_at"], "2026-09-17T14:03:00Z");
    assert_eq!(row["currency"], "RUB");
    assert_eq!(row["amount"], "-1234.5678");
    assert_eq!(row["amount_expr"], "1000+600, \"tax\"");
    assert_eq!(row["rate"], "92.3456");
    assert_eq!(row["rate_date"], "2026-09-17");
    assert_eq!(row["rate_source"], "cbr");
    assert_eq!(row["rate_provisional"], "true");
    assert_eq!(row["amount_rub"], "1500");
    assert_eq!(row["note"], "кофе\nи булочка");
    assert_eq!(row["period_month"], "2026-09");
    assert_eq!(row["debt_id"], "");
    assert_eq!(row["external_id"], "");
    assert_eq!(row["deleted_at"], "");
}

#[test]
fn transactionPartRoundTrips() {
    let part = TransactionPart {
        transaction_id: Uuid::new_v4(),
        category_id: Some(Uuid::new_v4()),
        category_source: CategorySource::Imported,
        quality: Some(Quality::Bad),
        quality_source: Some(QualitySource::Manual),
        amount_e4: AmountE4::ZERO,
        amount_rub_e4: AmountE4::ZERO,
        for_whom: ForWhom::Family,
        reimbursable: true,
        debtor_person_id: Some(Uuid::new_v4()),
        reimbursement_status: Some(ReimbursementStatus::WrittenOff),
        ..TransactionPart::default()
    };
    let row = read(export_tables::TRANSACTION_PARTS, &part);
    assert_eq!(row["category_source"], "import");
    assert_eq!(row["quality"], "bad");
    assert_eq!(row["amount"], "0");
    assert_eq!(row["for_whom"], "family");
    assert_eq!(row["reimbursable"], "true");
    assert_eq!(row["reimbursement_status"], "written_off");
    assert_eq!(row["note"], "");
    assert_eq!(row["refund_of_part_id"], "");
}

/// What moved on an account that does not hold the operation's currency, and the purchase part a
/// refund takes back from.
#[test]
fn theLegOfAnOperationAndTheRefundOfAPartRoundTrip() {
    let transaction = Transaction {
        kind: TransactionKind::Refund,
        occurred_at: Instant::from_seconds(1_789_000_000),
        currency: usd(),
        amount_e4: AmountE4::whole(50),
        payment_method_id: Some(Uuid::new_v4()),
        account_currency: Some(rub()),
        account_amount_e4: Some(AmountE4::new(46_123_456)),
        ..Transaction::default()
    };
    let row = read(export_tables::TRANSACTIONS, &transaction);
    assert_eq!(row["account_currency"], "RUB");
    assert_eq!(row["account_amount"], "4612.3456");
    let part = TransactionPart {
        transaction_id: transaction.id,
        amount_e4: AmountE4::whole(50),
        refund_of_part_id: Some(Uuid::new_v4()),
        ..TransactionPart::default()
    };
    let row = read(export_tables::TRANSACTION_PARTS, &part);
    assert_eq!(row["refund_of_part_id"], part.refund_of_part_id.unwrap().uuid_string());
}

#[test]
fn reimbursementLinkRoundTrips() {
    let link = ReimbursementLink {
        id: Uuid::new_v4(),
        reimbursement_tx_id: Uuid::new_v4(),
        part_id: Uuid::new_v4(),
        amount_e4: AmountE4::whole(300),
    };
    assert_eq!(read(export_tables::REIMBURSEMENT_LINKS, &link)["amount"], "300");
}

#[test]
fn personRoundTripsAliasesAsNewlines() {
    let person = Person {
        name: "Иван, «Ваня»".into(),
        relation: PersonRelation::Friend,
        aliases: vec!["Ваня".into(), "Vanya, the neighbor".into()],
        archived: false,
        ..Person::default()
    };
    let row = read(export_tables::PEOPLE, &person);
    assert_eq!(row["name"], "Иван, «Ваня»");
    assert_eq!(row["relation"], "friend");
    assert_eq!(row["aliases"], "Ваня\nVanya, the neighbor");
    assert_eq!(row["archived"], "false");
}

fn eur() -> CurrencyCode {
    CurrencyCode::new("EUR")
}

fn methods(method: &PaymentMethod) -> BTreeMap<String, String> {
    read(export_tables::PAYMENT_METHODS, method)
}

fn named(name: &str) -> PaymentMethod {
    PaymentMethod { name: name.into(), ..PaymentMethod::default() }
}

#[test]
fn paymentMethodRoundTrips() {
    let method = PaymentMethod {
        name: "Card \"Black\"".into(),
        kind: PaymentMethodKind::Card,
        currency: Some(usd()),
        is_default: true,
        ..PaymentMethod::default()
    };
    let row = methods(&method);
    assert_eq!(row["name"], "Card \"Black\"");
    assert_eq!(row["currency"], "USD");
    assert_eq!(row["is_default"], "true");
    assert_eq!(row["aliases"], "");
    assert_eq!(row["group_id"], "");
    assert_eq!(row["sort"], "0");
    assert_eq!(row["other_currencies"], "");
    assert_eq!(row["bank_id"], "");
    // An account that has said nothing about its cashback starts with whole units and the
    // nearest, and names no payout day and no points account.
    assert_eq!(row["cashback_precision"], "whole");
    assert_eq!(row["cashback_direction"], "nearest");
    assert_eq!(row["cashback_payout"], "");
    assert_eq!(row["cashback_payout_day"], "");
    assert_eq!(row["cashback_points_account_id"], "");
}

#[test]
fn theCashbackSettingsOfAnAccountTravelWithIt() {
    use core_kit::model::cashback_settings::{Direction, Precision, Timing};
    let points = Uuid::new_v4();
    let method = PaymentMethod {
        name: "Black".into(),
        cashback_rounding: CashbackRounding { precision: Precision::Cents, direction: Direction::Down },
        cashback_payout: Some(CashbackPayout { timing: Timing::Later, day: Some(10) }),
        cashback_points_account_id: Some(points),
        ..PaymentMethod::default()
    };
    let row = methods(&method);
    assert_eq!(row["cashback_precision"], "cents");
    assert_eq!(row["cashback_direction"], "down");
    assert_eq!(row["cashback_payout"], "later");
    assert_eq!(row["cashback_payout_day"], "10");
    assert_eq!(row["cashback_points_account_id"], points.uuid_string());
    let immediate = PaymentMethod {
        name: "Cash".into(),
        cashback_payout: Some(CashbackPayout { timing: Timing::Immediately, day: None }),
        ..PaymentMethod::default()
    };
    let second = methods(&immediate);
    assert_eq!(second["cashback_payout"], "immediately");
    assert_eq!(second["cashback_payout_day"], "");
}

#[test]
fn theBankOfAnAccountTravelsWithIt() {
    let bank = Bank { name: "Т-Банк".into(), ..Bank::default() };
    let method = PaymentMethod { name: "Black".into(), bank_id: Some(bank.id), ..PaymentMethod::default() };
    assert_eq!(methods(&method)["bank_id"], bank.id.uuid_string());
}

#[test]
fn bankRoundTrips() {
    let bank = Bank { name: "Банк, «Мой»".into(), sort: 4, archived: true, ..Bank::default() };
    let row = read(export_tables::BANKS, &bank);
    assert_eq!(row["id"], bank.id.uuid_string());
    assert_eq!(row["name"], "Банк, «Мой»");
    assert_eq!(row["sort"], "4");
    assert_eq!(row["archived"], "true");
}

/// The currencies after the main one travel as the database keeps them, joined by commas —
/// quoted by the writer, read back whole.
#[test]
fn anAccountOfSeveralCurrenciesRoundTrips() {
    let method = PaymentMethod {
        name: "Freedom".into(),
        kind: PaymentMethodKind::Account,
        currency: Some(eur()),
        group_id: Some(Uuid::new_v4()),
        sort: 3,
        other_currencies: vec![usd(), rub(), CurrencyCode::new("KZT")],
        ..PaymentMethod::default()
    };
    let mut writer = CsvWriter::new(export_tables::PAYMENT_METHODS.columns);
    writer.append(&export_tables::row(&method)).unwrap();
    assert!(String::from_utf8(writer.data()).unwrap().contains("\"USD,RUB,KZT\""));
    let row = methods(&method);
    assert_eq!(row["group_id"], method.group_id.unwrap().uuid_string());
    assert_eq!(row["sort"], "3");
    assert_eq!(row["other_currencies"], "USD,RUB,KZT");
}

/// Someone else's card travels with whose it is and the category of transfers from it.
#[test]
fn someoneElsesCardRoundTrips() {
    let person = Uuid::new_v4();
    let category = Uuid::new_v4();
    let method = PaymentMethod {
        name: "Карта папы".into(),
        borrowed: Some(BorrowedCardTerms { person_id: Some(person), income_category_id: Some(category) }),
        ..PaymentMethod::default()
    };
    let row = methods(&method);
    assert_eq!(row["borrowed"], "true");
    assert_eq!(row["borrowed_person_id"], person.uuid_string());
    assert_eq!(row["borrowed_income_category_id"], category.uuid_string());
    let own = methods(&named("Моя"));
    assert_eq!(own["borrowed"], "false");
    assert_eq!(own["borrowed_person_id"], "");
}

#[test]
fn placeRoundTrips() {
    let place = Place { name: "Кафе, у дома".into(), archived: true, ..Place::default() };
    let row = read(export_tables::PLACES, &place);
    assert_eq!(row["name"], "Кафе, у дома");
    assert_eq!(row["archived"], "true");
}

#[test]
fn eventRoundTrips() {
    let event = Event {
        name: "Новый год".into(),
        kind: EventKind::NewYear,
        start_date: DateOnly::new(2026, 12, 31),
        end_date: DateOnly::new(2027, 1, 8),
        budget_e4: Some(AmountE4::whole(20_000)),
        recurring_yearly: true,
        series_id: Some(Uuid::new_v4()),
        ..Event::default()
    };
    let row = read(export_tables::EVENTS, &event);
    assert_eq!(row["kind"], "new_year");
    assert_eq!(row["start_date"], "2026-12-31");
    assert_eq!(row["end_date"], "2027-01-08");
    assert_eq!(row["budget"], "20000");
    assert_eq!(row["recurring_yearly"], "true");
}

fn category(name: &str) -> Category {
    Category { kind: CategoryKind::Expense, name: name.into(), ..Category::default() }
}

#[test]
fn categoryRoundTrips() {
    let row = read(export_tables::CATEGORIES, &Category { sort: 3, ..category("Food out / Еда вне дома") });
    assert_eq!(row["name"], "Food out / Еда вне дома");
    assert_eq!(row["sort"], "3");
    assert_eq!(row["quality"], "");
    assert_eq!(row["system_role"], "");
    assert_eq!(row["essential"], "");
}

/// A category marked essential or not says so; one that follows its parent leaves it empty.
#[test]
fn theEssentialMarkOfACategoryRoundTrips() {
    let yes = Category { essential: Some(true), ..category("Продукты") };
    let no = Category { essential: Some(false), ..category("Кафе") };
    assert_eq!(read(export_tables::CATEGORIES, &yes)["essential"], "true");
    assert_eq!(read(export_tables::CATEGORIES, &no)["essential"], "false");
}

#[test]
fn theCushionMarkOfAnAccountRoundTrips() {
    let cushion = PaymentMethod {
        name: "Накопительный".into(),
        kind: PaymentMethodKind::Account,
        cushion: true,
        ..PaymentMethod::default()
    };
    assert_eq!(methods(&cushion)["cushion"], "true");
    assert_eq!(methods(&named("Карта"))["cushion"], "false");
}

#[test]
fn assetRoundTrips() {
    let asset = Asset {
        name: "Машина, «Шкода»".into(),
        kind: AssetKind::Vehicle,
        currency: eur(),
        note: Some("куплена\nв кредит".into()),
        disposed_on: Some(DateOnly::new(2027, 3, 1)),
        sort: 2,
        ..Asset::default()
    };
    let row = read(export_tables::ASSETS, &asset);
    assert_eq!(row["id"], asset.id.uuid_string());
    assert_eq!(row["name"], "Машина, «Шкода»");
    assert_eq!(row["kind"], "vehicle");
    assert_eq!(row["currency"], "EUR");
    assert_eq!(row["note"], "куплена\nв кредит");
    assert_eq!(row["disposed_on"], "2027-03-01");
    assert_eq!(row["sort"], "2");
    let kept = read(export_tables::ASSETS, &Asset { name: "Ноутбук".into(), ..Asset::default() });
    assert_eq!(kept["kind"], "other");
    assert_eq!(kept["currency"], "RUB");
    assert_eq!(kept["note"], "");
    assert_eq!(kept["disposed_on"], "");
    assert_eq!(kept["purchased_on"], "");
    assert_eq!(kept["purchase_price"], "");
}

/// The day and the price of a purchase go out as a day and a decimal string with a point.
#[test]
fn thePurchaseOfAnAssetRoundTrips() {
    let asset = Asset {
        name: "Квартира".into(),
        kind: AssetKind::Realty,
        purchased_on: Some(DateOnly::new(2019, 6, 14)),
        purchase_price_e4: Some(AmountE4::new(65_000_005_000)),
        ..Asset::default()
    };
    let row = read(export_tables::ASSETS, &asset);
    assert_eq!(row["purchased_on"], "2019-06-14");
    assert_eq!(row["purchase_price"], "6500000.5");
    let day_only =
        Asset { name: "Велосипед".into(), purchased_on: Some(DateOnly::new(2020, 1, 2)), ..Asset::default() };
    let half = read(export_tables::ASSETS, &day_only);
    assert_eq!(half["purchased_on"], "2020-01-02");
    assert_eq!(half["purchase_price"], "");
}

fn loan(name: &str) -> Debt {
    Debt { direction: DebtDirection::IOwe, type_: DebtType::Loan, name: name.into(), ..Debt::default() }
}

/// The day a loan was taken out and what was borrowed go out last; empty when not said.
#[test]
fn theOpeningOfALoanRoundTrips() {
    let debt = Debt {
        opened_on: Some(DateOnly::new(2018, 3, 1)),
        original_amount_e4: Some(AmountE4::whole(4_200_000)),
        ..loan("Ипотека")
    };
    let row = read(export_tables::DEBTS, &debt);
    assert_eq!(row["opened_on"], "2018-03-01");
    assert_eq!(row["original_amount"], "4200000");
    let plain = read(export_tables::DEBTS, &loan("L"));
    assert_eq!(plain["opened_on"], "");
    assert_eq!(plain["original_amount"], "");
}

#[test]
fn assetValuationRoundTrips() {
    let valuation = AssetValuation {
        asset_id: Uuid::new_v4(),
        day: DateOnly::new(2026, 10, 31),
        value_e4: AmountE4::new(12_345_678_900),
        note: Some("оценка дилера".into()),
        ..AssetValuation::default()
    };
    let row = read(export_tables::ASSET_VALUATIONS, &valuation);
    assert_eq!(row["id"], valuation.id.uuid_string());
    assert_eq!(row["asset_id"], valuation.asset_id.uuid_string());
    assert_eq!(row["day"], "2026-10-31");
    assert_eq!(row["value"], "1234567.89");
    assert_eq!(row["note"], "оценка дилера");
}

#[test]
fn systemCategoryRoundTrips() {
    let system = Category {
        quality: Some(Quality::Neutral),
        system_role: Some(SystemRole::Unknown),
        ..category("Unknown / Не помню")
    };
    let row = read(export_tables::CATEGORIES, &system);
    assert_eq!(row["system_role"], "unknown");
    assert_eq!(row["quality"], "neutral");
}

#[test]
fn templateRoundTrips() {
    let template = Template {
        text: "такси, 300".into(),
        category_id: Some(Uuid::new_v4()),
        amount_e4: Some(AmountE4::whole(300)),
        currency: Some(rub()),
        pinned: true,
        use_count: 42,
        ..Template::default()
    };
    let row = read(export_tables::TEMPLATES, &template);
    assert_eq!(row["text"], "такси, 300");
    assert_eq!(row["pinned"], "true");
    assert_eq!(row["use_count"], "42");
    assert_eq!(row["archived"], "false");
    let archived = Template { archived: true, ..template };
    assert_eq!(read(export_tables::TEMPLATES, &archived)["archived"], "true");
}

#[test]
fn goalRoundTrips() {
    let goal = Goal {
        name: "Отпуск".into(),
        target_e4: AmountE4::whole(100_000),
        target_date: Some(DateOnly::new(2026, 12, 1)),
        monthly_plan_e4: Some(AmountE4::whole(10_000)),
        subcategory_id: Some(Uuid::new_v4()),
        ..Goal::default()
    };
    let row = read(export_tables::GOALS, &goal);
    assert_eq!(row["target"], "100000");
    assert_eq!(row["target_date"], "2026-12-01");
    assert_eq!(row["monthly_plan"], "10000");
    assert_eq!(row["currency"], "RUB");
    let in_dollars =
        Goal { name: "Trip".into(), target_e4: AmountE4::whole(2_000), currency: usd(), ..Goal::default() };
    let again = read(export_tables::GOALS, &in_dollars);
    assert_eq!(again["currency"], "USD");
    assert_eq!(again["why_note"], "");
    let why = Goal {
        name: "Море".into(),
        target_e4: AmountE4::whole(1),
        why_note: Some("всей семьёй, \"в июле\"".into()),
        ..Goal::default()
    };
    assert_eq!(read(export_tables::GOALS, &why)["why_note"], "всей семьёй, \"в июле\"");
}

#[test]
fn habitTablesRoundTrip() {
    assert_eq!(export_tables::HABIT_BADGES.columns, ["key", "kind", "period", "earned_on", "earned_at"]);
    assert_eq!(export_tables::NO_SPEND_DAYS.columns, ["day", "marked_at"]);
    let instant = Instant::from_seconds(1_800_000_000);
    let badge = HabitBadge {
        kind_text: "entry7".into(),
        period: "2026-11-02".into(),
        earned_on: DateOnly::new(2026, 11, 8),
        earned_at: instant,
    };
    let row = read(export_tables::HABIT_BADGES, &badge);
    assert_eq!(row["kind"], "entry7");
    assert_eq!(row["period"], "2026-11-02");
    assert_eq!(row["earned_on"], "2026-11-08");
    assert_eq!(row["earned_at"], core_csv::csv_value::instant(instant));
    let day = NoSpendDay { day: DateOnly::new(2026, 11, 3), marked_at: instant };
    assert_eq!(read(export_tables::NO_SPEND_DAYS, &day)["day"], "2026-11-03");
}

#[test]
fn debtRoundTrips() {
    let debt = Debt {
        type_: DebtType::CreditCard,
        currency: rub(),
        interest_rate: Some(dec("19.9")),
        monthly_payment_e4: Some(AmountE4::whole(5_000)),
        payment_day: Some(15),
        remind_days_before: Some(3),
        payments_are_expenses: false,
        origin: DebtOrigin::Purchase,
        loans_subcategory_id: Some(Uuid::new_v4()),
        ..loan("Card, \"main\"")
    };
    let row = read(export_tables::DEBTS, &debt);
    assert_eq!(row["direction"], "i_owe");
    assert_eq!(row["type"], "credit_card");
    assert_eq!(row["interest_rate"], "19.9");
    assert_eq!(row["payment_day"], "15");
    assert_eq!(row["payments_are_expenses"], "false");
    assert_eq!(row["origin"], "purchase");
    assert_eq!(row["note"], "");
}

fn entry(amount: AmountE4, kind: DebtEntryKind) -> DebtEntry {
    DebtEntry { debt_id: Uuid::new_v4(), amount_e4: amount, kind, ..DebtEntry::default() }
}

#[test]
fn debtEntryRoundTrips() {
    let debt_entry = DebtEntry {
        group_name: Some("Ремонт, кухня".into()),
        date: Some(DateOnly::new(2026, 1, 5)),
        description: Some("первый взнос".into()),
        full_amount_e4: Some(AmountE4::whole(200_000)),
        share: Some(dec("0.5")),
        transaction_id: Some(Uuid::new_v4()),
        ..entry(AmountE4::new(-1_000_000), DebtEntryKind::Payment)
    };
    let row = read(export_tables::DEBT_ENTRIES, &debt_entry);
    assert_eq!(row["group_name"], "Ремонт, кухня");
    assert_eq!(row["full_amount"], "200000");
    assert_eq!(row["share"], "0.5");
    assert_eq!(row["amount"], "-100");
    assert_eq!(row["kind"], "payment");
    for column in ["payment_method_id", "occurred_at", "account_currency", "account_amount"] {
        assert_eq!(row[column], "", "{column} is not empty");
    }
}

/// «В этом месяце больше платежей не будет» comes after every column older than it, and only the
/// tranche and the early repayment after it.
#[test]
fn aPaymentThatClosesItsTermSaysSoInTheLastColumn() {
    let columns = export_tables::DEBT_ENTRIES.columns;
    assert_eq!(&columns[columns.len() - 3..], ["closes_term", "tranche", "prepay"]);
    let closing = DebtEntry { closes_term: true, ..entry(AmountE4::whole(-4_000), DebtEntryKind::Payment) };
    let plain = entry(AmountE4::whole(1_000), DebtEntryKind::Borrowed);
    assert_eq!(read(export_tables::DEBT_ENTRIES, &closing)["closes_term"], "true");
    assert_eq!(read(export_tables::DEBT_ENTRIES, &plain)["closes_term"], "false");
}

/// Money borrowed through the journal alone: the account it went into, when, and what the account
/// moved in its own currency.
#[test]
fn aCashLineOfADebtJournalRoundTripsItsAccount() {
    let debt_entry = DebtEntry {
        date: Some(DateOnly::new(2026, 9, 1)),
        payment_method_id: Some(Uuid::new_v4()),
        occurred_at: Some(utc(2026, 9, 1, 9, 15, 0)),
        account_currency: Some(CurrencyCode::new("KZT")),
        account_amount_e4: Some(AmountE4::whole(520_000)),
        ..entry(AmountE4::whole(1_000), DebtEntryKind::Borrowed)
    };
    let row = read(export_tables::DEBT_ENTRIES, &debt_entry);
    assert_eq!(row["payment_method_id"], debt_entry.payment_method_id.unwrap().uuid_string());
    assert_eq!(row["occurred_at"], "2026-09-01T09:15:00Z");
    assert_eq!(row["account_currency"], "KZT");
    assert_eq!(row["account_amount"], "520000");
}

/// A tranche of a loan says so in the last column of the journal.
#[test]
fn aTrancheSaysSoInTheLastColumn() {
    let tranche = DebtEntry {
        date: Some(DateOnly::new(2027, 2, 1)),
        tranche: true,
        ..entry(AmountE4::whole(150_000), DebtEntryKind::Adjustment)
    };
    let row = read(export_tables::DEBT_ENTRIES, &tranche);
    assert_eq!(row["tranche"], "true");
    assert_eq!(row["closes_term"], "false");
    assert_eq!(
        read(export_tables::DEBT_ENTRIES, &entry(AmountE4::whole(1_000), DebtEntryKind::Borrowed))["tranche"],
        "false"
    );
}

/// The terms of an education loan: interest day by day, the grace period, the months of the main
/// schedule; a plain debt leaves them empty and says it charges no interest.
#[test]
fn theTermsOfALoanRoundTrip() {
    let education = Debt {
        interest_rate: Some(Decimal::from(3)),
        payment_day: Some(5),
        accrues_interest: true,
        grace: Some(DebtGrace {
            main_from: DateOnly::new(2029, 3, 1),
            payment: GracePayment::Fixed(AmountE4::new(12_345_678)),
        }),
        repay_months: Some(120),
        ..loan("Образовательный")
    };
    let row = read(export_tables::DEBTS, &education);
    assert_eq!(row["accrues_interest"], "true");
    assert_eq!(row["main_from"], "2029-03-01");
    assert_eq!(row["grace_kind"], "fixed");
    assert_eq!(row["grace_payment"], "1234.5678");
    assert_eq!(row["repay_months"], "120");
    let on_interest = Debt {
        grace: Some(DebtGrace { main_from: DateOnly::new(2029, 3, 1), payment: GracePayment::Interest }),
        ..education
    };
    let interest = read(export_tables::DEBTS, &on_interest);
    assert_eq!(interest["grace_kind"], "interest");
    assert_eq!(interest["grace_payment"], "");
    let plain = read(export_tables::DEBTS, &Debt { type_: DebtType::Personal, ..loan("Аня") });
    assert_eq!(plain["accrues_interest"], "false");
    for column in ["main_from", "grace_kind", "grace_payment", "repay_months"] {
        assert_eq!(plain[column], "", "{column} is not empty");
    }
}

/// The interest of a deposit: the rate as a decimal with a dot, the period, the day, the account
/// it is paid to and the term; an account without interest leaves them empty.
#[test]
fn theInterestOfAnAccountRoundTrips() {
    let payout = Uuid::new_v4();
    let deposit = PaymentMethod {
        name: "Вклад".into(),
        kind: PaymentMethodKind::Account,
        interest: Some(DepositTerms {
            rate: dec("16.5"),
            period: InterestPeriod::Monthly,
            day: Some(31),
            payout_account_id: Some(payout),
            opened_on: Some(DateOnly::new(2026, 10, 1)),
            ends_on: Some(DateOnly::new(2027, 4, 1)),
            ..DepositTerms::default()
        }),
        ..PaymentMethod::default()
    };
    let row = methods(&deposit);
    assert_eq!(row["interest_rate"], "16.5");
    assert_eq!(row["interest_period"], "monthly");
    assert_eq!(row["interest_day"], "31");
    assert_eq!(row["interest_account_id"], payout.uuid_string());
    assert_eq!(row["deposit_opened_on"], "2026-10-01");
    assert_eq!(row["deposit_ends_on"], "2027-04-01");
    let at_end = PaymentMethod {
        interest: Some(DepositTerms {
            rate: Decimal::from(18),
            period: InterestPeriod::AtEnd,
            ends_on: Some(DateOnly::new(2027, 4, 1)),
            ..DepositTerms::default()
        }),
        ..deposit
    };
    assert_eq!(methods(&at_end)["interest_period"], "end");
    let plain = methods(&named("Карта"));
    for column in [
        "interest_rate",
        "interest_period",
        "interest_day",
        "interest_account_id",
        "deposit_opened_on",
        "deposit_ends_on",
    ] {
        assert_eq!(plain[column], "", "{column} is not empty");
    }
}

#[test]
fn rateRoundTripsWithoutAnIdColumn() {
    let rate = Rate {
        date: DateOnly::new(2026, 9, 17),
        currency: usd(),
        rub_per_unit: dec("92.3456"),
        nominal: 1,
        source: RateSource::Cbr,
        fetched_at: Some(utc(2026, 9, 17, 14, 3, 0)),
    };
    assert!(!export_tables::RATES.columns.contains(&"id"));
    let row = read(export_tables::RATES, &rate);
    assert_eq!(row["currency"], "USD");
    assert_eq!(row["rub_per_unit"], "92.3456");
    assert_eq!(row["nominal"], "1");
    assert_eq!(row["source"], "cbr");
    assert_eq!(row["fetched_at"], "2026-09-17T14:03:00Z");
}

#[test]
fn scheduledPaymentRoundTrips() {
    let payment = ScheduledPayment {
        name: "Кино, «плюс»".into(),
        kind: ScheduledKind::Subscription,
        amount_e4: AmountE4::new(4_999_000),
        currency: usd(),
        category_id: Some(Uuid::new_v4()),
        payment_method_id: Some(Uuid::new_v4()),
        for_whom: ForWhom::Partner,
        for_person_id: Some(Uuid::new_v4()),
        reimbursable: true,
        debtor_person_id: Some(Uuid::new_v4()),
        reimbursement_amount_e4: Some(AmountE4::new(2_500_000)),
        reimbursement_currency: Some(rub()),
        freq: Frequency::Yearly,
        interval: 2,
        day: Some(15),
        month: Some(3),
        next_date: Some(DateOnly::new(2026, 3, 15)),
        end_date: Some(DateOnly::new(2030, 1, 1)),
        trial_end: Some(DateOnly::new(2026, 2, 1)),
        cancel_url: Some("https://example.com/cancel?a=1,b=\"2\"".into()),
        remind_days_before: Some(3),
        active: false,
        ..ScheduledPayment::default()
    };
    let row = read(export_tables::SCHEDULED_PAYMENTS, &payment);
    let id = |value: Option<Uuid>| value.unwrap().uuid_string();
    assert_eq!(row["id"], payment.id.uuid_string());
    assert_eq!(row["name"], "Кино, «плюс»");
    assert_eq!(row["kind"], "subscription");
    assert_eq!(row["amount"], "499.9");
    assert_eq!(row["currency"], "USD");
    assert_eq!(row["category_id"], id(payment.category_id));
    assert_eq!(row["payment_method_id"], id(payment.payment_method_id));
    assert_eq!(row["for_whom"], "partner");
    assert_eq!(row["for_person_id"], id(payment.for_person_id));
    assert_eq!(row["reimbursable"], "true");
    assert_eq!(row["debtor_person_id"], id(payment.debtor_person_id));
    assert_eq!(row["reimbursement_amount"], "250");
    assert_eq!(row["reimbursement_currency"], "RUB");
    assert_eq!(row["freq"], "yearly");
    assert_eq!(row["interval"], "2");
    assert_eq!(row["day"], "15");
    assert_eq!(row["month"], "3");
    assert_eq!(row["next_date"], "2026-03-15");
    assert_eq!(row["end_date"], "2030-01-01");
    assert_eq!(row["trial_end"], "2026-02-01");
    assert_eq!(row["cancel_url"], "https://example.com/cancel?a=1,b=\"2\"");
    assert_eq!(row["remind_days_before"], "3");
    assert_eq!(row["active"], "false");
}

#[test]
fn aBareScheduledPaymentLeavesItsOptionalCellsEmpty() {
    let payment =
        ScheduledPayment { name: "Rent".into(), amount_e4: AmountE4::whole(50_000), ..ScheduledPayment::default() };
    let row = read(export_tables::SCHEDULED_PAYMENTS, &payment);
    assert_eq!(row["kind"], "bill");
    assert_eq!(row["freq"], "monthly");
    assert_eq!(row["interval"], "1");
    assert_eq!(row["active"], "true");
    for column in [
        "category_id",
        "reimbursement_amount",
        "reimbursement_currency",
        "day",
        "month",
        "next_date",
        "cancel_url",
        "remind_days_before",
    ] {
        assert_eq!(row[column], "", "{column} is not empty");
    }
}

#[test]
fn subscriptionPriceRoundTrips() {
    let price = SubscriptionPrice {
        payment_id: Uuid::new_v4(),
        date: DateOnly::new(2026, 10, 1),
        amount_e4: AmountE4::new(5_990_000),
        ..SubscriptionPrice::default()
    };
    let row = read(export_tables::SUBSCRIPTION_PRICES, &price);
    assert_eq!(row["id"], price.id.uuid_string());
    assert_eq!(row["payment_id"], price.payment_id.uuid_string());
    assert_eq!(row["date"], "2026-10-01");
    assert_eq!(row["amount"], "599");
}

#[test]
fn expectedIncomeRoundTrips() {
    let income = ExpectedIncome {
        name: "Проект, аванс".into(),
        category_id: Some(Uuid::new_v4()),
        person_id: Some(Uuid::new_v4()),
        kind: ExpectedIncomeKind::OneOff,
        total_e4: AmountE4::new(1_500_005_000),
        currency: eur(),
        due_date: Some(DateOnly::new(2026, 11, 30)),
        parts_expected: 2,
        closed: true,
        ..ExpectedIncome::default()
    };
    let row = read(export_tables::EXPECTED_INCOME, &income);
    assert_eq!(row["name"], "Проект, аванс");
    assert_eq!(row["category_id"], income.category_id.unwrap().uuid_string());
    assert_eq!(row["person_id"], income.person_id.unwrap().uuid_string());
    assert_eq!(row["kind"], "one_off");
    assert_eq!(row["total"], "150000.5");
    assert_eq!(row["currency"], "EUR");
    assert_eq!(row["due_date"], "2026-11-30");
    assert_eq!(row["freq"], "");
    assert_eq!(row["day"], "");
    assert_eq!(row["parts_expected"], "2");
    assert_eq!(row["closed"], "true");
    let recurring = ExpectedIncome {
        name: "Help".into(),
        kind: ExpectedIncomeKind::Recurring,
        total_e4: AmountE4::whole(20_000),
        freq: Some(Frequency::Monthly),
        day: Some(5),
        ..ExpectedIncome::default()
    };
    let again = read(export_tables::EXPECTED_INCOME, &recurring);
    assert_eq!(again["kind"], "recurring");
    assert_eq!(again["freq"], "monthly");
    assert_eq!(again["day"], "5");
    assert_eq!(again["closed"], "false");
}

#[test]
fn budgetRoundTripsWithItsStartMonthLast() {
    assert_eq!(
        export_tables::BUDGETS.columns,
        ["id", "scope", "category_id", "for_whom", "amount", "rollover", "start_month"]
    );
    let budget = Budget {
        scope: BudgetScope::ForWhom,
        for_whom: Some(ForWhom::Friends),
        amount_e4: AmountE4::new(150_000_000),
        rollover: true,
        start_month: Some(MonthKey::new(2026, 9)),
        ..Budget::default()
    };
    let row = read(export_tables::BUDGETS, &budget);
    assert_eq!(row["scope"], "for_whom");
    assert_eq!(row["category_id"], "");
    assert_eq!(row["for_whom"], "friends");
    assert_eq!(row["amount"], "15000");
    assert_eq!(row["rollover"], "true");
    assert_eq!(row["start_month"], "2026-09");
    // A limit made before limits had a start month has none.
    let old = Budget { scope: BudgetScope::BadTotal, amount_e4: AmountE4::whole(5_000), ..Budget::default() };
    let again = read(export_tables::BUDGETS, &old);
    assert_eq!(again["scope"], "bad_total");
    assert_eq!(again["for_whom"], "");
    assert_eq!(again["rollover"], "false");
    assert_eq!(again["start_month"], "");
}

#[test]
fn reconciliationRoundTripsWithItsInstantAndBreakdownLast() {
    assert_eq!(
        export_tables::RECONCILIATIONS.columns,
        [
            "id",
            "date",
            "actual_total_rub",
            "expected_total_rub",
            "difference",
            "transaction_id",
            "reconciled_at",
            "breakdown",
            "kind",
            "origin",
            "time_zone",
        ]
    );
    let reconciliation = Reconciliation {
        date: DateOnly::new(2026, 9, 17),
        reconciled_at: Some(utc(2026, 9, 17, 6, 30, 5)),
        actual_total_rub_e4: AmountE4::new(1_234_567_890),
        expected_total_rub_e4: Some(AmountE4::new(1_234_580_235)),
        difference_e4: Some(AmountE4::new(-12_345)),
        transaction_id: Some(Uuid::new_v4()),
        breakdown: vec![
            ReconciliationAmount {
                currency: usd(),
                amount_e4: AmountE4::whole(1_000),
                rub_per_unit: Some(dec("81.43")),
                rub_e4: AmountE4::whole(81_430),
            },
            ReconciliationAmount {
                currency: rub(),
                amount_e4: AmountE4::whole(5_000),
                rub_per_unit: None,
                rub_e4: AmountE4::whole(5_000),
            },
        ],
        ..Reconciliation::default()
    };
    let row = read(export_tables::RECONCILIATIONS, &reconciliation);
    assert_eq!(row["date"], "2026-09-17");
    assert_eq!(row["actual_total_rub"], "123456.789");
    assert_eq!(row["expected_total_rub"], "123458.0235");
    assert_eq!(row["difference"], "-1.2345");
    assert_eq!(row["transaction_id"], reconciliation.transaction_id.unwrap().uuid_string());
    assert_eq!(row["reconciled_at"], "2026-09-17T06:30:05Z");
    assert_eq!(
        row["breakdown"],
        concat!(
            r#"[{"amount_e4":10000000,"currency":"USD","rub_e4":814300000,"rub_per_unit":"81.43"},"#,
            r#"{"amount_e4":50000000,"currency":"RUB","rub_e4":50000000,"rub_per_unit":null}]"#
        )
    );
    assert_eq!(core_csv::reconciliation_breakdown::amounts(Some(&row["breakdown"])), reconciliation.breakdown);
    assert_eq!(row["kind"], "total");
}

/// The starting point has nothing to compare with, and one made before a reconciliation kept its
/// instant has none.
#[test]
fn theStartingPointLeavesItsOptionalCellsEmpty() {
    let start = Reconciliation {
        date: DateOnly::new(2026, 1, 1),
        actual_total_rub_e4: AmountE4::whole(100_000),
        ..Reconciliation::default()
    };
    let row = read(export_tables::RECONCILIATIONS, &start);
    assert_eq!(row["actual_total_rub"], "100000");
    for column in ["expected_total_rub", "difference", "transaction_id", "reconciled_at", "breakdown"] {
        assert_eq!(row[column], "", "{column} is not empty");
    }
}

#[test]
fn anAccountGroupRoundTrips() {
    let group = AccountGroup {
        name: "Казахстан, «KZ»".into(),
        in_summary: false,
        sort: 2,
        archived: true,
        ..AccountGroup::default()
    };
    let row = read(export_tables::ACCOUNT_GROUPS, &group);
    assert_eq!(row["id"], group.id.uuid_string());
    assert_eq!(row["name"], "Казахстан, «KZ»");
    assert_eq!(row["in_summary"], "false");
    assert_eq!(row["sort"], "2");
    assert_eq!(row["archived"], "true");
}

#[test]
fn aTransferRoundTrips() {
    let occurred_at = utc(2026, 9, 10, 12, 0, 0);
    let transfer = Transfer {
        occurred_at,
        from_account_id: Uuid::new_v4(),
        from_currency: rub(),
        from_amount_e4: AmountE4::whole(10_000),
        to_account_id: Uuid::new_v4(),
        to_currency: CurrencyCode::new("KZT"),
        to_amount_e4: AmountE4::new(562_345_678),
        note: Some("обмен, «наличные»".into()),
        created_at: occurred_at,
        updated_at: occurred_at,
        ..Transfer::default()
    };
    let row = read(export_tables::TRANSFERS, &transfer);
    assert_eq!(row["id"], transfer.id.uuid_string());
    assert_eq!(row["occurred_at"], "2026-09-10T12:00:00Z");
    assert_eq!(row["from_payment_method_id"], transfer.from_account_id.uuid_string());
    assert_eq!(row["from_currency"], "RUB");
    assert_eq!(row["from_amount"], "10000");
    assert_eq!(row["to_payment_method_id"], transfer.to_account_id.uuid_string());
    assert_eq!(row["to_currency"], "KZT");
    assert_eq!(row["to_amount"], "56234.5678");
    assert_eq!(row["note"], "обмен, «наличные»");
    assert_eq!(row["created_at"], "2026-09-10T12:00:00Z");
    assert_eq!(row["updated_at"], "2026-09-10T12:00:00Z");
}

/// The first count of an account and currency has nothing to compare with.
#[test]
fn aReconciledBalanceRoundTrips() {
    let start = ReconciledBalance {
        reconciliation_id: Uuid::new_v4(),
        account_id: Uuid::new_v4(),
        currency: usd(),
        actual_e4: AmountE4::new(12_345_000),
        ..ReconciledBalance::default()
    };
    let first = read(export_tables::RECONCILIATION_BALANCES, &start);
    assert_eq!(first["id"], start.id.uuid_string());
    assert_eq!(first["reconciliation_id"], start.reconciliation_id.uuid_string());
    assert_eq!(first["payment_method_id"], start.account_id.uuid_string());
    assert_eq!(first["currency"], "USD");
    assert_eq!(first["actual"], "1234.5");
    for column in ["expected", "difference", "transaction_id"] {
        assert_eq!(first[column], "", "{column} is not empty");
    }
    let later = ReconciledBalance {
        reconciliation_id: Uuid::new_v4(),
        account_id: Uuid::new_v4(),
        currency: rub(),
        actual_e4: AmountE4::whole(9_650),
        expected_e4: Some(AmountE4::whole(10_000)),
        difference_e4: Some(AmountE4::whole(-350)),
        transaction_id: Some(Uuid::new_v4()),
        ..ReconciledBalance::default()
    };
    let row = read(export_tables::RECONCILIATION_BALANCES, &later);
    assert_eq!(row["expected"], "10000");
    assert_eq!(row["difference"], "-350");
    assert_eq!(row["transaction_id"], later.transaction_id.unwrap().uuid_string());
}

#[test]
fn aReconciliationOfAccountsSaysItsKind() {
    let sheet = Reconciliation {
        date: DateOnly::new(2026, 9, 20),
        reconciled_at: Some(Instant::from_seconds(1_789_900_000)),
        actual_total_rub_e4: AmountE4::ZERO,
        kind: ReconciliationKind::Accounts,
        ..Reconciliation::default()
    };
    assert_eq!(read(export_tables::RECONCILIATIONS, &sheet)["kind"], "accounts");
}

/// A card with other names, and its rules: a percent is a decimal string with a dot, an empty
/// month is «always», an empty category «everything else».
#[test]
fn aCardAndARule() {
    let account = Uuid::new_v4();
    let card = PaymentCard {
        account_id: account,
        name: "Visa, «зарплатная»".into(),
        aliases: vec!["Зарплатная".into(), "visa 1234".into()],
        sort: 3,
        archived: true,
        ..PaymentCard::default()
    };
    let row = read(export_tables::CARDS, &card);
    assert_eq!(row["id"], card.id.uuid_string());
    assert_eq!(row["payment_method_id"], account.uuid_string());
    assert_eq!(row["name"], "Visa, «зарплатная»");
    assert_eq!(row["aliases"], "Зарплатная\nvisa 1234");
    assert_eq!(row["sort"], "3");
    assert_eq!(row["archived"], "true");
    let rule = |percent: i64| CashbackRule {
        account_id: account,
        percent: CashbackPercent::from_e4(percent).unwrap(),
        ..CashbackRule::default()
    };
    let always = CashbackRule { card_id: Some(card.id), ..rule(15_000) };
    let first = read(export_tables::CASHBACK_RULES, &always);
    assert_eq!(first["id"], always.id.uuid_string());
    assert_eq!(first["payment_method_id"], account.uuid_string());
    assert_eq!(first["card_id"], card.id.uuid_string());
    assert_eq!(first["category_id"], "");
    assert_eq!(first["month"], "");
    assert_eq!(first["percent"], "1.5");
    let category = Uuid::new_v4();
    let september = CashbackRule { category_id: Some(category), month: Some(MonthKey::new(2026, 9)), ..rule(333_333) };
    let second = read(export_tables::CASHBACK_RULES, &september);
    assert_eq!(second["card_id"], "");
    assert_eq!(second["category_id"], category.uuid_string());
    assert_eq!(second["month"], "2026-09");
    assert_eq!(second["percent"], "33.3333");
    assert_eq!(read(export_tables::CASHBACK_RULES, &rule(7_500))["percent"], "0.75");
}

/// The card of an operation and the cashback typed for it, in the currency that moved; an
/// operation without them leaves the three cells empty.
#[test]
fn theCashbackOfAnOperation() {
    let card = Uuid::new_v4();
    let purchase = Transaction {
        kind: TransactionKind::Expense,
        occurred_at: Instant::from_seconds(1_789_900_000),
        amount_e4: AmountE4::whole(1_500),
        payment_method_id: Some(Uuid::new_v4()),
        card_id: Some(card),
        cashback: Some(core_kit::Money::new(AmountE4::whole(45), rub())),
        ..Transaction::default()
    };
    let row = read(export_tables::TRANSACTIONS, &purchase);
    assert_eq!(row["card_id"], card.uuid_string());
    assert_eq!(row["cashback_currency"], "RUB");
    assert_eq!(row["cashback"], "45");
    let plain = Transaction {
        kind: TransactionKind::Expense,
        occurred_at: Instant::from_seconds(1_789_900_000),
        amount_e4: AmountE4::whole(10),
        ..Transaction::default()
    };
    let empty = read(export_tables::TRANSACTIONS, &plain);
    for column in ["card_id", "cashback_currency", "cashback"] {
        assert_eq!(empty[column], "", "{column} is not empty");
    }
}

/// A later count that records says `true`, one that keeps says `false`, a starting point says
/// nothing.
#[test]
fn recordsDifferenceIsTrueFalseOrEmpty() {
    let cell = |mode: Option<bool>| {
        let count = ReconciledBalance {
            reconciliation_id: Uuid::new_v4(),
            account_id: Uuid::new_v4(),
            currency: rub(),
            actual_e4: AmountE4::whole(100),
            expected_e4: mode.map(|_| AmountE4::whole(90)),
            difference_e4: mode.map(|_| AmountE4::whole(10)),
            records_difference: mode,
            ..ReconciledBalance::default()
        };
        read(export_tables::RECONCILIATION_BALANCES, &count)["records_difference"].clone()
    };
    assert_eq!(cell(Some(true)), "true");
    assert_eq!(cell(Some(false)), "false");
    assert_eq!(cell(None), "");
    assert_eq!(core_csv::csv_value::bool_opt(None), "");
    assert_eq!(core_csv::csv_value::bool_opt(Some(true)), "true");
}

/// Where starting balances came from is the raw value of the origin; a count of a sheet has none.
#[test]
fn originIsItsRawValue() {
    for origin in ReconciliationOrigin::ALL {
        let opening = Reconciliation {
            date: DateOnly::new(2026, 9, 20),
            reconciled_at: Some(Instant::from_seconds(1_789_900_000)),
            kind: ReconciliationKind::Opening,
            origin: Some(*origin),
            ..Reconciliation::default()
        };
        assert_eq!(read(export_tables::RECONCILIATIONS, &opening)["origin"], origin.raw_value());
    }
    assert_eq!(
        ReconciliationOrigin::ALL.iter().map(|o| o.raw_value()).collect::<Vec<_>>(),
        ["setup", "account", "merge"]
    );
    let sheet = Reconciliation {
        date: DateOnly::new(2026, 9, 20),
        kind: ReconciliationKind::Accounts,
        ..Reconciliation::default()
    };
    assert_eq!(read(export_tables::RECONCILIATIONS, &sheet)["origin"], "");
}

/// The zone a transfer and a count were recorded in goes out as its identifier, empty for Moscow —
/// as `transactions.csv` has it.
#[test]
fn theZoneOfATransferAndOfACountRoundTrips() {
    let transfer = Transfer {
        occurred_at: Instant::from_seconds(1_796_000_000),
        from_account_id: Uuid::new_v4(),
        from_currency: rub(),
        from_amount_e4: AmountE4::whole(10_000),
        to_account_id: Uuid::new_v4(),
        to_currency: rub(),
        to_amount_e4: AmountE4::whole(10_000),
        time_zone_id: Some("Asia/Makassar".into()),
        ..Transfer::default()
    };
    assert_eq!(read(export_tables::TRANSFERS, &transfer)["time_zone"], "Asia/Makassar");
    let home = Transfer { time_zone_id: None, ..transfer };
    assert_eq!(read(export_tables::TRANSFERS, &home)["time_zone"], "");
    let count = Reconciliation {
        date: DateOnly::new(2026, 12, 1),
        reconciled_at: Some(Instant::from_seconds(1_796_000_000)),
        kind: ReconciliationKind::Accounts,
        time_zone_id: Some("Asia/Makassar".into()),
        ..Reconciliation::default()
    };
    assert_eq!(read(export_tables::RECONCILIATIONS, &count)["time_zone"], "Asia/Makassar");
    let moscow = Reconciliation { time_zone_id: None, ..count };
    assert_eq!(read(export_tables::RECONCILIATIONS, &moscow)["time_zone"], "");
}

/// A deleted debt says when, as every instant of the export; the event of a payment, the card, the
/// month a plan starts and the account an income is expected on are ids and months.
#[test]
fn deletedAtIsAnInstant() {
    let friend = Debt { type_: DebtType::Personal, currency: rub(), ..loan("Друг") };
    let deleted = Debt { deleted_at: Some(utc(2026, 9, 27, 14, 3, 0)), ..friend.clone() };
    assert_eq!(read(export_tables::DEBTS, &deleted)["deleted_at"], "2026-09-27T14:03:00Z");
    assert_eq!(read(export_tables::DEBTS, &friend)["deleted_at"], "");
    let goal = Goal {
        name: "Car".into(),
        target_e4: AmountE4::whole(100_000),
        monthly_plan_e4: Some(AmountE4::whole(10_000)),
        plan_start_month: Some(MonthKey::new(2026, 9)),
        ..Goal::default()
    };
    assert_eq!(read(export_tables::GOALS, &goal)["plan_start_month"], "2026-09");
    let card = Uuid::new_v4();
    let event = Uuid::new_v4();
    let payment = ScheduledPayment {
        name: "Rent".into(),
        kind: ScheduledKind::Bill,
        amount_e4: AmountE4::whole(50_000),
        currency: rub(),
        freq: Frequency::Monthly,
        card_id: Some(card),
        event_id: Some(event),
        ..ScheduledPayment::default()
    };
    let paid = read(export_tables::SCHEDULED_PAYMENTS, &payment);
    assert_eq!(paid["card_id"], card.uuid_string());
    assert_eq!(paid["event_id"], event.uuid_string());
    let account = Uuid::new_v4();
    let income = ExpectedIncome {
        name: "Salary".into(),
        total_e4: AmountE4::whole(100_000),
        currency: rub(),
        payment_method_id: Some(account),
        ..ExpectedIncome::default()
    };
    assert_eq!(read(export_tables::EXPECTED_INCOME, &income)["payment_method_id"], account.uuid_string());
}
