//! The columns of other applications are recognised by name and by content; rows become
//! operations; categories are paired with the book's own; the preview counts what will happen and
//! the write is one import per account.
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::migration_fixtures::{self as fixtures, COIN_KEEPER, MONEY_MANAGER, SPREADSHEET, ZENMONEY};
use core_csv::migration::migration_categories::{self, MigrationCategoryPlan, MigrationCategoryTarget};
use core_csv::migration::migration_columns::{self, MigrationMapping, MigrationRole, MigrationSourceKind};
use core_csv::migration::migration_dates::Order;
use core_csv::migration::migration_plan::{self, Disposition, PreviewLookups, WriteLookups};
use core_csv::migration::migration_rows::{self, MigrationCategoryKey, MigrationParse};
use core_csv::migration::migration_settings;
use core_csv::migration::migration_table::MigrationTable;
use core_csv::statements::statement_duplicates::{StatementDedupKey, StatementExisting, StatementManualEntry};
use core_csv::statements::statement_entry_builder::{self, StatementRubles};
use core_csv::statements::statement_model::{
    ImportedOperation, StatementMoment, StatementOperationKind, StatementStatus, StatementUnparsedReason,
};
use core_kit::kit::name_key::NameKey;
use core_kit::model::*;
use core_kit::{AmountE4, CurrencyCode, DateOnly, Decimal, Instant, Uuid};

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn key(kind: CategoryKind, parent: &str, child: Option<&str>) -> MigrationCategoryKey {
    MigrationCategoryKey::new(kind, parent, child)
}

fn rub() -> CurrencyCode {
    CurrencyCode::new("RUB")
}

fn usd() -> CurrencyCode {
    CurrencyCode::new("USD")
}

// MARK: The columns of other applications are recognised by name and by content

#[test]
fn coinKeeper() {
    let mapping = migration_columns::guess(&fixtures::table(COIN_KEEPER));
    assert_eq!(mapping.source, MigrationSourceKind::CoinKeeper);
    assert_eq!(mapping.column(MigrationRole::Date), Some(0));
    assert_eq!(mapping.column(MigrationRole::Kind), Some(1));
    assert_eq!(mapping.column(MigrationRole::From), Some(2));
    assert_eq!(mapping.column(MigrationRole::To), Some(3));
    assert_eq!(mapping.column(MigrationRole::Amount), Some(5));
    assert_eq!(mapping.column(MigrationRole::Currency), Some(6));
    assert_eq!(mapping.column(MigrationRole::Comment), Some(10));
    assert!(mapping.is_complete());
}

#[test]
fn zenmoney() {
    let mapping = migration_columns::guess(&fixtures::table(ZENMONEY));
    assert_eq!(mapping.source, MigrationSourceKind::Zenmoney);
    assert_eq!(mapping.column(MigrationRole::Date), Some(0));
    assert_eq!(mapping.column(MigrationRole::Category), Some(1));
    assert_eq!(mapping.column(MigrationRole::Payee), Some(2));
    assert_eq!(mapping.column(MigrationRole::Account), Some(4));
    assert_eq!(mapping.column(MigrationRole::Expense), Some(5));
    assert_eq!(mapping.column(MigrationRole::IncomeAccount), Some(7));
    assert_eq!(mapping.column(MigrationRole::Income), Some(8));
    assert_eq!(mapping.column(MigrationRole::IncomeCurrency), Some(9));
}

#[test]
fn moneyManager() {
    let mapping = migration_columns::guess(&fixtures::table(MONEY_MANAGER));
    assert_eq!(mapping.source, MigrationSourceKind::MoneyManager);
    assert_eq!(mapping.column(MigrationRole::Date), Some(0));
    assert_eq!(mapping.column(MigrationRole::Account), Some(1));
    assert_eq!(mapping.column(MigrationRole::Category), Some(2));
    assert_eq!(mapping.column(MigrationRole::Subcategory), Some(3));
    assert_eq!(mapping.column(MigrationRole::Description), Some(4));
    assert_eq!(mapping.column(MigrationRole::Kind), Some(6));
    assert_eq!(mapping.column(MigrationRole::Amount), Some(8));
    assert_eq!(mapping.date_order, Order::MonthFirst);
}

