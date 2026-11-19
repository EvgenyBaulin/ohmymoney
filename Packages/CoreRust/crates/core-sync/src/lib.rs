//! The exchange of the OhMyMoney core: the journal files devices leave in a shared folder, their
//! merge — a function of the set of versions, so the order in which files arrive never matters —,
//! the conflicts that wait for the owner, the history of a row, and the sealed form of a file. A
//! port of the Swift target `CoreSync`: the same files byte for byte, the same winners, the same
//! conflicts.
//!
//! Nothing here performs I/O: the folder, the database and the stored state are seams the
//! platform supplies. Nothing here panics on data, and nothing here is unsafe.

#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod change_history;
pub mod exchange_file_transport;
mod instant_calendar;
pub mod sealed_payload_codec;
pub mod swift_text;
pub mod sync_disposition;
pub mod sync_format;
pub mod sync_row_role;
pub mod sync_seams;
pub mod sync_state;

pub use change_history::{
    Change, ChangeHistory, ChangeRecord, FieldChange, FieldChangeScope, HistoryEvent, HistoryEventKind,
};
pub use exchange_file_transport::{ExchangeFileInfo, ExchangeFileTransport, ExchangeTransportError};
pub use sealed_payload_codec::SealedPayloadCodec;
pub use swift_text::Text;
pub use sync_disposition::{DeviceConflict, SyncDisposition};
pub use sync_format::{
    Fields, IdentityCodec, JournalCoder, JournalFile, PayloadCodec, RecordKey, SeamError, SyncDevice, SyncEntry,
    SyncError, SyncFormat, SyncInstant, SyncOp, SyncValue, VersionStamp, field, fields,
};
pub use sync_row_role::SyncRowRole;
pub use sync_seams::{
    InMemoryApplier, InMemoryFolder, InMemoryStateStore, JournalFolder, JournalWriter, RecordApplier, SyncReport,
    SyncRun, SyncStateStore,
};
pub use sync_state::{KnownDevice, RecordVersion, ResolvedRecord, SyncState};
