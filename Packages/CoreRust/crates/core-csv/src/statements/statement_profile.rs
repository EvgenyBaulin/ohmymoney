//! How a bank's statement is read: which file it is, where its columns are, and what its wording
//! means. Profiles are data, not code — a bank changing its format is a new profile, not a code
//! change. Patterns are regular expressions kept as text with numbered groups, so a profile can be
//! stored and read back as JSON.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::statement_model::StatementOperationKind;

/// How the operations of a file are laid out: delimited text, or the text layer of a PDF.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Layout {
    Delimited {
        #[serde(rename = "_0")]
        layout: StatementDelimitedLayout,
    },
    PdfText {
        #[serde(rename = "_0")]
        layout: StatementPdfTextLayout,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementProfile {
    pub id: String,
    pub bank_name: String,
    /// False when the file never names the bank, so the first import has to ask which bank and
    /// account it is.
    pub file_names_the_bank: bool,
    #[serde(rename = "timeZoneID")]
    pub time_zone_id: String,
    pub layout: Layout,
    pub description_rules: Vec<StatementDescriptionRule>,
}

core_kit::string_enum! {
    /// The fields a delimited statement may have, by meaning.
    pub enum StatementField {
        Product = "product",
        Card = "card",
        Account = "account",
        Moment = "moment",
        Posted = "posted",
        DocumentId = "documentID",
        Amount = "amount",
        IncomeAmount = "incomeAmount",
        ExpenseAmount = "expenseAmount",
        Currency = "currency",
        AccountAmount = "accountAmount",
        AccountIncomeAmount = "accountIncomeAmount",
        AccountExpenseAmount = "accountExpenseAmount",
        AccountCurrency = "accountCurrency",
        Direction = "direction",
        Fee = "fee",
        Cashback = "cashback",
        Title = "title",
        OperationType = "operationType",
        BankCategory = "bankCategory",
        Merchant = "merchant",
        Mcc = "mcc",
        Comment = "comment",
        Status = "status",
        Details = "details",
    }
}

core_kit::string_enum! {
    pub enum AmountStyle {
        Signed = "signed",
        SplitIncomeExpense = "splitIncomeExpense",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementDelimitedLayout {
    pub delimiter: String,
    pub required_headers: Vec<String>,
    /// Header text by field (its raw value).
    pub columns: BTreeMap<String, String>,
    pub amount_style: AmountStyle,
    pub description_fields: Vec<String>,
    pub debit_words: Vec<String>,
    pub credit_words: Vec<String>,
    pub pending_markers: Vec<String>,
    pub declined_markers: Vec<String>,
}

/// The parts of a delimited layout, named as the Swift initializer names them.
pub struct DelimitedParts<'a> {
    pub delimiter: &'a str,
    pub required_headers: &'a [&'a str],
    pub columns: &'a [(StatementField, &'a str)],
    pub amount_style: AmountStyle,
    pub description_fields: &'a [StatementField],
    pub debit_words: &'a [&'a str],
    pub credit_words: &'a [&'a str],
    pub pending_markers: &'a [&'a str],
    pub declined_markers: &'a [&'a str],
}

impl StatementDelimitedLayout {
    pub fn new(parts: DelimitedParts<'_>) -> Self {
        let strings = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        StatementDelimitedLayout {
            delimiter: parts.delimiter.to_string(),
            required_headers: strings(parts.required_headers),
            columns: parts
                .columns
                .iter()
                .map(|(field, header)| (field.raw_value().to_string(), header.to_string()))
                .collect(),
            amount_style: parts.amount_style,
            description_fields: parts.description_fields.iter().map(|f| f.raw_value().to_string()).collect(),
            debit_words: strings(parts.debit_words),
            credit_words: strings(parts.credit_words),
            pending_markers: strings(parts.pending_markers),
            declined_markers: strings(parts.declined_markers),
        }
    }

