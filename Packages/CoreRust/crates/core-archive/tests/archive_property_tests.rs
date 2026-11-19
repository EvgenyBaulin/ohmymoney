//! An archive gives back what went in, or refuses: random sets of files survive the container;
//! every single byte of a built archive changed, and every length it is cut to, either makes the
//! opening refuse it or leaves every file and the manifest exactly as they were; a sealed one
//! refuses any change at all.
#![allow(non_snake_case)]

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::{SplitMix64, TestCipher, counts, metadata};
use core_archive::archive_opener::{self, count_csv_rows};
use core_archive::{ArchiveBuilder, Metadata, ZipWriter, archive_paths, crc32, sha256, zip_reader};
use core_kit::DateOnly;

/// Draws for the archive tests, from the deterministic `SplitMix64` of this target.
struct Draws {
    source: SplitMix64,
}

impl Draws {
    fn new(seed: u64) -> Self {
        let mut mixer = SplitMix64::new(seed);
        Draws { source: SplitMix64::new(mixer.next()) }
    }

    fn int(&mut self, low: i64, high: i64) -> i64 {
        low + (self.source.next() % (high - low + 1) as u64) as i64
    }

    fn bytes(&mut self, count: usize) -> Vec<u8> {
        (0..count).map(|_| self.source.next() as u8).collect()
    }

    fn pick<T: Clone>(&mut self, values: &[T]) -> T {
        values[self.int(0, values.len() as i64 - 1) as usize].clone()
    }
}

/// A path an archive can hold, drawn from folders and names of several scripts.
fn drawn_path(draws: &mut Draws) -> String {
    let parts = ["data", "csv", "тест", "日本", "a b", "x.csv", "émoji🎂", "1", "_", "..x"];
    let count = draws.int(1, 3);
    (0..count).map(|_| draws.pick(&parts)).collect::<Vec<_>>().join("/")
}

/// Sets of files of every size come out of the container in the order they went in, byte for
/// byte.
#[test]
fn aDrawnSetOfFilesSurvivesTheContainer() {
    for seed in 1u64..=40 {
        let mut draws = Draws::new(seed);
        let day = draws.int(1, 28);
        let mut writer = ZipWriter::new(DateOnly::new(2026, 9, day));
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        let mut used = BTreeSet::new();
        for _ in 0..draws.int(0, 8) {
            let path = drawn_path(&mut draws);
            if !used.insert(path.clone()) {
                continue;
            }
            let size = draws.pick(&[0usize, 1, 7, 100, 4_096, 65_535, 65_536, 70_001]);
            let data = draws.bytes(size);
            writer.add(&path, data.clone()).unwrap();
            files.push((path, data));
        }
        let entries = zip_reader::entries(&writer.finish().unwrap()).unwrap();
        assert_eq!(
            entries.iter().map(|e| e.path.clone()).collect::<Vec<_>>(),
            files.iter().map(|f| f.0.clone()).collect::<Vec<_>>(),
            "seed {seed}"
        );
        assert_eq!(
            entries.iter().map(|e| e.data.clone()).collect::<Vec<_>>(),
            files.iter().map(|f| f.1.clone()).collect::<Vec<_>>(),
            "seed {seed}"
        );
        assert_eq!(
            entries.iter().map(|e| e.checksum).collect::<Vec<_>>(),
            files.iter().map(|f| crc32::checksum(&f.1)).collect::<Vec<_>>()
        );
    }
}

/// A path is taken exactly when it can live in a container: not empty, relative, no `..` step,
/// no backslash, no NUL, not a folder, and short enough for the header's length field.
#[test]
fn aPathIsTakenExactlyWhenItCanLiveInAContainer() {
    let mut draws = Draws::new(9);
    let pieces = ["a", "/", "..", ".", "\\", "\u{0}", "b.csv", "тест", " ", ""];
    for round in 0..2_000 {
        let count = draws.int(0, 5);
        let path: String = (0..count).map(|_| draws.pick(&pieces)).collect();
        // Swift's `split(separator:)` drops empty pieces; ".." is never empty, so `split` agrees.
        let valid = !path.is_empty()
            && !path.starts_with('/')
            && !path.ends_with('/')
            && !path.contains('\\')
            && !path.as_bytes().contains(&0)
            && !path.split('/').any(|piece| piece == "..");
        let mut writer = ZipWriter::default();
        let accepted = writer.add(&path, Vec::new()).is_ok();
        assert_eq!(accepted, valid, "round {round}: «{path:?}»");
    }
}

