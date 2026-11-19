//! Which column of another application's table means what. The names of the columns are guessed
//! from the words other applications use; a column without a telling name is recognised by its
//! cells (dates, sums). The person can change every guess before the move.

use std::collections::{BTreeMap, BTreeSet};

use core_kit::kit::name_key::NameKey;
use core_kit::kit::text;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::migration_amounts;
use super::migration_dates::{self, Order};
use super::migration_table::MigrationTable;
use crate::statements::statement_text::collapse;

core_kit::string_enum! {
    pub enum MigrationRole {
        Date = "date",
        Amount = "amount",
        Income = "income",
        Expense = "expense",
        Kind = "kind",
        Category = "category",
        Subcategory = "subcategory",
        Account = "account",
        IncomeAccount = "incomeAccount",
        From = "from",
        To = "to",
        Currency = "currency",
        IncomeCurrency = "incomeCurrency",
        Description = "description",
        Payee = "payee",
        Comment = "comment",
    }
}

core_kit::string_enum! {
    pub enum MigrationSourceKind {
        CoinKeeper = "coinKeeper",
        Zenmoney = "zenmoney",
        MoneyManager = "moneyManager",
        Spreadsheet = "spreadsheet",
    }
}

/// The meaning of each column by its position, the order of day and month, and the application.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationMapping {
    /// Kept in JSON as an object keyed by the column number written as text, as Swift writes a
    /// dictionary keyed by integers.
    #[serde(serialize_with = "roles_out", deserialize_with = "roles_in")]
    pub roles: BTreeMap<usize, MigrationRole>,
    pub date_order: Order,
    pub source: MigrationSourceKind,
}

fn roles_out<S: Serializer>(roles: &BTreeMap<usize, MigrationRole>, serializer: S) -> Result<S::Ok, S::Error> {
    let keyed: BTreeMap<String, &MigrationRole> = roles.iter().map(|(k, v)| (k.to_string(), v)).collect();
    keyed.serialize(serializer)
}

fn roles_in<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<usize, MigrationRole>, D::Error> {
    let keyed: BTreeMap<String, MigrationRole> = BTreeMap::deserialize(deserializer)?;
    keyed.into_iter().map(|(k, v)| k.parse::<usize>().map(|k| (k, v)).map_err(serde::de::Error::custom)).collect()
}

impl Default for MigrationMapping {
    fn default() -> Self {
        MigrationMapping {
            roles: BTreeMap::new(),
            date_order: Order::DayFirst,
            source: MigrationSourceKind::Spreadsheet,
        }
    }
}

impl MigrationMapping {
    /// The column of a role: the leftmost one that has it.
    pub fn column(&self, role: MigrationRole) -> Option<usize> {
        self.roles.iter().filter(|(_, r)| **r == role).map(|(k, _)| *k).min()
    }

    /// Gives `role` to a column; a role belongs to one column, so another column loses it.
    pub fn assign(&mut self, role: Option<MigrationRole>, column: usize) {
        if let Some(role) = role {
            self.roles.retain(|_, existing| *existing != role);
        }
        match role {
            Some(role) => {
                self.roles.insert(column, role);
            }
            None => {
                self.roles.remove(&column);
            }
        }
    }

    /// A day and some money: enough to write operations.
    pub fn is_complete(&self) -> bool {
        self.column(MigrationRole::Date).is_some()
            && (self.column(MigrationRole::Amount).is_some()
                || self.column(MigrationRole::Income).is_some()
                || self.column(MigrationRole::Expense).is_some())
    }
}

/// The best guess at the meaning of every column of a table.
pub fn guess(table: &MigrationTable) -> MigrationMapping {
    let names: Vec<String> = table.header.iter().map(|h| NameKey::fold(&collapse(h))).collect();
    let mut mapping = MigrationMapping { source: source(&names), ..MigrationMapping::default() };
    // Exact names first, then names that contain a known word, so «Сумма в RUB» does not take the
    // place of «Сумма».
    for exact in [true, false] {
        for (index, name) in names.iter().enumerate() {
            if mapping.roles.contains_key(&index) || name.is_empty() {
                continue;
            }
            let Some(role) = role_for(name, exact) else { continue };
            if mapping.column(role).is_some() {
                continue;
            }
            mapping.roles.insert(index, role);
        }
    }
    let sample: Vec<Vec<String>> = table.rows.iter().take(200).cloned().collect();
    if mapping.column(MigrationRole::Date).is_none()
        && let Some(column) = sniff(table, &sample, &mapping, &|c| migration_dates::parse(c, Order::DayFirst).is_some())
    {
        mapping.roles.insert(column, MigrationRole::Date);
    }
    if mapping.column(MigrationRole::Amount).is_none()
        && mapping.column(MigrationRole::Income).is_none()
        && mapping.column(MigrationRole::Expense).is_none()
        && let Some(column) = sniff(table, &sample, &mapping, &|c| migration_amounts::parse(c).is_some())
    {
        mapping.roles.insert(column, MigrationRole::Amount);
    }
    if let Some(date) = mapping.column(MigrationRole::Date) {
        let cells: Vec<String> = sample.iter().map(|row| table.cell(row, Some(date))).collect();
        mapping.date_order = migration_dates::order_for(&cells);
    }
    mapping
}

