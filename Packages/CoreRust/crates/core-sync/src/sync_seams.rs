//! The seams. The platform layers (a security-scoped folder on iOS and macOS, the database)
//! implement these; the core only calls them. Nothing in this crate performs I/O.

use std::collections::{BTreeMap, HashSet};
use std::sync::Mutex;

use crate::sealed_payload_codec::SealedPayloadCodec;
use crate::sync_format::{
    IdentityCodec, JournalCoder, JournalFile, PayloadCodec, RecordKey, SeamError, SyncDevice, SyncEntry, SyncError,
    SyncFormat,
};
use crate::sync_state::{ResolvedRecord, SyncState};

/// The shared folder, as the exchange needs it. `put` + `rename` is the two-step write that keeps
/// a half-written file out of sight; an implementation may not make a file visible under its
/// final name any other way.
pub trait JournalFolder: Send + Sync {
    fn list_names(&self) -> Result<Vec<String>, SeamError>;
    fn read(&self, name: &str) -> Result<Vec<u8>, SeamError>;
    /// Writes `data` whole under a temporary name (`SyncFormat::TEMPORARY_PREFIX…`).
    fn put(&self, temporary_name: &str, data: &[u8]) -> Result<(), SeamError>;
    /// Makes a finished temporary file appear under its final name, atomically.
    fn rename(&self, temporary_name: &str, name: &str) -> Result<(), SeamError>;
}

/// Receives changed resolved rows, including own versions that a replaced database may lack.
/// It must be an idempotent upsert:
/// a failed batch is offered again. Soft delete: deleted rows stay as rows.
/// Failing leaves the exchange state untouched, so nothing is marked applied.
pub trait RecordApplier: Send + Sync {
    fn apply(&self, records: &[ResolvedRecord]) -> Result<(), SeamError>;
}

/// Where `SyncState` lives between runs (the app decides: a table, a file, defaults).
pub trait SyncStateStore: Send + Sync {
    fn load(&self) -> Result<SyncState, SeamError>;
    fn save(&self, state: &SyncState) -> Result<(), SeamError>;
}

/// What one run did. Counts and file names only: no amounts, no row contents.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncReport {
    pub files_applied: i64,
    pub files_already_applied: i64,
    pub files_refused: BTreeMap<String, SyncError>,
    pub records_changed: i64,
    pub conflicts_open: i64,
}

impl SyncReport {
    /// Plain files refused because their device already writes sealed ones.
    pub fn plain_refused(&self) -> i64 {
        self.files_refused.values().filter(|error| **error == SyncError::PlainAfterSealed).count() as i64
    }

    /// `key=value` pairs for the log, nothing else.
    pub fn log_pairs(&self) -> Vec<(&'static str, i64)> {
        vec![
            ("files", self.files_applied),
            ("skipped", self.files_already_applied),
            ("refused", self.files_refused.len() as i64),
            ("records", self.records_changed),
            ("conflicts", self.conflicts_open),
        ]
    }
}

/// Reads every journal in the folder, applies what is new, remembers it. Safe to run any number
/// of times, in any file order, after a crash at any point.
pub struct SyncRun {
    pub own_device_id: String,
    pub codec: Box<dyn PayloadCodec>,
}

impl SyncRun {
    pub fn new(own_device_id: &str) -> SyncRun {
        SyncRun { own_device_id: own_device_id.to_string(), codec: Box::new(IdentityCodec) }
    }

    pub fn with_codec(own_device_id: &str, codec: Box<dyn PayloadCodec>) -> SyncRun {
        SyncRun { own_device_id: own_device_id.to_string(), codec }
    }