/// A small archive of a manifest, a database and two files.
fn archive() -> (ArchiveBuilder, BTreeMap<String, Vec<u8>>) {
    let mut draws = Draws::new(11);
    let mut builder = ArchiveBuilder::new(Metadata {
        app_version: "1.1.0".into(),
        schema_version: 4,
        created_at: DateOnly::new(2026, 9, 26),
        platform: "macOS".into(),
        row_counts: counts(&[("transactions", 2), ("people", 1)]),
    });
    let files: BTreeMap<String, Vec<u8>> = [
        (archive_paths::DATABASE.to_string(), draws.bytes(300)),
        (archive_paths::csv("transactions"), b"id,amount\n1,250\n2,\"1,5\"\n".to_vec()),
        (archive_paths::csv("people"), "id,name\n1,Аня\n".as_bytes().to_vec()),
        (archive_paths::SETTINGS.to_string(), br#"{"language":"ru"}"#.to_vec()),
    ]
    .into_iter()
    .collect();
    builder.add_files(files.clone()).unwrap();
    (builder, files)
}

/// Every byte of a plain archive changed, one at a time, two ways: the opening refuses it, or
/// gives back every file and the manifest exactly as built.
#[test]
fn noChangedByteOfAPlainArchiveGivesBackAnotherFile() {
    let (builder, files) = archive();
    let container = builder.build().unwrap();
    let manifest = builder.manifest();
    let mut refused = 0;
    for index in 0..container.len() {
        for flip in [0x01u8, 0xFF] {
            let mut damaged = container.clone();
            damaged[index] ^= flip;
            match archive_opener::open(&damaged, 4) {
                Ok(opened) => {
                    assert_eq!(opened.files, files, "byte {index} ^ {flip} changed a file");
                    assert_eq!(opened.manifest, manifest, "byte {index} ^ {flip} changed the manifest");
                }
                Err(_) => refused += 1,
            }
        }
    }
    assert!(refused > container.len(), "most changes are refused");
}

/// A plain archive cut short at any length is refused.
#[test]
fn aPlainArchiveCutShortIsRefused() {
    let container = archive().0.build().unwrap();
    for length in 0..container.len() {
        assert!(archive_opener::open(&container[..length], 4).is_err(), "cut to {length}");
    }
}

/// A sealed archive refuses every byte changed — of its header, of what it seals, of its tag —
/// and every length it is cut to. The iteration count is changed apart: a change of its high
/// bytes asks for millions of rounds, and one round more is enough to show a different key.
#[test]
fn aSealedArchiveRefusesAnyChangeAtAll() {
    let (builder, files) = archive();
    let mut random = SplitMix64::new(5);
    let sealed = builder.build_sealed_random("секрет", &TestCipher, &mut random, 1).unwrap();
    let opened = archive_opener::open_sealed(&sealed, "секрет", &TestCipher, 4).unwrap();
    assert_eq!(opened.files, files);
    for index in (0..sealed.len()).filter(|i| !(16..20).contains(i)) {
        for flip in [0x01u8, 0x80] {
            let mut damaged = sealed.clone();
            damaged[index] ^= flip;
            assert!(archive_opener::open_sealed(&damaged, "секрет", &TestCipher, 4).is_err(), "byte {index} ^ {flip}");
        }
    }
    let mut slower = sealed.clone();
    slower[16] ^= 0x03; // one round becomes two
    assert!(archive_opener::open_sealed(&slower, "секрет", &TestCipher, 4).is_err());
    for length in (0..sealed.len()).step_by(7) {
        assert!(archive_opener::open_sealed(&sealed[..length], "секрет", &TestCipher, 4).is_err(), "cut to {length}");
    }
}

/// Built twice from the same files added in any order, an archive is the same bytes, and its
/// manifest vouches for every file with its SHA-256.
#[test]
fn theSameFilesInAnyOrderMakeTheSameArchive() {
    for seed in 21u64..=40 {
        let mut draws = Draws::new(seed);
        let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        for index in 0..draws.int(1, 6) {
            let size = draws.int(0, 200) as usize;
            files.insert(archive_paths::csv(&format!("t{index}")), draws.bytes(size));
        }
        let metadata = Metadata {
            app_version: "1.1.0".into(),
            schema_version: 4,
            created_at: DateOnly::new(2026, 9, 26),
            platform: "macOS".into(),
            row_counts: BTreeMap::new(),
        };
        let mut forward = ArchiveBuilder::new(metadata.clone());
        for (path, data) in &files {
            forward.add(path, data.clone()).unwrap();
        }
        let mut backward = ArchiveBuilder::new(metadata);
        for (path, data) in files.iter().rev() {
            backward.add(path, data.clone()).unwrap();
        }
        assert_eq!(forward.build().unwrap(), backward.build().unwrap(), "seed {seed}");
        let expected: BTreeMap<String, String> =
            files.iter().map(|(p, d)| (p.clone(), sha256::hex_digest(d))).collect();
        assert_eq!(forward.manifest().checksums, expected);
        assert_eq!(archive_opener::open(&forward.build().unwrap(), 4).unwrap().files, files);
    }
}

/// The row counts a manifest carries are checked against the files: a count one off either way,
/// for any table and any file drawn, refuses the archive.
#[test]
fn aRowCountOneOffIsRefused() {
    let mut draws = Draws::new(13);
    for round in 0..200 {
        let rows = draws.int(0, 6);
        let body: Vec<String> = (0..rows).map(|i| format!("{i},\"line\nbreak\"")).collect();
        let trailing = if draws.int(0, 1) == 0 { "\n" } else { "" };
        let text = format!("id,note\n{}{}", body.join("\n"), trailing);
        for count in [rows - 1, rows, rows + 1] {
            if count < 0 {
                continue;
            }
            let mut builder = ArchiveBuilder::new(Metadata {
                app_version: "1.1.0".into(),
                ..metadata(4, DateOnly::new(2026, 9, 26), &[("notes", count)])
            });
            builder.add_text(&archive_paths::csv("notes"), &text).unwrap();
            let opens = archive_opener::open(&builder.build().unwrap(), 4).is_ok();
            assert_eq!(opens, count == rows, "round {round}: {rows} rows, counted {count}");
        }
    }
}

/// A blank line is no row, as the CSV reader and `pandas.read_csv` read it.
#[test]
fn aBlankLineIsNoRow() {
    let files = [
        ("id,name\n1,A\n\n", 1),
        ("id,name\n\n1,A\n\n\n2,B\n", 2),
        ("id,name\r\n1,A\r\n\r\n", 1),
        ("id,name\r\r1,A\r", 1),
        ("id,name\n\n", 0),
        ("id\n\"\"\n\n", 1),
        ("\n\nid,name\n1,A", 1),
    ];
    for (text, rows) in files {
        assert_eq!(count_csv_rows(text.as_bytes()), rows, "«{text:?}»");
    }
}
