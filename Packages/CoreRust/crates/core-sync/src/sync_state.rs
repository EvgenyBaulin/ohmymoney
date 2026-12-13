//! The ledger and the memory of the exchange on one device.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use core_archive::json::{self, JsonValue};

use crate::swift_text::Text;
use crate::sync_format::{
    Decoded, Fields, JournalFile, RecordKey, SyncError, SyncFormat, SyncOp, Undecodable, VersionStamp, decode_array,
    decode_fields, decode_int, decode_op, decode_stamp, decode_stamps, decode_string, field, fields_json, member,
    optional_member, stamp_json, stamps_json,
};

/// One version of one row, as some journal said it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordVersion {
    pub stamp: VersionStamp,
    pub op: SyncOp,
    pub fields: Fields,
    pub base: Option<VersionStamp>,
    /// The versions this one settles besides `base` (see `SyncEntry::resolves`).
    pub resolves: Option<Vec<VersionStamp>>,
    /// Sequence of the file and place in it: two edits of one row in the same second by the same
    /// device still have a fixed order, so the winner never depends on which file came first.
    pub sequence: i64,
    pub index: i64,
}

impl RecordVersion {
    pub fn precedes(a: &RecordVersion, b: &RecordVersion) -> bool {
        Self::order(a, b) == Ordering::Less
    }

    fn order(a: &RecordVersion, b: &RecordVersion) -> Ordering {
        a.stamp.cmp(&b.stamp).then(a.sequence.cmp(&b.sequence)).then(a.index.cmp(&b.index))
    }

    /// The value of a column of this version.
    pub fn field(&self, name: &str) -> Option<&crate::SyncValue> {
        field(&self.fields, name)
    }
}

/// What a row is, once every version seen so far is weighed (see `SyncState::resolve`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRecord {
    pub key: RecordKey,
    pub winner: RecordVersion,
    /// Versions made apart from the winner and lost to it: kept so a person can look at them.
    pub conflicts: Vec<RecordVersion>,
}

impl ResolvedRecord {
    pub fn is_deleted(&self) -> bool {
        self.winner.op == SyncOp::Deleted
    }

    pub fn fields(&self) -> &Fields {
        &self.winner.fields
    }

    pub fn field(&self, name: &str) -> Option<&crate::SyncValue> {
        self.winner.field(name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct AppliedFile {
    pub byte_count: i64,
    pub checksum: u64,
}

/// A device as its newest journal file names it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KnownDevice {
    pub name: String,
    /// The sequence of the file the name was read from: a later file's name wins.
    pub sequence: i64,
}

/// The ledger and the memory of the exchange on one device: which files are applied and every
/// version of every row they carried. It is a value, persisted by the app through
/// `SyncStateStore`; it never touches a disk or a database itself.
///
/// The rules, all of them functions of the *set* of versions — so the order in which files
/// arrive can not matter:
/// - the winner of a row is the version with the greatest (`updatedAt`, `deviceId`), then
///   (file sequence, place in file); a delete is a version like any other, so a newer update
///   brings a deleted row back and a newer delete removes it;
/// - a version is *superseded* when a later version names it (transitively) as its `base`;
///   every version that is not superseded and is not the winner is a conflict: an edit made
///   apart, which the winner overruled. Nothing is dropped;
/// - a delete and an edit made apart wait for nobody: the later stands (`contested`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SyncState {
    pub(crate) files: BTreeMap<Text, AppliedFile>,
    pub(crate) versions: BTreeMap<RecordKey, Vec<RecordVersion>>,
    /// The names the devices gave themselves, by device id, for the history of a row. Absent in
    /// a state saved before names were kept: it fills from the next file of each device.
    pub(crate) devices: Option<BTreeMap<Text, KnownDevice>>,
    /// By device id: the lowest sequence of a sealed file of that device that opened with the
    /// key. A plain file of the device numbered after it is refused (`refuses_plain`).
    pub(crate) sealed_since: Option<BTreeMap<Text, i64>>,
    /// By device id: the newest sealed envelope the device said it opens.
    pub(crate) envelopes: Option<BTreeMap<Text, i64>>,
}

impl SyncState {
    pub fn new() -> SyncState {
        SyncState::default()
    }

    /// A sealed file of `device_id` opened with the key: from now on its plain files after
    /// `sequence` are refused. `opens_envelope` is what the file says the device opens; it is
    /// heard only here, never from a plain file — anyone with access to the folder can plant one,
    /// and believing it would switch this device to an envelope an older build can not open.
    pub fn note_sealed(&mut self, device_id: &str, sequence: i64, opens_envelope: Option<i64>) {
        let known = self.sealed_since.get_or_insert_with(BTreeMap::new);
        let entry = known.entry(Text::from(device_id)).or_insert(sequence);
        *entry = (*entry).min(sequence);
        if let Some(opens) = opens_envelope {
            // The highest a device ever said: a build is not taken back.
            let seen = self.envelopes.get_or_insert_with(BTreeMap::new);
            let entry = seen.entry(Text::from(device_id)).or_insert(opens);
            *entry = (*entry).max(opens);
        }
    }

