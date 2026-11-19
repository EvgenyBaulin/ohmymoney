//! One format of a bank message and its file: the pattern on the first line, then sections.

use core_kit::kit::text;

use crate::quick_entry::bank_message::{BankBrand, BankOperation};

/// What a group of the pattern holds.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SmsColumn {
    Income,
    Outcome,
    OpIncome,
    OpOutcome,
    Fee,
    Cashback,
    Balance,
    AvailableBalance,
    Instrument,
    OpInstrument,
    Payee,
    Comment,
    Card,
    Account,
    Mcc,
    Syncid,
    Time,
    /// A date written by the pattern after «date#»: `dd.MM.yyyy`, `HH:mm`.
    Date(String),
    Skip,
}

const DATE_PREFIX: &str = "date#";

impl SmsColumn {
    pub fn from_name(name: &str) -> Option<SmsColumn> {
        let trimmed = text::trimmed_spaces(name);
        Some(match trimmed {
            "" => Self::Skip,
            "income" => Self::Income,
            "outcome" => Self::Outcome,
            "op_income" => Self::OpIncome,
            "op_outcome" => Self::OpOutcome,
            "fee" => Self::Fee,
            "cashback" => Self::Cashback,
            "balance" => Self::Balance,
            "av_balance" => Self::AvailableBalance,
            "instrument" => Self::Instrument,
            "op_instrument" => Self::OpInstrument,
            "payee" => Self::Payee,
            "comment" => Self::Comment,
            "card" => Self::Card,
            "account" => Self::Account,
            "mcc" => Self::Mcc,
            "syncid" => Self::Syncid,
            "time" => Self::Time,
            _ => {
                let pattern = trimmed.strip_prefix(DATE_PREFIX)?;
                if pattern.is_empty() {
                    return None;
                }
                Self::Date(pattern.to_string())
            }
        })
    }

    pub fn name(&self) -> String {
        match self {
            Self::Skip => "",
            Self::Income => "income",
            Self::Outcome => "outcome",
            Self::OpIncome => "op_income",
            Self::OpOutcome => "op_outcome",
            Self::Fee => "fee",
            Self::Cashback => "cashback",
            Self::Balance => "balance",
            Self::AvailableBalance => "av_balance",
            Self::Instrument => "instrument",
            Self::OpInstrument => "op_instrument",
            Self::Payee => "payee",
            Self::Comment => "comment",
            Self::Card => "card",
            Self::Account => "account",
            Self::Mcc => "mcc",
            Self::Syncid => "syncid",
            Self::Time => "time",
            Self::Date(pattern) => return format!("{DATE_PREFIX}{pattern}"),
        }
        .to_string()
    }

    pub(crate) fn carries_operation_amount(&self) -> bool {
        matches!(self, Self::Income | Self::Outcome | Self::OpIncome | Self::OpOutcome | Self::Fee | Self::Cashback)
    }
}

/// What is wrong with a format, as a key of the string catalogue and its arguments.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SmsFormatProblem {
    NotText,
    MissingPattern,
    InvalidPattern,
    MissingColumns,
    UnknownColumn(String),
    DuplicateColumn(String),
    BadDateFormat(String),
    UnknownOperation(String),
    UnknownSection(String),
    GroupCountMismatch { groups: usize, columns: usize },
    NoExamples,
    ExampleDoesNotMatch(usize),
    ExampleUnreadable { number: usize, column: String },
    ExampleMatchesOther { number: usize, other: String },
    BadCategoryFile,
    BadSenders,
}