/// The application a set of column names comes from.
pub fn source(names: &[String]) -> MigrationSourceKind {
    let set: BTreeSet<&str> = names.iter().map(String::as_str).collect();
    let has = |name: &str| set.contains(name);
    if has("outcomeaccountname") && has("incomeaccountname") {
        return MigrationSourceKind::Zenmoney;
    }
    if (has("из") && has("в") && has("тип")) || (has("from") && has("to") && has("type")) {
        return MigrationSourceKind::CoinKeeper;
    }
    if (has("period") || has("период"))
        && (has("income/expense") || has("доход/расход") || has("inc./exp.") || has("доход/расх."))
    {
        return MigrationSourceKind::MoneyManager;
    }
    MigrationSourceKind::Spreadsheet
}

/// The words each role is known by, in the order the roles are tried.
pub const NAMES: &[(MigrationRole, &[&str])] = &[
    (
        MigrationRole::Date,
        &[
            "дата",
            "date",
            "данные",
            "period",
            "период",
            "день",
            "дата операции",
            "дата и время",
            "date and time",
            "datetime",
            "время",
            "time",
            "transaction date",
            "дата транзакции",
        ],
    ),
    (
        MigrationRole::Amount,
        &[
            "сумма",
            "amount",
            "sum",
            "сумма операции",
            "value",
            "значение",
            "итого",
            "total",
            "сумма в валюте счета",
            "сумма в валюте операции",
        ],
    ),
    (MigrationRole::Income, &["income", "доход", "приход", "поступление", "зачисление", "incoming", "inflow"]),
    (MigrationRole::Expense, &["outcome", "expense", "расход", "списание", "outgoing", "outflow", "траты"]),
    (
        MigrationRole::Kind,
        &["тип", "type", "income/expense", "доход/расход", "inc./exp.", "доход/расх.", "вид", "тип операции", "kind"],
    ),
    (MigrationRole::Category, &["категория", "category", "categoryname", "статья", "category name"]),
    (MigrationRole::Subcategory, &["подкатегория", "subcategory", "sub category", "sub-category"]),
    (
        MigrationRole::Account,
        &[
            "счет",
            "account",
            "accounts",
            "счета",
            "кошелек",
            "wallet",
            "outcomeaccountname",
            "карта",
            "account name",
            "название счета",
        ],
    ),
    (MigrationRole::IncomeAccount, &["incomeaccountname"]),
    (MigrationRole::From, &["из", "from", "откуда"]),
    (MigrationRole::To, &["в", "to", "куда"]),
    (MigrationRole::Currency, &["валюта", "currency", "outcomecurrencyshorttitle", "currency code", "код валюты"]),
    (MigrationRole::IncomeCurrency, &["incomecurrencyshorttitle"]),
    (
        MigrationRole::Description,
        &["описание", "note", "заметка", "название", "назначение", "memo", "details", "детали", "name"],
    ),
    (MigrationRole::Payee, &["получатель", "payee", "контрагент", "место", "merchant", "плательщик", "магазин"]),
    (MigrationRole::Comment, &["комментарий", "comment", "примечание", "notes", "description", "comments"]),
];

/// The role a folded column name has: by the whole name, or by a known word of four characters or
/// more inside it.
pub fn role_for(name: &str, exact: bool) -> Option<MigrationRole> {
    for (role, words) in NAMES {
        let found =
            if exact { words.contains(&name) } else { words.iter().any(|w| text::count(w) >= 4 && name.contains(w)) };
        if found {
            return Some(*role);
        }
    }
    None
}

fn sniff(
    table: &MigrationTable,
    sample: &[Vec<String>],
    mapping: &MigrationMapping,
    test: &dyn Fn(&str) -> bool,
) -> Option<usize> {
    for column in 0..table.header.len() {
        if mapping.roles.contains_key(&column) {
            continue;
        }
        let cells: Vec<String> =
            sample.iter().map(|row| table.cell(row, Some(column))).filter(|c| !c.is_empty()).collect();
        if cells.is_empty() {
            continue;
        }
        let passing = cells.iter().filter(|c| test(c)).count();
        if passing * 10 >= cells.len() * 9 {
            return Some(column);
        }
    }
    None
}
