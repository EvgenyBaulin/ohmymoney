//! Errors raised by the calculation core. Messages never contain amounts, notes, people or
//! category names: logs must stay free of personal data.

use std::fmt;

/// What went wrong in the core, as a stable name the interface turns into a message.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CoreError {
    AmountOutOfRange,
    DivisionByZero,
    MalformedExpression { position: i64 },
    EmptyInput,
    UnknownCurrency(String),
    InvalidDate,
    UnbalancedSplit,
    InvalidArchive { reason: ArchiveProblem },
    UnsupportedSchemaVersion { found: i64, supported: i64 },
}

/// Why an archive could not be read; the raw values are the stable names the archive code logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArchiveProblem {
    NotAZipContainer,
    ManifestMissing,
    ManifestUnreadable,
    ChecksumMismatch,
    RowCountMismatch,
    WrongPassword,
    UnsupportedFormatVersion,
    Truncated,
}

impl ArchiveProblem {
    pub fn raw_value(self) -> &'static str {
        match self {
            Self::NotAZipContainer => "notAZipContainer",
            Self::ManifestMissing => "manifestMissing",
            Self::ManifestUnreadable => "manifestUnreadable",
            Self::ChecksumMismatch => "checksumMismatch",
            Self::RowCountMismatch => "rowCountMismatch",
            Self::WrongPassword => "wrongPassword",
            Self::UnsupportedFormatVersion => "unsupportedFormatVersion",
            Self::Truncated => "truncated",
        }
    }

    pub fn from_raw_value(raw: &str) -> Option<Self> {
        [
            Self::NotAZipContainer,
            Self::ManifestMissing,
            Self::ManifestUnreadable,
            Self::ChecksumMismatch,
            Self::RowCountMismatch,
            Self::WrongPassword,
            Self::UnsupportedFormatVersion,
            Self::Truncated,
        ]
        .into_iter()
        .find(|problem| problem.raw_value() == raw)
    }
}

impl fmt::Display for CoreError {
    // Only the name of the error and its counters: the currency code is the one free text, and
    // it is a code, not something the owner wrote.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AmountOutOfRange => write!(f, "amountOutOfRange"),
            Self::DivisionByZero => write!(f, "divisionByZero"),
            Self::MalformedExpression { position } => {
                write!(f, "malformedExpression(position: {position})")
            }
            Self::EmptyInput => write!(f, "emptyInput"),
            Self::UnknownCurrency(code) => write!(f, "unknownCurrency({code})"),
            Self::InvalidDate => write!(f, "invalidDate"),
            Self::UnbalancedSplit => write!(f, "unbalancedSplit"),
            Self::InvalidArchive { reason } => {
                write!(f, "invalidArchive(reason: {})", reason.raw_value())
            }
            Self::UnsupportedSchemaVersion { found, supported } => {
                write!(f, "unsupportedSchemaVersion(found: {found}, supported: {supported})")
            }
        }
    }
}

impl std::error::Error for CoreError {}