    /// Whether a plain file of `device_id` numbered `sequence` can only have been planted: the
    /// device wrote a sealed file before it.
    pub fn refuses_plain(&self, device_id: &str, sequence: i64) -> bool {
        self.sealed_since
            .as_ref()
            .and_then(|known| known.get(&Text::from(device_id)))
            .is_some_and(|first| sequence > *first)
    }

    /// Whether every other device this one has heard from opens `envelope`: only then may this
    /// device write it. With nobody heard from yet, no.
    pub fn every_peer_opens(&self, envelope: i64, own_device_id: &str) -> bool {
        let peers: BTreeSet<String> = self
            .files
            .keys()
            .filter_map(|name| SyncFormat::parse_file_name(&name.0).map(|(device, _)| device))
            .filter(|device| !crate::swift_text::equal(device, own_device_id))
            .collect();
        if peers.is_empty() {
            return false;
        }
        peers.iter().all(|device| {
            self.envelopes.as_ref().and_then(|known| known.get(&Text::from(device.as_str()))).copied().unwrap_or(1)
                >= envelope
        })
    }

    pub fn applied_file_names(&self) -> BTreeSet<String> {
        self.files.keys().map(|name| name.0.clone()).collect()
    }

    pub fn is_applied(&self, name: &str) -> bool {
        self.files.contains_key(&Text::from(name))
    }

    /// Adds a file. Idempotent: the same file again changes nothing; the same name with other
    /// bytes is refused. Returns the rows whose resolved value changed.
    pub fn ingest(&mut self, file: &JournalFile, name: &str, bytes: &[u8]) -> Result<HashSet<RecordKey>, SyncError> {
        let named = SyncFormat::parse_file_name(name);
        if named
            .as_ref()
            .map(|(device, sequence)| crate::swift_text::equal(device, &file.device_id) && *sequence == file.sequence)
            != Some(true)
        {
            return Err(SyncError::NameMismatch);
        }
        let fingerprint = AppliedFile { byte_count: bytes.len() as i64, checksum: Self::checksum(bytes) };
        if let Some(known) = self.files.get(&Text::from(name)) {
            if *known != fingerprint {
                return Err(SyncError::FileChanged { name: name.to_string() });
            }
            return Ok(HashSet::new());
        }
        let mut touched: HashSet<RecordKey> = HashSet::new();
        let mut before: HashMap<RecordKey, Option<ResolvedRecord>> = HashMap::new();
        for (index, entry) in file.entries.iter().enumerate() {
            let key = entry.key();
            if !before.contains_key(&key) {
                before.insert(key.clone(), self.resolve(&key));
            }
            let version = RecordVersion {
                stamp: VersionStamp { updated_at: entry.updated_at.clone(), device_id: file.device_id.clone() },
                op: entry.op,
                fields: entry.fields.clone(),
                base: entry.base.clone(),
                resolves: entry.resolves.clone(),
                sequence: file.sequence,
                index: index as i64,
            };
            let list = self.versions.entry(key.clone()).or_default();
            if !list.contains(&version) {
                list.push(version);
                list.sort_by(RecordVersion::order);
            }
            touched.insert(key);
        }
        self.files.insert(Text::from(name), fingerprint);
        let mut known = self.devices.take().unwrap_or_default();
        let newer =
            known.get(&Text::from(file.device_id.as_str())).map_or(-1, |device| device.sequence) <= file.sequence;
        if newer && !file.device_name.is_empty() {
            known.insert(
                Text::from(file.device_id.as_str()),
                KnownDevice { name: file.device_name.clone(), sequence: file.sequence },
            );
        }
        self.devices = Some(known);
        // `file.opens_envelope` is not heard here: only a file that opened with the key may say
        // it (`note_sealed`).
        Ok(touched.into_iter().filter(|key| self.resolve(key) != before.get(key).cloned().flatten()).collect())
    }