#[test]
fn columnsWithoutKnownNamesAreFoundByContent() {
    let table = MigrationTable::new(
        strings(&["Когда", "Что", "Сколько"]),
        vec![strings(&["01.02.2024", "Кофе", "-350"]), strings(&["02.02.2024", "Чай", "-120,50"])],
        0,
    );
    let mapping = migration_columns::guess(&table);
    assert_eq!(mapping.column(MigrationRole::Date), Some(0));
    assert_eq!(mapping.column(MigrationRole::Amount), Some(2));
    assert_eq!(mapping.source, MigrationSourceKind::Spreadsheet);
}

#[test]
fn assigningARoleTakesItFromTheOtherColumn() {
    let mut mapping = MigrationMapping {
        roles: [(0, MigrationRole::Date), (1, MigrationRole::Amount)].into_iter().collect(),
        ..MigrationMapping::default()
    };
    mapping.assign(Some(MigrationRole::Amount), 2);
    assert_eq!(mapping.column(MigrationRole::Amount), Some(2));
    assert_eq!(mapping.roles.get(&1), None);
    mapping.assign(None, 2);
    assert!(!mapping.is_complete());
}

#[test]
fn mappingsSurviveTheSettings() {
    let mapping = migration_columns::guess(&fixtures::table(ZENMONEY));
    let text = migration_settings::mappings_text(&[("h1:x".to_string(), mapping.clone())].into_iter().collect());
    assert_eq!(migration_settings::mappings(Some(&text)).get("h1:x"), Some(&mapping));
    assert!(migration_settings::mappings(Some("not json")).is_empty());
    let id = Uuid::new_v4();
    let ids = migration_settings::ids_text(&[("k".to_string(), id)].into_iter().collect());
    assert_eq!(migration_settings::ids(Some(&ids)).get("k"), Some(&id));
}

// MARK: Rows become operations; transfers between the other application's accounts do not

#[test]
fn coinKeeperFromAndToDependOnTheDirection() {
    let parse = fixtures::parse(COIN_KEEPER);
    assert_eq!(parse.operations.len(), 3);
    assert_eq!(parse.transfers, 1);
    let coffee = &parse.operations[0];
    assert_eq!(coffee.operation.amount, AmountE4::whole(-350));
    assert_eq!(coffee.operation.account_ref, "Наличные");
    assert_eq!(coffee.category, Some(key(CategoryKind::Expense, "Кафе", None)));
    assert_eq!(coffee.operation.description, "Латте у дома");
    assert_eq!(coffee.operation.moment.day, DateOnly::new(2024, 3, 5));
    let salary = &parse.operations[1];
    assert_eq!(salary.operation.amount, AmountE4::whole(120_000));
    assert_eq!(salary.operation.account_ref, "Карта Мир");
    assert_eq!(salary.category, Some(key(CategoryKind::Income, "Зарплата", None)));
    assert_eq!(parse.operations[2].operation.amount, AmountE4::new(-12_505_000));
    assert_eq!(parse.operations[0].operation.profile_id, "migration.coinKeeper");
}

#[test]
fn zenmoneyTwoSidesAndSubcategories() {
    let parse = fixtures::parse(ZENMONEY);
    assert_eq!(parse.operations.len(), 3);
    assert_eq!(parse.transfers, 1);
    let coffee = &parse.operations[0];
    assert_eq!(coffee.category, Some(key(CategoryKind::Expense, "Еда", Some("Кафе"))));
    assert_eq!(coffee.operation.description, "Кофейня");
    assert_eq!(coffee.operation.comment.as_deref(), Some("Латте"));
    assert_eq!(coffee.operation.merchant.as_deref(), Some("Кофейня"));
    let salary = &parse.operations[1];
    assert_eq!(salary.operation.amount, AmountE4::whole(120_000));
    assert_eq!(salary.category.as_ref().map(|c| c.kind), Some(CategoryKind::Income));
    let hotel = &parse.operations[2];
    assert_eq!(hotel.operation.currency, usd());
    assert_eq!(hotel.operation.account_ref, "Карта USD");
    assert_eq!(parse.account_names(), ["Карта", "Карта USD"]);
}