    pub fn run(
        &self,
        folder: &dyn JournalFolder,
        applier: &dyn RecordApplier,
        store: &dyn SyncStateStore,
    ) -> Result<SyncReport, SeamError> {
        let mut state = store.load()?;
        let mut report = SyncReport::default();
        let mut touched: HashSet<RecordKey> = HashSet::new();
        let mut names = folder.list_names()?;
        names.sort_by(|a, b| crate::swift_text::order(a, b));
        let codec = self.codec.as_ref();
        let mut take = |name: String, bytes: &[u8], sealed: bool| {
            let was_applied = state.is_applied(&name);
            let refused = !sealed
                && !was_applied
                && SyncFormat::parse_file_name(&name)
                    .is_some_and(|(device, sequence)| state.refuses_plain(&device, sequence));
            let outcome = if refused {
                Err(SyncError::PlainAfterSealed)
            } else {
                JournalCoder::decode_named(bytes, codec, &name).and_then(|file| {
                    touched.extend(state.ingest(&file, &name, bytes)?);
                    // Only a file that opened with the key proves the device seals, and only such
                    // a file says what it opens: a plain one switches nobody to a newer envelope.
                    if sealed {
                        state.note_sealed(&file.device_id, file.sequence, file.opens_envelope);
                    }
                    Ok(was_applied)
                })
            };
            match outcome {
                Ok(true) => report.files_already_applied += 1,
                Ok(false) => report.files_applied += 1,
                // A torn, newer or changed file: not applied, not remembered; the next run tries
                // again.
                Err(error) => {
                    report.files_refused.insert(name, error);
                }
            }
        };
        // Sealed files as they come, plain ones after, so a plain file is judged against every
        // sealed file of its device in the folder, whatever the order of the listing.
        let mut plain: Vec<(String, Vec<u8>)> = Vec::new();
        for name in names {
            if SyncFormat::parse_file_name(&name).is_none() {
                continue;
            }
            let bytes = folder.read(&name)?;
            if SealedPayloadCodec::is_sealed(&bytes) {
                take(name, &bytes, true);
            } else {
                plain.push((name, bytes));
            }
        }
        for (name, bytes) in plain {
            take(name, &bytes, false);
        }
        let mut keys: Vec<RecordKey> = touched.into_iter().collect();
        keys.sort();
        let changes: Vec<ResolvedRecord> = keys
            .iter()
            .filter_map(|key| state.resolve(key))
            // Own versions go to the applier too: the database may have been replaced while the
            // device id stayed, and the applier keeps whatever newer the database holds.
            .collect();
        // The batch first, the memory after: a crash in between only repeats an idempotent upsert.
        applier.apply(&changes)?;
        store.save(&state)?;
        report.records_changed = changes.len() as i64;
        report.conflicts_open = state.conflicts().len() as i64;
        Ok(report)
    }
}

/// Writes this device's journal files.
pub struct JournalWriter {
    pub device_id: String,
    pub device_name: String,
    pub codec: Box<dyn PayloadCodec>,
    /// Seal every file to its own name (the second envelope): only once every other device
    /// opens it (`SyncState::every_peer_opens`).
    pub binds_name: bool,
    /// What the files say this build opens (`JournalFile::opens_envelope`).
    pub opens_envelope: Option<i64>,
}

impl JournalWriter {
    pub fn new(device_id: &str, device_name: &str) -> JournalWriter {
        Self::with_codec(device_id, device_name, Box::new(IdentityCodec))
    }

    pub fn with_codec(device_id: &str, device_name: &str, codec: Box<dyn PayloadCodec>) -> JournalWriter {
        JournalWriter {
            device_id: device_id.to_string(),
            device_name: device_name.to_string(),
            codec,
            binds_name: false,
            opens_envelope: None,
        }
    }