impl SmsFormatProblem {
    pub fn key(&self) -> &'static str {
        match self {
            Self::NotText => "smsFormat.problem.notText",
            Self::MissingPattern => "smsFormat.problem.missingPattern",
            Self::InvalidPattern => "smsFormat.problem.invalidPattern",
            Self::MissingColumns => "smsFormat.problem.missingColumns",
            Self::UnknownColumn(_) => "smsFormat.problem.unknownColumn",
            Self::DuplicateColumn(_) => "smsFormat.problem.duplicateColumn",
            Self::BadDateFormat(_) => "smsFormat.problem.badDateFormat",
            Self::UnknownOperation(_) => "smsFormat.problem.unknownOperation",
            Self::UnknownSection(_) => "smsFormat.problem.unknownSection",
            Self::GroupCountMismatch { .. } => "smsFormat.problem.groupCountMismatch",
            Self::NoExamples => "smsFormat.problem.noExamples",
            Self::ExampleDoesNotMatch(_) => "smsFormat.problem.exampleDoesNotMatch",
            Self::ExampleUnreadable { .. } => "smsFormat.problem.exampleUnreadable",
            Self::ExampleMatchesOther { .. } => "smsFormat.problem.exampleMatchesOther",
            Self::BadCategoryFile => "smsFormat.problem.badCategoryFile",
            Self::BadSenders => "smsFormat.problem.badSenders",
        }
    }

    pub fn arguments(&self) -> Vec<String> {
        match self {
            Self::UnknownColumn(name)
            | Self::DuplicateColumn(name)
            | Self::BadDateFormat(name)
            | Self::UnknownOperation(name)
            | Self::UnknownSection(name) => vec![name.clone()],
            Self::GroupCountMismatch { groups, columns } => vec![groups.to_string(), columns.to_string()],
            Self::ExampleDoesNotMatch(number) => vec![number.to_string()],
            Self::ExampleUnreadable { number, column } => vec![number.to_string(), column.clone()],
            Self::ExampleMatchesOther { number, other } => vec![number.to_string(), other.clone()],
            _ => Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SmsFormat {
    pub id: String,
    pub bank: BankBrand,
    pub pattern: String,
    pub columns: Vec<SmsColumn>,
    pub operation: Option<BankOperation>,
    pub examples: Vec<String>,
}

const COLUMNS_MARKER: &str = "-----COLUMNS-----";
const EXAMPLE_MARKER: &str = "-----EXAMPLE-----";
const OPERATION_MARKER: &str = "-----OPERATION-----";
const BANK_MARKER: &str = "-----BANK-----";

impl SmsFormat {
    pub fn new(id: &str, pattern: &str, columns: Vec<SmsColumn>, examples: Vec<String>) -> Self {
        SmsFormat {
            id: id.into(),
            bank: BankBrand::Unknown,
            pattern: pattern.into(),
            columns,
            operation: None,
            examples,
        }
    }

    /// A format with no column of money is an informational message: a code, a notice.
    pub fn is_informational(&self) -> bool {
        !self.columns.iter().any(SmsColumn::carries_operation_amount)
    }

    pub fn parse(file_text: &str, id: &str) -> Result<SmsFormat, SmsFormatProblem> {
        let unified = file_text.replace("\r\n", "\n").replace('\r', "\n");
        let mut pattern: Option<&str> = None;
        let mut sections: Vec<(&str, Vec<&str>)> = Vec::new();
        for line in unified.split('\n') {
            if line.starts_with("-----") && line.ends_with("-----") && text::count(line) > 10 {
                sections.push((line, Vec::new()));
            } else if sections.is_empty() {
                if pattern.is_none() && !text::trimmed_spaces(line).is_empty() {
                    pattern = Some(line);
                }
            } else if let Some(last) = sections.last_mut() {
                last.1.push(line);
            }
        }
        let pattern = pattern.ok_or(SmsFormatProblem::MissingPattern)?;
        let mut columns: Option<Vec<SmsColumn>> = None;
        let mut operation = None;
        let mut bank = BankBrand::Unknown;
        let mut examples = Vec::new();
        for (name, lines) in sections {
            let joined = lines.join("\n");
            let body = joined.trim_matches(|c: char| text::is_whitespace_or_newline(c) && !text::is_whitespace_only(c));
            match name {
                COLUMNS_MARKER => {
                    let mut parsed = Vec::new();
                    for column in body.split(';') {
                        let found = SmsColumn::from_name(column)
                            .ok_or_else(|| SmsFormatProblem::UnknownColumn(text::trimmed_spaces(column).to_string()))?;
                        parsed.push(found);
                    }
                    columns = Some(parsed);
                }
                OPERATION_MARKER => {
                    let name = text::trimmed(body);
                    operation = Some(
                        BankOperation::from_raw_value(name)
                            .ok_or_else(|| SmsFormatProblem::UnknownOperation(name.to_string()))?,
                    );
                }
                BANK_MARKER => bank = BankBrand::from_raw_value(text::trimmed(body)).unwrap_or(BankBrand::Unknown),
                EXAMPLE_MARKER => {
                    if !body.is_empty() {
                        examples.push(body.to_string());
                    }
                }
                other => return Err(SmsFormatProblem::UnknownSection(other.to_string())),
            }
        }
        let columns = columns.filter(|c| !c.is_empty()).ok_or(SmsFormatProblem::MissingColumns)?;
        Ok(SmsFormat { id: id.into(), bank, pattern: pattern.into(), columns, operation, examples })
    }

    pub fn file_text(&self) -> String {
        let mut out = vec![
            self.pattern.clone(),
            COLUMNS_MARKER.into(),
            self.columns.iter().map(|c| c.name()).collect::<Vec<_>>().join(";"),
        ];
        if let Some(operation) = self.operation {
            out.push(OPERATION_MARKER.into());
            out.push(operation.raw_value().into());
        }
        if self.bank != BankBrand::Unknown {
            out.push(BANK_MARKER.into());
            out.push(self.bank.raw_value().into());
        }
        for example in &self.examples {
            out.push(EXAMPLE_MARKER.into());
            out.push(example.clone());
        }
        out.join("\n") + "\n"
    }
}