#[test]
fn moneyManagerTypeWordsAndMonthFirstDates() {
    let parse = fixtures::parse(MONEY_MANAGER);
    assert_eq!(parse.operations.len(), 3);
    assert_eq!(parse.transfers, 1);
    let latte = &parse.operations[0];
    assert_eq!(latte.operation.amount, AmountE4::whole(-350));
    assert_eq!(latte.operation.moment, StatementMoment::new(DateOnly::new(2024, 3, 5), Some(615)));
    assert_eq!(latte.category, Some(key(CategoryKind::Expense, "Food", Some("Eating out"))));
    assert_eq!(latte.operation.comment.as_deref(), Some("near home"));
    assert_eq!(parse.operations[2].operation.moment.day, DateOnly::new(2024, 3, 13));
    assert_eq!(parse.operations[2].operation.amount, AmountE4::new(-12_505_000));
}

#[test]
fn spreadsheetSignsZerosAndMissingCategory() {
    let parse = fixtures::parse(SPREADSHEET);
    assert_eq!(parse.operations.len(), 3);
    assert_eq!(parse.zero_lines, 1);
    assert_eq!(parse.operations[1].operation.amount, AmountE4::whole(45_000));
    assert_eq!(parse.operations[1].category.as_ref().map(|c| c.kind), Some(CategoryKind::Income));
    assert_eq!(parse.operations[2].category, None);
    assert_eq!(parse.operations[2].operation.account_ref, "Наличные");
    assert_eq!(parse.period(), Some((DateOnly::new(2024, 2, 1), DateOnly::new(2024, 2, 4))));
    assert_eq!(parse.categories().iter().map(|c| c.title()).collect::<Vec<_>>(), ["Кафе", "Зарплата"]);
}

#[test]
fn badLinesAreCountedNotDropped() {
    let table = MigrationTable::new(
        strings(&["Дата", "Сумма"]),
        vec![
            strings(&["вчера", "-100"]),
            strings(&["01.02.2024", "много"]),
            strings(&["", ""]),
            strings(&["02.02.2024", "-5"]),
        ],
        0,
    );
    let parse = migration_rows::read(&table, &migration_columns::guess(&table));
    assert_eq!(parse.operations.len(), 1);
    assert_eq!(
        parse.unparsed.iter().map(|u| u.reason).collect::<Vec<_>>(),
        [StatementUnparsedReason::BadDate, StatementUnparsedReason::BadAmount]
    );
    assert_eq!(parse.unparsed[0].amount, Some(AmountE4::whole(-100)));
}

#[test]
fn refundsAreRefunds() {
    let table = MigrationTable::new(
        strings(&["Дата", "Тип", "Сумма", "Категория"]),
        vec![strings(&["01.02.2024", "Возврат", "500", "Одежда"])],
        0,
    );
    let parse = migration_rows::read(&table, &migration_columns::guess(&table));
    assert_eq!(parse.operations[0].operation.kind, StatementOperationKind::PurchaseRefund);
    assert_eq!(parse.operations[0].category.as_ref().map(|c| c.kind), Some(CategoryKind::Expense));
    assert_eq!(statement_entry_builder::kind_of(&parse.operations[0].operation), TransactionKind::Refund);
}

// MARK: Categories of the other application are paired with the book's own

fn book_category(kind: CategoryKind, name: &str, sort: i64) -> Category {
    Category { kind, name: name.into(), sort, ..Category::default() }
}

struct Book {
    cafe: Category,
    food: Category,
    salary: Category,
    goals: Category,
}

fn book() -> Book {
    Book {
        cafe: book_category(CategoryKind::Expense, "Кафе", 1),
        food: book_category(CategoryKind::Expense, "Еда", 2),
        salary: book_category(CategoryKind::Income, "Зарплата", 3),
        goals: Category { system_role: Some(SystemRole::Goals), ..book_category(CategoryKind::Expense, "Цели", 4) },
    }
}