    /// One file for `entries`, numbered after this device's last file in the folder. `None` when
    /// there is nothing to write.
    pub fn write(&self, entries: &[SyncEntry], folder: &dyn JournalFolder) -> Result<Option<String>, SeamError> {
        if entries.is_empty() {
            return Ok(None);
        }
        if !SyncDevice::is_valid(&self.device_id) || !entries.iter().all(SyncEntry::is_well_formed) {
            return Err(Box::new(SyncError::Malformed));
        }
        let last = folder
            .list_names()?
            .iter()
            .filter_map(|name| SyncFormat::parse_file_name(name))
            .filter(|(device, _)| crate::swift_text::equal(device, &self.device_id))
            .map(|(_, sequence)| sequence)
            .max();
        let mut file = JournalFile::new(&self.device_id, &self.device_name, last.unwrap_or(-1) + 1, entries.to_vec());
        file.opens_envelope = self.opens_envelope;
        let data = if self.binds_name {
            JournalCoder::encode_named(&file, self.codec.as_ref())?
        } else {
            JournalCoder::encode(&file, self.codec.as_ref())?
        };
        let temporary = format!("{}{}", SyncFormat::TEMPORARY_PREFIX, file.name());
        folder.put(&temporary, &data)?;
        folder.rename(&temporary, &file.name())?;
        Ok(Some(file.name()))
    }
}

// MARK: - In-memory fakes

fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// For tests and for layers built before their real storage exists.
#[derive(Debug, Default)]
pub struct InMemoryFolder {
    files: Mutex<BTreeMap<String, Vec<u8>>>,
}

impl InMemoryFolder {
    pub fn new() -> InMemoryFolder {
        InMemoryFolder::default()
    }

    /// Test hook: a file as another device's crash could have left it.
    pub fn plant(&self, name: &str, data: &[u8]) {
        locked(&self.files).insert(name.to_string(), data.to_vec());
    }
}

impl JournalFolder for InMemoryFolder {
    fn list_names(&self) -> Result<Vec<String>, SeamError> {
        Ok(locked(&self.files).keys().cloned().collect())
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, SeamError> {
        locked(&self.files).get(name).cloned().ok_or_else(|| Box::new(SyncError::Malformed) as SeamError)
    }

    fn put(&self, temporary_name: &str, data: &[u8]) -> Result<(), SeamError> {
        locked(&self.files).insert(temporary_name.to_string(), data.to_vec());
        Ok(())
    }

    fn rename(&self, temporary_name: &str, name: &str) -> Result<(), SeamError> {
        let mut files = locked(&self.files);
        let data = files.remove(temporary_name).ok_or_else(|| Box::new(SyncError::Malformed) as SeamError)?;
        files.insert(name.to_string(), data);
        Ok(())
    }
}

#[derive(Debug, Default)]
struct ApplierState {
    rows: BTreeMap<RecordKey, ResolvedRecord>,
    failures: usize,
}

#[derive(Debug, Default)]
pub struct InMemoryApplier {
    state: Mutex<ApplierState>,
}

impl InMemoryApplier {
    pub fn new() -> InMemoryApplier {
        InMemoryApplier::default()
    }

    pub fn records(&self) -> BTreeMap<RecordKey, ResolvedRecord> {
        locked(&self.state).rows.clone()
    }

    /// The next `count` calls fail, changing nothing.
    pub fn fail_next(&self, count: usize) {
        locked(&self.state).failures = count;
    }
}

impl RecordApplier for InMemoryApplier {
    fn apply(&self, records: &[ResolvedRecord]) -> Result<(), SeamError> {
        let mut state = locked(&self.state);
        if state.failures > 0 {
            state.failures -= 1;
            return Err(Box::new(SyncError::Malformed));
        }
        for record in records {
            state.rows.insert(record.key.clone(), record.clone());
        }
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct InMemoryStateStore {
    state: Mutex<SyncState>,
}

impl InMemoryStateStore {
    pub fn new() -> InMemoryStateStore {
        InMemoryStateStore::default()
    }
}

impl SyncStateStore for InMemoryStateStore {
    fn load(&self) -> Result<SyncState, SeamError> {
        Ok(locked(&self.state).clone())
    }

    fn save(&self, state: &SyncState) -> Result<(), SeamError> {
        *locked(&self.state) = state.clone();
        Ok(())
    }
}