    pub fn resolve(&self, key: &RecordKey) -> Option<ResolvedRecord> {
        let list = self.versions.get(key)?;
        if list.is_empty() {
            return None;
        }
        // Everything some version builds on is superseded. What an owner's choice settled
        // (`resolves`, and what that builds on) is also never the winner, however late its stamp:
        // the settling edit stands in its place. What an ordinary edit builds on may still win by
        // its stamp — a slow clock loses, but is not lost.
        let mut covered: HashSet<usize> = HashSet::new();
        let mut settled: HashSet<usize> = HashSet::new();
        for (i, version) in list.iter().enumerate() {
            let mut visited: HashSet<usize> = HashSet::new();
            let mut queue: Vec<(VersionStamp, bool)> = Vec::new();
            if let Some(base) = &version.base {
                queue.push((base.clone(), false));
            }
            for stamp in version.resolves.iter().flatten() {
                queue.push((stamp.clone(), true));
            }
            while let Some((stamp, via_choice)) = queue.pop() {
                for (j, other) in list.iter().enumerate() {
                    if other.stamp != stamp || j == i {
                        continue;
                    }
                    if !visited.insert(j * 2 + usize::from(via_choice)) {
                        continue;
                    }
                    covered.insert(j);
                    if via_choice {
                        settled.insert(j);
                    }
                    if let Some(base) = &other.base {
                        queue.push((base.clone(), via_choice));
                    }
                    for settled_stamp in other.resolves.iter().flatten() {
                        queue.push((settled_stamp.clone(), true));
                    }
                }
            }
        }
        let mut candidates: Vec<&RecordVersion> =
            list.iter().enumerate().filter(|(offset, _)| !settled.contains(offset)).map(|(_, v)| v).collect();
        if candidates.is_empty() {
            candidates = list.iter().collect();
        }
        let mut winner = candidates[0];
        for version in &candidates {
            if RecordVersion::precedes(winner, version) {
                winner = version;
            }
        }
        let mut conflicts: Vec<RecordVersion> = list
            .iter()
            .enumerate()
            .filter(|(offset, version)| !covered.contains(offset) && *version != winner)
            .map(|(_, version)| version.clone())
            .collect();
        conflicts.sort_by(|a, b| RecordVersion::order(b, a));
        Some(ResolvedRecord { key: key.clone(), winner: winner.clone(), conflicts })
    }

    /// Every row with a version made apart that waits for a choice (`ResolvedRecord::contested`).
    /// A delete against an edit is decided by time and is not listed.
    pub fn conflicts(&self) -> Vec<ResolvedRecord> {
        self.versions
            .keys()
            .filter_map(|key| self.resolve(key))
            .filter(|record| !record.contested().is_empty())
            .collect()
    }

    /// The name a device gave itself in its newest file; `None` for a device never heard from.
    pub fn device_name(&self, device_id: &str) -> Option<String> {
        self.devices.as_ref()?.get(&Text::from(device_id)).map(|device| device.name.clone())
    }

    /// Every version of a row seen so far, oldest first (by stamp, then file and place).
    pub fn versions_of(&self, key: &RecordKey) -> Vec<RecordVersion> {
        self.versions.get(key).cloned().unwrap_or_default()
    }

    /// Every row ever seen, in key order.
    pub fn keys(&self) -> Vec<RecordKey> {
        self.versions.keys().cloned().collect()
    }

    pub fn all_records(&self) -> Vec<ResolvedRecord> {
        self.versions.keys().filter_map(|key| self.resolve(key)).collect()
    }

    /// FNV-1a, 64 bit: enough to notice a file that changed under its name; not a security tool.
    pub(crate) fn checksum(data: &[u8]) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in data {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash
    }

    // MARK: - The stored form

    /// The state as the Swift core stores it (`JSONEncoder` with `.sortedKeys`: keys in the
    /// order of their bytes, slashes escaped). The rows are a dictionary with a non-text key, so
    /// they are written as one array of key and versions in turn — in key order here, where
    /// Swift writes them in the order of its hash table; both read either.
    pub fn encoded(&self) -> String {
        let files = JsonValue::Object(
            self.files
                .iter()
                .map(|(name, file)| {
                    (
                        name.0.clone(),
                        JsonValue::object(vec![
                            ("byteCount", JsonValue::int(file.byte_count)),
                            ("checksum", JsonValue::Number(file.checksum.to_string())),
                        ]),
                    )
                })
                .collect(),
        );
        let mut rows = Vec::new();
        for (key, list) in &self.versions {
            rows.push(JsonValue::object(vec![
                ("table", JsonValue::string(&key.table)),
                ("uuid", JsonValue::string(&key.uuid)),
            ]));
            rows.push(JsonValue::Array(list.iter().map(version_json).collect()));
        }
        let mut members = vec![("files", files), ("versions", JsonValue::Array(rows))];
        if let Some(devices) = &self.devices {
            members.push((
                "devices",
                JsonValue::Object(
                    devices
                        .iter()
                        .map(|(id, device)| {
                            (
                                id.0.clone(),
                                JsonValue::object(vec![
                                    ("name", JsonValue::string(&device.name)),
                                    ("sequence", JsonValue::int(device.sequence)),
                                ]),
                            )
                        })
                        .collect(),
                ),
            ));
        }
        let counts = |map: &BTreeMap<Text, i64>| {
            JsonValue::Object(map.iter().map(|(id, value)| (id.0.clone(), JsonValue::int(*value))).collect())
        };
        if let Some(sealed) = &self.sealed_since {
            members.push(("sealedSince", counts(sealed)));
        }
        if let Some(envelopes) = &self.envelopes {
            members.push(("envelopes", counts(envelopes)));
        }
        // Outside strings JSON has no slash, so escaping every one escapes exactly the ones in
        // strings, as `JSONEncoder` does without `.withoutEscapingSlashes`.
        json::compact(&JsonValue::object(members)).replace('/', "\\/")
    }