#[test]
fn byNameBySynonymByMemoryAndNeverASystemCategory() {
    let Book { cafe, food, salary, goals } = book();
    let keys = [
        key(CategoryKind::Expense, "кафе ", None),
        key(CategoryKind::Expense, "Еда вне дома", None),
        key(CategoryKind::Expense, "Еда", Some("Рестораны")),
        key(CategoryKind::Income, "Salary", None),
        key(CategoryKind::Expense, "Цели", None),
        key(CategoryKind::Expense, "Хобби", None),
        key(CategoryKind::Income, "Кафе", None),
    ];
    let remembered: BTreeMap<String, Uuid> = [(keys[5].id(), food.id)].into_iter().collect();
    let targets =
        migration_categories::suggest(&keys, &[cafe.clone(), food.clone(), salary.clone(), goals], &remembered);
    let target = |index: usize| targets.get(&keys[index].id()).copied();
    assert_eq!(target(0), Some(MigrationCategoryTarget::Existing(cafe.id)));
    assert_eq!(target(1), Some(MigrationCategoryTarget::Existing(cafe.id)));
    // The subcategory's meaning comes before the parent's name.
    assert_eq!(target(2), Some(MigrationCategoryTarget::Existing(cafe.id)));
    assert_eq!(target(3), Some(MigrationCategoryTarget::Existing(salary.id)));
    assert_eq!(target(4), Some(MigrationCategoryTarget::Unsorted));
    assert_eq!(target(5), Some(MigrationCategoryTarget::Existing(food.id)));
    // An income category of the same name as an expense one is not it.
    assert_eq!(target(6), Some(MigrationCategoryTarget::Unsorted));
}

#[test]
fn creatingMakesEachNameOnceAndSubcategoriesUnderTheirParent() {
    let Book { cafe, food, salary, .. } = book();
    let keys = [
        key(CategoryKind::Expense, "Хобби", Some("Рыбалка")),
        key(CategoryKind::Expense, "хобби", Some("Книги")),
        key(CategoryKind::Expense, "Еда", Some("Фрукты")),
        key(CategoryKind::Expense, "Кафе", None),
        key(CategoryKind::Expense, "Прочее", None),
    ];
    let mut targets: BTreeMap<String, MigrationCategoryTarget> =
        keys.iter().map(|k| (k.id(), MigrationCategoryTarget::Create)).collect();
    targets.insert(keys[4].id(), MigrationCategoryTarget::Unsorted);
    let unsorted = Uuid::new_v4();
    let plan = MigrationCategoryPlan::resolve(&keys, &targets, &[cafe.clone(), food.clone(), salary], &|_| unsorted);
    // «Хобби» once, two subcategories; «Фрукты» under the existing «Еда»; «Кафе» exists.
    let mut names: Vec<&str> = plan.made.iter().map(|c| c.name.as_str()).collect();
    names.sort();
    let mut expected = vec!["Книги", "Рыбалка", "Фрукты", "Хобби"];
    expected.sort();
    assert_eq!(names, expected);
    let hobby = plan.made.iter().find(|c| c.name == "Хобби").unwrap();
    assert_eq!(hobby.parent_id, None);
    assert_eq!(plan.made.iter().filter(|c| c.parent_id == Some(hobby.id)).count(), 2);
    assert_eq!(plan.made.iter().find(|c| c.name == "Фрукты").unwrap().parent_id, Some(food.id));
    assert_eq!(plan.ids.get(&keys[3].id()), Some(&cafe.id));
    assert_eq!(plan.ids.get(&keys[4].id()), Some(&unsorted));
    assert!(plan.made.iter().all(|c| c.sort > 3));
}

// MARK: The preview counts what will happen and the write is one import per account

struct Accounts {
    card: Uuid,
    cash: Uuid,
}

impl Accounts {
    fn new() -> Self {
        Accounts { card: Uuid::new_v4(), cash: Uuid::new_v4() }
    }

    fn account(&self, name: &str) -> Option<Uuid> {
        match NameKey::fold(name).as_str() {
            "т-банк" => Some(self.card),
            "наличные" => Some(self.cash),
            _ => None,
        }
    }
}

