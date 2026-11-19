//! Storage of whole encrypted exchange files, behind the exchange.

use core_kit::Instant;

/// A remote file, with no row contents or device display name in its metadata.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ExchangeFileInfo {
    pub name: String,
    pub modified: Instant,
}

impl ExchangeFileInfo {
    pub fn new(name: &str, modified: Instant) -> ExchangeFileInfo {
        ExchangeFileInfo { name: name.to_string(), modified }
    }
}

/// Storage of whole encrypted exchange files. Calls block and belong off the main thread.
/// Ordering, outbox retirement and conflicts belong to the exchange, never to this transport.
pub trait ExchangeFileTransport: Send + Sync {
    /// All committed files, including every page of a remote listing. No temporary files.
    fn files(&self) -> Result<Vec<ExchangeFileInfo>, ExchangeTransportError>;
    fn read_file(&self, name: &str) -> Result<Vec<u8>, ExchangeTransportError>;
    /// Commit whole bytes atomically. Without `replacing`, an existing file must either have
    /// identical bytes (a retry after a lost acknowledgement) or be refused. Snapshots alone
    /// may be replaced. A failed request must not be reported as a successful commit.
    fn write_file(&self, name: &str, data: &[u8], replacing: bool) -> Result<(), ExchangeTransportError>;
}

/// Transport errors carry no server response, account information, paths or financial data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExchangeTransportError {
    Unavailable,
    Missing,
    Malformed,
    FileChanged,
    MainThread,
}

impl std::fmt::Display for ExchangeTransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            ExchangeTransportError::Unavailable => "unavailable",
            ExchangeTransportError::Missing => "missing",
            ExchangeTransportError::Malformed => "malformed",
            ExchangeTransportError::FileChanged => "fileChanged",
            ExchangeTransportError::MainThread => "mainThread",
        };
        f.write_str(name)
    }
}

impl std::error::Error for ExchangeTransportError {}