    pub fn header(&self, field: StatementField) -> Option<&str> {
        self.columns.get(field.raw_value()).map(String::as_str)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementPdfTextLayout {
    pub signature_fragments: Vec<String>,
    pub row_pattern: String,
    pub time_pattern: String,
    pub skip_patterns: Vec<String>,
    pub contract_pattern: String,
    pub account_pattern: String,
    pub opened_pattern: String,
    pub period_pattern: String,
    pub footer_income_pattern: String,
    pub footer_expense_pattern: String,
}

core_kit::string_enum! {
    pub enum Direction {
        Any = "any",
        Income = "income",
        Expense = "expense",
    }
}

core_kit::string_enum! {
    pub enum CardCondition {
        Any = "any",
        Present = "present",
        Absent = "absent",
    }
}

/// One wording of a bank: the first rule whose pattern, direction and card condition all fit wins.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatementDescriptionRule {
    pub id: String,
    pub pattern: String,
    pub kind: StatementOperationKind,
    pub direction: Direction,
    pub card: CardCondition,
    /// The name of each numbered group, in order; an empty name skips a group.
    pub groups: Vec<String>,
}

impl StatementDescriptionRule {
    pub fn new(id: &str, pattern: &str, kind: StatementOperationKind) -> Self {
        rule(id, pattern, kind, &[], Dir::Any, CardCondition::Any)
    }
}

fn rule(
    id: &str,
    pattern: &str,
    kind: StatementOperationKind,
    groups: &[&str],
    direction: Direction,
    card: CardCondition,
) -> StatementDescriptionRule {
    StatementDescriptionRule {
        id: id.to_string(),
        pattern: pattern.to_string(),
        kind,
        direction,
        card,
        groups: groups.iter().map(|g| g.to_string()).collect(),
    }
}

/// The direction of a rule, under a name the field `Direction` of a layout does not hide.
type Dir = Direction;

const PERSON: &str = r"\p{Lu}\p{Ll}+(?:-\p{Lu}\p{Ll}+)?";

/// «Имя Отчество Ф», «Имя Отчество Фамилия» or «Имя Ф» — case-sensitive on purpose: a name is told
/// from a message by its capital letters.
fn person_in_pattern() -> String {
    format!(r"^((?-i:{PERSON}\s+{PERSON}\s+\p{{Lu}}\p{{Ll}}*|{PERSON}\s+\p{{Lu}})\.?)(?:\s+(.*?))?\s+На счет:")
}

/// The profiles the app knows, in the order they are tried.
pub fn all() -> Vec<StatementProfile> {
    vec![vtb_csv(), raiffeisen_csv(), tbank_csv(), tbank_pdf(), alfa_table(), raiffeisen_pdf()]
}

/// Alfa-Bank account statement as a table (`.xlsx` or CSV). Written from the public column names
/// alone, with no real file at hand: the wording rules are the bare minimum. Income and expense
/// are separate columns, the unused one holding a zero.
pub fn alfa_table() -> StatementProfile {
    use StatementField::*;
    StatementProfile {
        id: "alfa-table-v1".into(),
        bank_name: "Альфа-Банк".into(),
        file_names_the_bank: true,
        time_zone_id: "Europe/Moscow".into(),
        layout: Layout::Delimited {
            layout: StatementDelimitedLayout::new(DelimitedParts {
                delimiter: ";",
                required_headers: &[
                    "Номер счета",
                    "Дата операции",
                    "Референс проводки",
                    "Описание операции",
                    "Приход",
                    "Расход",
                ],
                columns: &[
                    (Account, "Номер счета"),
                    (Moment, "Дата операции"),
                    (DocumentId, "Референс проводки"),
                    (Details, "Описание операции"),
                    (IncomeAmount, "Приход"),
                    (ExpenseAmount, "Расход"),
                    (Currency, "Валюта"),
                ],
                amount_style: AmountStyle::SplitIncomeExpense,
                description_fields: &[Details],
                debit_words: &[],
                credit_words: &[],
                pending_markers: &[],
                declined_markers: &[],
            }),
        },
        description_rules: vec![rule(
            "alfa-fee",
            r#"^Комиссия"#,
            StatementOperationKind::BankFee,
            &[],
            Dir::Expense,
            CardCondition::Any,
        )],
    }
}

pub fn profile(id: &str) -> Option<StatementProfile> {
    all().into_iter().find(|p| p.id == id)
}

/// VTB account statement, `;`-separated. Written from the format description alone, so the
/// wording rules are the conservative minimum and anything else falls to `unknown`.
pub fn vtb_csv() -> StatementProfile {
    use StatementField::*;
    StatementProfile {
        id: "vtb-csv-v1".into(),
        bank_name: "ВТБ".into(),
        file_names_the_bank: true,
        time_zone_id: "Europe/Moscow".into(),
        layout: Layout::Delimited {
            layout: StatementDelimitedLayout::new(DelimitedParts {
                delimiter: ";",
                required_headers: &["Название продукта", "Номер счёта/Кредитного договора", "Дата и время операции"],
                columns: &[
                    (Product, "Название продукта"),
                    (Card, "Карта"),
                    (Account, "Номер счёта/Кредитного договора"),
                    (Moment, "Дата и время операции"),
                    (Direction, "Списание/Зачисление"),
                    (Amount, "Сумма в валюте операции"),
                    (Currency, "Валюта операции"),
                    (AccountAmount, "Сумма в валюте счёта"),
                    (AccountCurrency, "Валюта счёта"),
                    (Fee, "Комиссия в валюте счёта"),
                    (Cashback, "Кешбэк"),
                    (Title, "Наименование операции"),
                    (OperationType, "Тип операции"),
                    (BankCategory, "Категория"),
                    (Merchant, "Наименование ТСП"),
                    (Mcc, "Код МСС"),
                    (Comment, "Комментарий к операции"),
                    (Status, "Статус операции"),
                ],
                amount_style: AmountStyle::Signed,
                description_fields: &[OperationType, Title],
                debit_words: &["Списание"],
                credit_words: &["Зачисление"],
                pending_markers: &["в обработке"],
                declined_markers: &["отклонен"],
            }),
        },
        description_rules: vec![
            rule(
                "vtb-sbp-out",
                r#"^Исходящий перевод СБП\s*\|\s*(.*)$"#,
                StatementOperationKind::SbpTransferOut,
                &["name"],
                Dir::Any,
                CardCondition::Any,
            ),
            rule(
                "vtb-sbp-in",
                r#"^Входящий перевод СБП\s*\|\s*(.*)$"#,
                StatementOperationKind::SbpTransferIn,
                &["name"],
                Dir::Any,
                CardCondition::Any,
            ),
            rule(
                "vtb-cash-in",
                r#"^Внесение наличных"#,
                StatementOperationKind::CashDeposit,
                &[],
                Dir::Any,
                CardCondition::Any,
            ),
            rule(
                "vtb-cashback",
                r#"^Зачисление ке[шэ]бэка"#,
                StatementOperationKind::CashbackPayout,
                &[],
                Dir::Any,
                CardCondition::Any,
            ),
            rule(
                "vtb-refund",
                r#"^Возврат покупки(?:\s|$)"#,
                StatementOperationKind::PurchaseRefund,
                &[],
                Dir::Income,
                CardCondition::Any,
            ),
            rule(
                "vtb-cashback-short",
                r#"^К[эе]шб[эе]к(?:\s|$)"#,
                StatementOperationKind::CashbackPayout,
                &[],
                Dir::Income,
                CardCondition::Any,
            ),
            rule("vtb-fee", r#"^Комиссия"#, StatementOperationKind::BankFee, &[], Dir::Any, CardCondition::Any),
            rule(
                "vtb-purchase",
                r#"^Оплата товаров и услуг"#,
                StatementOperationKind::Purchase,
                &[],
                Dir::Any,
                CardCondition::Any,
            ),
        ],
    }
}

/// Raiffeisen current-account statement. The file never names the bank.
pub fn raiffeisen_csv() -> StatementProfile {
    use StatementField::*;
    StatementProfile {
        id: "raiffeisen-csv-v1".into(),
        bank_name: "Райффайзен".into(),
        file_names_the_bank: false,
        time_zone_id: "Europe/Moscow".into(),
        layout: Layout::Delimited {
            layout: StatementDelimitedLayout::new(DelimitedParts {
                delimiter: ";",
                required_headers: &["Дата операции", "Выполнено банком", "Детали операции (назначение платежа)"],
                columns: &[
                    (Moment, "Дата операции"),
                    (Posted, "Выполнено банком"),
                    (DocumentId, "Номер документа"),
                    (IncomeAmount, "Сумма в валюте операции (поступления)"),
                    (ExpenseAmount, "Сумма в валюте операции (расходы)"),
                    (Currency, "Валюта операции"),
                    (AccountIncomeAmount, "Сумма в валюте счета (поступления)"),
                    (AccountExpenseAmount, "Сумма в валюте счета (расходы)"),
                    (AccountCurrency, "Валюта счета"),
                    (Details, "Детали операции (назначение платежа)"),
                    (Card, "Номер карты"),
                ],
                amount_style: AmountStyle::SplitIncomeExpense,
                description_fields: &[Details],
                debit_words: &[],
                credit_words: &[],
                pending_markers: &["в обработке"],
                declined_markers: &[],
            }),
        },
        description_rules: vec![
            rule(
                "raif-sbp-out",
                r#"^Телефон получателя\s+(\+?\d{10,15})(?:\s+Сообщение(?:\s+(?!Идентификатор операции)(.*?))?)?(?:\s+Идентификатор операции СБП\s+\S+)?\s+Банк получателя\s+(.+)$"#,
                StatementOperationKind::SbpTransferOut,
                &["phone", "message", "bank"],
                Dir::Any,
                CardCondition::Any,
            ),
            rule(
                "raif-person-out",
                r#"^Перевели:\s*(.+?)\s+Перевод средств"#,
                StatementOperationKind::PersonTransferOut,
                &["name"],
                Dir::Any,
                CardCondition::Any,
            ),
            rule(
                "raif-cashback",
                r#"^(?:Кэшбэк|Кешбэк)\s+(?:за\s+(\p{L}+)|от\s+(.+?)(?:\s+На счет:.*)?$)"#,
                StatementOperationKind::CashbackPayout,
                &["month", "merchant"],
                Dir::Income,
                CardCondition::Any,
            ),
            rule(
                "raif-incoming-named",
                r#"^Пришел перевод:\s*(.+?)\s*$"#,
                StatementOperationKind::PersonTransferIn,
                &["name"],
                Dir::Income,
                CardCondition::Any,
            ),
            rule(
                "raif-own-out",
                r#"^Рублевый перевод между счетами"#,
                StatementOperationKind::OwnContractTransferOut,
                &[],
                Dir::Expense,
                CardCondition::Any,
            ),
            rule(
                "raif-own-in",
                r#"^Рублевый перевод между счетами"#,
                StatementOperationKind::OwnContractTransferIn,
                &[],
                Dir::Income,
                CardCondition::Any,
            ),
            rule(
                "raif-refund",
                r#"^Возврат от\s+(.+)$"#,
                StatementOperationKind::PurchaseRefund,
                &["merchant"],
                Dir::Any,
                CardCondition::Any,
            ),
            rule(
                "raif-gph",
                r#"Вознагр\.?\s*по\s+дог\.?\s*ГПХ"#,
                StatementOperationKind::ContractIncome,
                &[],
                Dir::Any,
                CardCondition::Any,
            ),
            rule(
                "raif-deposit-interest",
                r#"^(?:Выплата процентов|Проценты по вкладу|Проценты на остаток)"#,
                StatementOperationKind::DepositInterest,
                &[],
                Dir::Income,
                CardCondition::Any,
            ),
            rule(
                "raif-mobile",
                r#"^Провайдер услуг"#,
                StatementOperationKind::MobileTopUp,
                &[],
                Dir::Expense,
                CardCondition::Any,
            ),
            rule(
                "raif-service",
                r#"^(.+?)\s+Со счета:"#,
                StatementOperationKind::ServicePayment,
                &["merchant"],
                Dir::Expense,
                CardCondition::Any,
            ),
            rule(
                "raif-person-in",
                &person_in_pattern(),
                StatementOperationKind::PersonTransferIn,
                &["name", "message"],
                Dir::Income,
                CardCondition::Any,
            ),
            rule(
                "raif-unnamed-in",
                r#"^(Т-Банк|Сбербанк|Альфа-Банк|ВТБ|Перевели по номеру карты)$"#,
                StatementOperationKind::UnnamedTransferIn,
                &["bank"],
                Dir::Income,
                CardCondition::Present,
            ),
            rule(
                "raif-raw-card",
                r#"^CARD\s+\*+\d+\s+\d{1,2}[A-Z]{3}\s+[A-Z]{3}\s+[\d.,]+\s+(.+)$"#,
                StatementOperationKind::RawCardLine,
                &["merchant"],
                Dir::Any,
                CardCondition::Any,
            ),
            rule(
                "raif-purchase",
                r#"^(.+)$"#,
                StatementOperationKind::Purchase,
                &["merchant"],
                Dir::Expense,
                CardCondition::Present,
            ),
            rule(
                "raif-card-credit",
                r#"^(.+)$"#,
                StatementOperationKind::CardCredit,
                &["merchant"],
                Dir::Income,
                CardCondition::Present,
            ),
        ],
    }
}

/// T-Bank card export: the operation's amount and currency apart from what the account settled.
pub fn tbank_csv() -> StatementProfile {
    use StatementField::*;
    StatementProfile {
        id: "tbank-csv-v1".into(),
        bank_name: "Т-Банк".into(),
        file_names_the_bank: true,
        time_zone_id: "Europe/Moscow".into(),
        layout: Layout::Delimited {
            layout: StatementDelimitedLayout::new(DelimitedParts {
                delimiter: ";",
                required_headers: &["Дата операции", "Дата платежа", "Сумма платежа", "Валюта платежа", "Описание"],
                columns: &[
                    (Moment, "Дата операции"),
                    (Posted, "Дата платежа"),
                    (Card, "Номер карты"),
                    (Status, "Статус"),
                    (Amount, "Сумма операции"),
                    (Currency, "Валюта операции"),
                    (AccountAmount, "Сумма платежа"),
                    (AccountCurrency, "Валюта платежа"),
                    (Details, "Описание"),
                    (BankCategory, "Категория"),
                    (Mcc, "MCC"),
                ],
                amount_style: AmountStyle::Signed,
                description_fields: &[Details],
                debit_words: &[],
                credit_words: &[],
                pending_markers: &["pending", "в обработке"],
                declined_markers: &["failed", "declined", "отклонен"],
            }),
        },
        description_rules: vec![
            rule(
                "tbc-refund",
                r#"^Возврат средств по операции оплаты\s+(.+)$"#,
                StatementOperationKind::PurchaseRefund,
                &["merchant"],
                Dir::Income,
                CardCondition::Any,
            ),
            rule(
                "tbc-cancel",
                r#"^Отмена операции оплаты\s+(.+)$"#,
                StatementOperationKind::PurchaseRefund,
                &["merchant"],
                Dir::Income,
                CardCondition::Any,
            ),
            rule("tbc-fee", r#"^Комиссия"#, StatementOperationKind::BankFee, &[], Dir::Expense, CardCondition::Any),
            rule(
                "tbc-purchase",
                r#"^Оплата в\s+(.+)$"#,
                StatementOperationKind::Purchase,
                &["merchant"],
                Dir::Expense,
                CardCondition::Any,
            ),
        ],
    }
}

/// T-Bank «account turnover certificate», read from its text layer.
pub fn tbank_pdf() -> StatementProfile {
    StatementProfile {
        id: "tbank-pdf-v1".into(),
        bank_name: "Т-Банк".into(),
        file_names_the_bank: true,
        time_zone_id: "Europe/Moscow".into(),
        layout: Layout::PdfText {
            layout: StatementPdfTextLayout {
                signature_fragments: vec!["СПРАВКА О ДВИЖЕНИИ СРЕДСТВ".into(), "ТБАНК".into()],
                row_pattern: r#"^(\d{2}\.\d{2}\.\d{4})\s+(\d{2}\.\d{2}\.\d{4})\s+([+\-−–][\d\s  ]*[.,]\d{2})\s*(₽|\$|€)?\s+([+\-−–][\d\s  ]*[.,]\d{2})\s*(₽|\$|€)?\s+(.*?)\s+(\d{4}|—)\s*$"#.into(),
                time_pattern: r#"^(\d{2}:\d{2})\s+(\d{2}:\d{2})(?:\s+(.*))?$"#.into(),
                skip_patterns: vec![r#"АО\s*«ТБанк»"#.into(), r#"БИК\s*\d"#.into(), r#"ИНН\s*\d"#.into(), r#"^\s*\d{1,3}\s*$"#.into(), r#"^Дата и время"#.into(), r#"^операции\s+списания"#.into(), r#"^Руководитель"#.into(), r#"^С уважением"#.into(), r#"^Пополнения:"#.into(), r#"^Расходы:"#.into(), r#"^Сумма в валюте"#.into(), r#"^Описание операции"#.into()],
                contract_pattern: r#"Номер договора:\s*(\d+)"#.into(),
                account_pattern: r#"Номер лицевого сч[её]та:\s*(\d+)"#.into(),
                opened_pattern: r#"Дата заключения договора:\s*(\d{2}\.\d{2}\.\d{4})"#.into(),
                period_pattern: r#"за период с\s*(\d{2}\.\d{2}\.\d{4})\s*по\s*(\d{2}\.\d{2}\.\d{4})"#.into(),
                footer_income_pattern: r#"Пополнения:\s*([\d\s  ]+[.,]\d{2})"#.into(),
                footer_expense_pattern: r#"Расходы:\s*([\d\s  ]+[.,]\d{2})"#.into(),
            },
        },
        description_rules: vec![
            rule("tb-internal-contract", r#"^Внутренний перевод на договор\s+(\d+)"#, StatementOperationKind::OwnContractTransferOut, &["contract"], Dir::Any, CardCondition::Any),
            rule("tb-self-in", r#"^Перевод себе"#, StatementOperationKind::OwnContractTransferIn, &[], Dir::Income, CardCondition::Any),
            rule("tb-internal-from", r#"^Внутрибанковский перевод с договора\s+(\d+)"#, StatementOperationKind::OwnContractTransferIn, &["contract"], Dir::Income, CardCondition::Any),
            rule("tb-card-internal", r#"^Внутренний перевод на карту\s+(\d{4}\s+\d{2}\*+\s+\*+\s+\d{4})"#, StatementOperationKind::CardTransferOut, &["cardMask"], Dir::Any, CardCondition::Any),
            rule("tb-phone-out", r#"^Внешний перевод по номеру телефона\s+(\+?\d{10,15})"#, StatementOperationKind::SbpTransferOut, &["phone"], Dir::Any, CardCondition::Any),
            rule("tb-sbp-in", r#"^Пополнение\. Система быстрых платежей"#, StatementOperationKind::SbpTransferIn, &[], Dir::Income, CardCondition::Any),
            rule("tb-card-out", r#"^Перевод на карту другого банка"#, StatementOperationKind::CardTransferOut, &[], Dir::Any, CardCondition::Any),
            rule("tb-transfer-fee", r#"^Комиссия за перевод"#, StatementOperationKind::TransferFee, &[], Dir::Any, CardCondition::Any),
            rule("tb-fee", r#"^Комиссия"#, StatementOperationKind::BankFee, &[], Dir::Any, CardCondition::Any),
            rule("tb-savings-in", r#"^Пополнение Кубышки"#, StatementOperationKind::SavingsDeposit, &[], Dir::Any, CardCondition::Any),
            rule("tb-savings-out", r#"^Перевод средств из Кубышки"#, StatementOperationKind::SavingsWithdrawal, &[], Dir::Any, CardCondition::Any),
            rule("tb-notice-fee", r#"^Плата за "#, StatementOperationKind::BankFee, &[], Dir::Any, CardCondition::Any),
            rule("tb-credit-interest", r#"^Проценты по кредиту"#, StatementOperationKind::BankInterestCharge, &[], Dir::Any, CardCondition::Any),
            rule("tb-cashback", r#"^Кэшбэк за"#, StatementOperationKind::CashbackPayout, &[], Dir::Income, CardCondition::Any),
            rule("tb-compensation", r#"^Компенсация покупки"#, StatementOperationKind::CashbackCompensation, &[], Dir::Income, CardCondition::Any),
            rule("tb-cancel", r#"^Отмена операции оплаты\s+(.+)$"#, StatementOperationKind::PurchaseRefund, &["merchant"], Dir::Any, CardCondition::Any),
            rule("tb-refund", r#"^Возврат средств по операции оплаты\s+(.+)$"#, StatementOperationKind::PurchaseRefund, &["merchant"], Dir::Any, CardCondition::Any),
            rule("tb-loan-in", r#"^Получение займа"#, StatementOperationKind::LoanProceeds, &[], Dir::Any, CardCondition::Any),
            rule("tb-loan-out", r#"^(?:Досрочное )?[Пп]огашение займа"#, StatementOperationKind::LoanRepayment, &[], Dir::Any, CardCondition::Any),
            rule("tb-deposit-interest", r#"^(?:Выплата процентов|Проценты на остаток)"#, StatementOperationKind::DepositInterest, &[], Dir::Income, CardCondition::Any),
            rule("tb-cash-in", r#"^Внесение наличных"#, StatementOperationKind::CashDeposit, &[], Dir::Any, CardCondition::Any),
            rule("tb-service", r#"^Оплата услуг\s+(.+)$"#, StatementOperationKind::ServicePayment, &["merchant"], Dir::Any, CardCondition::Any),
            rule("tb-purchase", r#"^Оплата в\s+(.+)$"#, StatementOperationKind::Purchase, &["merchant"], Dir::Any, CardCondition::Any),
            rule("tb-card-purchase", r#"^([^А-Яа-яЁё]+)$"#, StatementOperationKind::Purchase, &["merchant"], Dir::Expense, CardCondition::Present),
            rule("tb-card-credit", r#"^([^А-Яа-яЁё]+)$"#, StatementOperationKind::CardCredit, &["merchant"], Dir::Income, CardCondition::Present),
        ],
    }
}

/// The same wording rules as the CSV, with amount anchors instead of delimited rows.
pub fn raiffeisen_pdf() -> StatementProfile {
    let mut profile = raiffeisen_csv();
    profile.id = "raiffeisen-pdf-v1".into();
    profile.layout = Layout::PdfText {
        layout: StatementPdfTextLayout {
            signature_fragments: vec![r#"СПРАВКА ОБ ОПЕРАЦИЯХ ПО СЧЕТУ"#.into(), r#"ДАТА ОПЕРАЦИИ"#.into(), r#"НОМЕР"#.into(), r#"СУММА В ВАЛЮТЕ"#.into(), r#"ДЕТАЛИ ОПЕРАЦИИ"#.into(), r#"ВЫПОЛНЕНА БАНКОМ"#.into(), r#"ДОКУМЕНТА"#.into(), r#"ОПЕРАЦИИ"#.into(), r#"СЧЕТА"#.into(), r#"КАРТЫ"#.into()],
            skip_patterns: vec![r#"^Справка об операциях по счету"#.into(), r#"^Дата выдачи:"#.into(), r#"^Период:"#.into(), r#"^Дата операции\s+Номер"#.into(), r#"^Выполнена банком\s+документа"#.into(), r#"^Продолжение на следующей странице"#.into(), r#"^Стр\.\s*\d+\s+из\s+\d+"#.into()],
            row_pattern: r#"^(.*?)\s*([+\-−–]\s*\d[\d\s  ]*,\d{2})\s*₽(?:\s+([+\-−–]\s*\d[\d\s  ]*,\d{2})\s*₽)?(?:\s+(?!\*\d{4}\s*$)(.*?))?(?:\s+\*(\d{4}))?\s*$"#.into(),
            time_pattern: r#"^(\d{2}\.\d{2}\.\d{4}\s+\d{2}:\d{2})(?:\s+(.*))?$"#.into(),
            contract_pattern: r#"(?!)"#.into(),
            account_pattern: r#"Номер счета:\s*([\d ]*\d)"#.into(),
            opened_pattern: r#"(?!)"#.into(),
            period_pattern: r#"Период:\s*с\s+(\d{2}\.\d{2}\.\d{4})\s+по\s+(\d{2}\.\d{2}\.\d{4})"#.into(),
            footer_income_pattern: r#"^Всего поступлений\s+([+\-−–]?\s*\d[\d\s  ]*,\d{2})"#.into(),
            footer_expense_pattern: r#"^Всего расходов\s+([+\-−–]?\s*\d[\d\s  ]*,\d{2})"#.into(),
        },
    };
    profile
}