/// Rubles for a ruble line, nothing for others: the rates the tests have on hand.
fn ruble_probe(operation: &ImportedOperation) -> Option<StatementRubles> {
    statement_entry_builder::resolve_rubles(operation, &|_, _| None)
}

fn lookups<'a>(
    account: &'a dyn Fn(&str) -> Option<Uuid>,
    category: &'a dyn Fn(Option<&MigrationCategoryKey>, CategoryKind) -> Option<Uuid>,
    quality: &'a dyn Fn(Option<Uuid>) -> Option<Quality>,
    rubles: &'a dyn Fn(&ImportedOperation) -> Option<StatementRubles>,
    holds: &'a dyn Fn(Uuid, &CurrencyCode) -> bool,
) -> WriteLookups<'a> {
    WriteLookups { account, category, quality, rubles, holds, new_id: &Uuid::new_v4 }
}

fn ticks(items: &[usize]) -> BTreeSet<usize> {
    items.iter().copied().collect()
}

#[test]
fn duplicatesLikelyDuplicatesAndLinesWaitingForARate() {
    let accounts = Accounts::new();
    let mut parse: MigrationParse = fixtures::parse(SPREADSHEET);
    // A fourth line in dollars.
    let mut dollars = parse.operations[0].clone();
    dollars.operation.currency = usd();
    dollars.operation.source_index = 9;
    parse.operations.push(dollars);
    let coffee = parse.operations[0].operation.clone();
    let stored = StatementExisting {
        id: "x".into(),
        key: StatementDedupKey::of(&accounts.card.uuid_string(), &coffee),
        status: StatementStatus::Posted,
        day: coffee.moment.day,
        amount: coffee.amount,
        place_key: coffee.place_key(),
    };
    let typed = StatementManualEntry::new("m", DateOnly::new(2024, 2, 5), AmountE4::whole(-1_200));
    let preview = migration_plan::preview(
        &parse,
        &PreviewLookups {
            account: &|name| accounts.account(name),
            existing: &|id| if id == accounts.card { vec![stored.clone()] } else { vec![] },
            manual: &|id| if id == accounts.cash { vec![typed.clone()] } else { vec![] },
            has_rate: &|op| op.currency == rub(),
            rate_is_provisional: &|_| false,
        },
    );
    assert_eq!(
        preview.dispositions,
        [Disposition::Duplicate, Disposition::New, Disposition::LikelyDuplicate, Disposition::WaitingForRate]
    );
    assert_eq!(preview.default_ticks(), ticks(&[1]));
    assert_eq!(preview.count(Disposition::Duplicate), 1);
}

#[test]
fn aLineAtTheNearestRateIsWrittenAndSaidSo() {
    let accounts = Accounts::new();
    let parse = fixtures::parse(SPREADSHEET);
    let preview = migration_plan::preview(
        &parse,
        &PreviewLookups {
            account: &|name| accounts.account(name),
            existing: &|_| vec![],
            manual: &|_| vec![],
            has_rate: &|_| true,
            rate_is_provisional: &|op| op.amount.is_negative(),
        },
    );
    assert_eq!(preview.dispositions, [Disposition::NearestRate, Disposition::New, Disposition::NearestRate]);
    assert_eq!(preview.default_ticks(), ticks(&[0, 1, 2]));
}

