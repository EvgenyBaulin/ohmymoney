//! Exports of the three trackers, rebuilt from their published descriptions with invented content:
//! invented shops, sums and accounts. Nothing here comes from a real export.

use core_csv::migration::migration_columns;
use core_csv::migration::migration_rows::{self, MigrationParse};
use core_csv::migration::migration_table::{self, MigrationFileReading, MigrationTable};

pub const COIN_KEEPER: &str =
    "Данные,Тип,Из,В,Метки,Сумма,Валюта,Сумма в валюте получателя,Валюта получателя,Повторение,Примечание
05.03.2024,Расход,Наличные,Кафе,,350,RUB,350,RUB,,Латте у дома
06.03.2024,Доход,Зарплата,Карта Мир,,120000,RUB,120000,RUB,,
07.03.2024,Перевод,Карта Мир,Наличные,,5000,RUB,5000,RUB,,Снятие
08.03.2024,Расход,Карта Мир,Еда вне дома,,\"1 250,50\",RUB,\"1 250,50\",RUB,,Ужин";

pub const ZENMONEY: &str = "date;categoryName;payee;comment;outcomeAccountName;outcome;outcomeCurrencyShortTitle;incomeAccountName;income;incomeCurrencyShortTitle;createdDate;changedDate;qrCode
2024-03-05;Еда / Кафе;Кофейня;Латте;Карта;350;RUB;Карта;0;RUB;2024-03-05 10:00:00;2024-03-05 10:00:00;
2024-03-06;Зарплата;;;Карта;0;RUB;Карта;120000;RUB;2024-03-06 10:00:00;2024-03-06 10:00:00;
2024-03-07;;;;Карта;5000;RUB;Наличные;5000;RUB;2024-03-07 10:00:00;2024-03-07 10:00:00;
2024-03-08;Путешествия;Hotel;;Карта USD;100;USD;Карта USD;0;USD;2024-03-08 10:00:00;2024-03-08 10:00:00;";

pub const MONEY_MANAGER: &str =
    "Period,Accounts,Category,Subcategory,Note,RUB,Income/Expense,Description,Amount,Currency,Accounts
03/05/2024 10:15:00,Cash,Food,Eating out,Latte,350,Exp.,near home,350,RUB,350
03/06/2024 09:00:00,Card,Salary,,March,120000,Income,,120000,RUB,120000
03/07/2024 12:00:00,Card,Cash,,,5000,Transfer-Out,,5000,RUB,5000
03/13/2024 18:30:00,Card,Food,Groceries,Market,\"1,250.50\",Exp.,,\"1,250.50\",RUB,\"1,250.50\"";

pub const SPREADSHEET: &str = "Дата;Описание;Сумма;Категория;Счёт
01.02.2024;Кофе;-350,00;Кафе;Т-Банк
02.02.2024;Аванс;45 000,00;Зарплата;Т-Банк
03.02.2024;Такси;-0,00;Такси;Т-Банк
04.02.2024;Продукты;-1 200,00;;Наличные";

pub fn table(text: &str) -> MigrationTable {
    match migration_table::read(text.as_bytes(), "") {
        MigrationFileReading::Table { table, .. } => table,
        _ => MigrationTable::new(vec![], vec![], 0),
    }
}

pub fn parse(text: &str) -> MigrationParse {
    let table = table(text);
    migration_rows::read(&table, &migration_columns::guess(&table))
}