    /// The state of a stored text, as the Swift core reads it; `None` for a text it would refuse.
    pub fn decoded(bytes: &[u8]) -> Option<SyncState> {
        decode_state(&json::parse(bytes)?).ok()
    }
}

fn version_json(version: &RecordVersion) -> JsonValue {
    let mut members = vec![
        ("stamp", stamp_json(&version.stamp)),
        ("op", JsonValue::string(version.op.raw_value())),
        ("fields", fields_json(&version.fields)),
        ("sequence", JsonValue::int(version.sequence)),
        ("index", JsonValue::int(version.index)),
    ];
    if let Some(base) = &version.base {
        members.push(("base", stamp_json(base)));
    }
    if let Some(resolves) = &version.resolves {
        members.push(("resolves", stamps_json(resolves)));
    }
    JsonValue::object(members)
}

fn decode_version(value: &JsonValue) -> Decoded<RecordVersion> {
    Ok(RecordVersion {
        stamp: decode_stamp(member(value, "stamp")?)?,
        op: decode_op(member(value, "op")?)?,
        fields: decode_fields(member(value, "fields")?)?,
        base: optional_member(value, "base")?.map(decode_stamp).transpose()?,
        resolves: optional_member(value, "resolves")?.map(decode_stamps).transpose()?,
        sequence: decode_int(member(value, "sequence")?)?,
        index: decode_int(member(value, "index")?)?,
    })
}

/// `UInt64` as `JSONDecoder` reads it: plain digits must fit; a number written with a fraction or
/// an exponent must be a whole number that fits.
fn decode_unsigned(value: &JsonValue) -> Decoded<u64> {
    let JsonValue::Number(text) = value else { return Err(Undecodable) };
    if !text.contains(['.', 'e', 'E']) {
        return text.parse::<u64>().map_err(|_| Undecodable);
    }
    json::int(text).and_then(|number| u64::try_from(number).ok()).ok_or(Undecodable)
}

/// A dictionary keyed by text; a key given twice keeps its first value.
fn decode_map<T>(value: &JsonValue, item: impl Fn(&JsonValue) -> Decoded<T>) -> Decoded<BTreeMap<Text, T>> {
    let JsonValue::Object(members) = value else { return Err(Undecodable) };
    let mut out = BTreeMap::new();
    for (name, value) in members {
        let decoded = item(value)?;
        out.entry(Text(name.clone())).or_insert(decoded);
    }
    Ok(out)
}

fn decode_state(value: &JsonValue) -> Decoded<SyncState> {
    let files = decode_map(member(value, "files")?, |item| {
        Ok(AppliedFile {
            byte_count: decode_int(member(item, "byteCount")?)?,
            checksum: decode_unsigned(member(item, "checksum")?)?,
        })
    })?;
    // A dictionary with a non-text key is an array of key and value in turn, set one pair after
    // another: a key given twice keeps its last value (and its first spelling).
    let rows = decode_array(member(value, "versions")?)?;
    if rows.len() % 2 != 0 {
        return Err(Undecodable);
    }
    let mut versions = BTreeMap::new();
    for pair in rows.chunks(2) {
        let key = RecordKey {
            table: decode_string(member(&pair[0], "table")?)?,
            uuid: decode_string(member(&pair[0], "uuid")?)?,
        };
        let list = decode_array(&pair[1])?.iter().map(decode_version).collect::<Decoded<Vec<_>>>()?;
        versions.insert(key, list);
    }
    let devices = optional_member(value, "devices")?
        .map(|devices| {
            decode_map(devices, |item| {
                Ok(KnownDevice {
                    name: decode_string(member(item, "name")?)?,
                    sequence: decode_int(member(item, "sequence")?)?,
                })
            })
        })
        .transpose()?;
    let sealed_since = optional_member(value, "sealedSince")?.map(|map| decode_map(map, decode_int)).transpose()?;
    let envelopes = optional_member(value, "envelopes")?.map(|map| decode_map(map, decode_int)).transpose()?;
    Ok(SyncState { files, versions, devices, sealed_since, envelopes })
}