#[test]
fn theWriteFilesEveryLineAsImportedWithoutAnExternalID() {
    let accounts = Accounts::new();
    let parse = fixtures::parse(SPREADSHEET);
    let cafe = Uuid::new_v4();
    let unsorted = Uuid::new_v4();
    let at = Instant::from_seconds(1_800_000_000);
    let account = |name: &str| accounts.account(name);
    let category = |key: Option<&MigrationCategoryKey>, _| {
        Some(if key.is_some_and(|k| k.parent == "Кафе") { cafe } else { unsorted })
    };
    let quality = |id: Option<Uuid>| if id == Some(cafe) { Some(Quality::Neutral) } else { None };
    let write = migration_plan::write(
        &parse,
        &ticks(&[0, 1, 2]),
        "export.csv",
        "Europe/Moscow",
        at,
        &lookups(&account, &category, &quality, &ruble_probe, &|_, _| true),
    );
    assert_eq!(write.entries.len(), 3);
    assert_eq!(write.imports.len(), 2);
    let coffee = &write.entries[0];
    assert_eq!(coffee.transaction.external_id, None);
    assert_eq!(coffee.transaction.source.as_deref(), Some(statement_entry_builder::MIGRATION_SOURCE));
    // Once a bank line completes it, it is the bank's and no longer offered as hand-typed.
    let bank = &parse.operations[0].operation;
    let completed = statement_entry_builder::merged(
        coffee,
        bank,
        &accounts.card.uuid_string(),
        "Europe/Moscow",
        &ruble_probe(bank).unwrap(),
        at,
    );
    assert_eq!(completed.transaction.source.as_deref(), Some("statement"));
    assert_eq!(coffee.transaction.note.as_deref(), Some("Кофе"));
    assert_eq!(coffee.transaction.kind, TransactionKind::Expense);
    assert_eq!(coffee.transaction.payment_method_id, Some(accounts.card));
    assert_eq!(coffee.parts[0].category_id, Some(cafe));
    assert_eq!(coffee.parts[0].category_source, CategorySource::Imported);
    assert_eq!(coffee.parts[0].quality, Some(Quality::Neutral));
    assert!(coffee.transaction.dedup_key.is_some());
    let salary = &write.entries[1];
    assert_eq!(salary.transaction.kind, TransactionKind::Income);
    assert_eq!(salary.parts[0].quality, None);
    let card_import = write.imports.iter().find(|i| i.account_id == accounts.card.uuid_string()).unwrap();
    assert_eq!(card_import.new_count, 2);
    assert_eq!(card_import.profile_id, "migration.spreadsheet");
    assert_eq!(card_import.period_from, Some(DateOnly::new(2024, 2, 1)));
    assert_eq!(coffee.transaction.import_batch_id.map(|id| id.uuid_string()), Some(card_import.id.clone()));
}

#[test]
fn aForeignLineOnARubleAccountSaysWhatTheAccountMoved() {
    let accounts = Accounts::new();
    let mut parse = fixtures::parse(SPREADSHEET);
    parse.operations[0].operation.currency = usd();
    let account = |name: &str| accounts.account(name);
    let rubles =
        |op: &ImportedOperation| statement_entry_builder::resolve_rubles(op, &|_, _| Some((Decimal::from(90), true)));
    let write = migration_plan::write(
        &parse,
        &ticks(&[0]),
        "x.csv",
        "Europe/Moscow",
        Instant::from_seconds(1_800_000_000),
        &lookups(&account, &|_, _| None, &|_| None, &rubles, &|_, currency| *currency == rub()),
    );
    let line = &write.entries[0];
    assert_eq!(line.transaction.currency, usd());
    assert_eq!(line.transaction.account_currency, Some(rub()));
    assert_eq!(line.transaction.account_amount_e4, Some(AmountE4::whole(31_500)));
    assert!(line.transaction.rate_provisional);
    let none = migration_plan::write(
        &parse,
        &ticks(&[0]),
        "x.csv",
        "Europe/Moscow",
        Instant::from_seconds(1_800_000_000),
        &lookups(&account, &|_, _| None, &|_| None, &rubles, &|_, currency| *currency == CurrencyCode::new("EUR")),
    );
    assert!(none.entries.is_empty());
}

#[test]
fn unmappedAccountsAndMissingRatesAreLeftOut() {
    let accounts = Accounts::new();
    let parse = fixtures::parse(SPREADSHEET);
    let cash = accounts.cash;
    let account = move |name: &str| if NameKey::fold(name) == "наличные" { Some(cash) } else { None };
    let write = migration_plan::write(
        &parse,
        &ticks(&[0, 1, 2]),
        "export.csv",
        "Europe/Moscow",
        Instant::from_seconds(1_800_000_000),
        &lookups(&account, &|_, _| None, &|_| None, &ruble_probe, &|_, _| true),
    );
    assert_eq!(write.entries.len(), 1);
    assert_eq!(write.imports.len(), 1);
}
