//! Zip containers round-trip and reject damage.
#![allow(non_snake_case)]

mod common;

use common::bytes;
use core_archive::zip_writer::{self, ZipWriter, ZipWriterError};
use core_archive::{crc32, zip_reader};
use core_kit::{ArchiveProblem, CoreError, DateOnly};

fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([data[offset], data[offset + 1], data[offset + 2], data[offset + 3]])
}

fn u16_at(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([data[offset], data[offset + 1]])
}

fn refused(reason: ArchiveProblem) -> CoreError {
    CoreError::InvalidArchive { reason }
}

fn one_entry() -> Vec<u8> {
    let mut writer = ZipWriter::default();
    writer.add_text("a.txt", "payload").unwrap();
    writer.finish().unwrap()
}

#[test]
fn writesAndReadsOneFile() {
    let mut writer = ZipWriter::default();
    writer.add_text("settings.json", "{\"language\":\"ru\"}").unwrap();
    let entries = zip_reader::entries(&writer.finish().unwrap()).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, "settings.json");
    assert_eq!(entries[0].data, b"{\"language\":\"ru\"}");
}

#[test]
fn roundTripsSeveralFilesInTheOrderTheyWereAdded() {
    let payloads: Vec<(&str, Vec<u8>)> = vec![
        ("manifest.json", b"{}".to_vec()),
        ("data/database.sqlite", (0..4096).map(|i| (i % 256) as u8).collect()),
        ("data/csv/transactions.csv", b"id,amount\n1,250.0000\n".to_vec()),
        ("settings.json", b"{}".to_vec()),
    ];
    let mut writer = ZipWriter::default();
    for (path, data) in &payloads {
        writer.add(path, data.clone()).unwrap();
    }
    let container = writer.finish().unwrap();
    let entries = zip_reader::entries(&container).unwrap();
    assert_eq!(
        entries.iter().map(|e| e.path.as_str()).collect::<Vec<_>>(),
        payloads.iter().map(|p| p.0).collect::<Vec<_>>()
    );
    for (index, payload) in payloads.iter().enumerate() {
        assert_eq!(entries[index].data, payload.1);
    }
    let files = zip_reader::files(&container).unwrap();
    assert_eq!(files.len(), payloads.len());
    assert_eq!(files.get("data/database.sqlite"), Some(&payloads[1].1));
}

#[test]
fn storesEmptyFiles() {
    let mut writer = ZipWriter::default();
    writer.add("empty.bin", Vec::new()).unwrap();
    writer.add_text("after-empty.txt", "x").unwrap();
    let files = zip_reader::files(&writer.finish().unwrap()).unwrap();
    assert_eq!(files.get("empty.bin"), Some(&Vec::new()));
    assert_eq!(files.get("after-empty.txt"), Some(&b"x".to_vec()));
}

#[test]
fn keepsNonAsciiPathsAndContents() {
    let mut writer = ZipWriter::default();
    writer.add_text("данные/операции.csv", "дата,сумма\n2026-09-18,250\n").unwrap();
    writer.add_text("данные/люди.csv", "имя\nКоллега\n").unwrap();
    let container = writer.finish().unwrap();
    // Bit 11 of the general purpose flags declares the name to be UTF-8.
    assert_eq!(u16_at(&container, 6) & 0x0800, 0x0800);
    let files = zip_reader::files(&container).unwrap();
    assert_eq!(files.get("данные/операции.csv"), Some(&"дата,сумма\n2026-09-18,250\n".as_bytes().to_vec()));
    assert_eq!(files.get("данные/люди.csv"), Some(&"имя\nКоллега\n".as_bytes().to_vec()));
}

#[test]
fn headersFollowTheSpecification() {
    let payload = b"id,amount\n1,250.0000\n".to_vec();
    let mut writer = ZipWriter::default();
    writer.add("a.csv", payload.clone()).unwrap();
    let container = writer.finish().unwrap();
    assert_eq!(u32_at(&container, 0), 0x0403_4B50); // local header
    assert_eq!(u16_at(&container, 4), 20); // version needed
    assert_eq!(u16_at(&container, 8), 0); // stored, no compression
    assert_eq!(u32_at(&container, 14), crc32::checksum(&payload));
    assert_eq!(u32_at(&container, 18), payload.len() as u32); // compressed
    assert_eq!(u32_at(&container, 22), payload.len() as u32); // uncompressed
    assert_eq!(u16_at(&container, 26), 5); // name length
    assert_eq!(u16_at(&container, 28), 0); // no extra field
    let end = container.len() - 22;
    assert_eq!(u32_at(&container, end), 0x0605_4B50);
    assert_eq!(u16_at(&container, end + 8), 1); // entries on this disk
    assert_eq!(u16_at(&container, end + 10), 1); // entries in total
    let directory = u32_at(&container, end + 16) as usize;
    assert_eq!(u32_at(&container, directory), 0x0201_4B50);
    assert_eq!(u16_at(&container, end + 20), 0); // no comment
}

#[test]
fn timestampsAreTheStartOfTheDosEpochByDefault() {
    let mut writer = ZipWriter::default();
    writer.add_text("a.txt", "a").unwrap();
    let container = writer.finish().unwrap();
    assert_eq!(u16_at(&container, 10), 0); // midnight
    assert_eq!(u16_at(&container, 12), 0x0021); // 1980-01-01
}

#[test]
fn theSameInputAlwaysProducesTheSameBytes() {
    let make = || {
        let mut writer = ZipWriter::new(DateOnly::new(2026, 9, 18));
        writer.add_text("b.txt", "second").unwrap();
        writer.add_text("a.txt", "first").unwrap();
        writer.finish().unwrap()
    };
    assert_eq!(make(), make());
}

#[test]
fn anEmptyContainerIsStillAValidZip() {
    let container = ZipWriter::default().finish().unwrap();
    assert_eq!(container.len(), 22);
    assert!(zip_reader::entries(&container).unwrap().is_empty());
}

#[test]
fn rejectsPathsThatCannotLiveInAnArchive() {
    let mut writer = ZipWriter::default();
    for path in ["", "/etc/passwd", "../escape.txt", "data\\file.csv", "data/"] {
        assert_eq!(writer.add(path, Vec::new()), Err(ZipWriterError::InvalidPath(path.into())));
    }
}

#[test]
fn rejectsTheSamePathTwice() {
    let mut writer = ZipWriter::default();
    writer.add_text("a.txt", "first").unwrap();
    assert_eq!(writer.add_text("a.txt", "second"), Err(ZipWriterError::DuplicatePath("a.txt".into())));
}

#[test]
fn sizeLimitsAreStatedInTermsOfPlainZip() {
    // The writer refuses to produce a container it cannot address; zip64 is out of scope.
    assert_eq!(zip_writer::MAXIMUM_CONTAINER_SIZE, u64::from(u32::MAX));
    assert_eq!(zip_writer::MAXIMUM_ENTRY_COUNT, usize::from(u16::MAX));
    assert!(ZipWriterError::ContainerTooLarge.message().contains("4 GiB"));
    assert!(ZipWriterError::EntryTooLarge { path: "data/database.sqlite".into() }.message().contains("4 GiB"));
}

#[test]
fn randomBytesAreNotAZipContainer() {
    let noise: Vec<u8> = (0..200u32).map(|i| (i.wrapping_mul(37) % 251) as u8).collect();
    assert_eq!(zip_reader::entries(&noise), Err(refused(ArchiveProblem::NotAZipContainer)));
}

#[test]
fn anEmptyFileIsNotAZipContainer() {
    assert_eq!(zip_reader::entries(&[]), Err(refused(ArchiveProblem::NotAZipContainer)));
}

#[test]
fn aContainerWithoutItsTailIsTruncated() {
    let container = one_entry();
    assert_eq!(zip_reader::entries(&container[..container.len() - 30]), Err(refused(ArchiveProblem::Truncated)));
}

#[test]
fn aDirectoryOffsetPastTheEndIsTruncated() {
    let mut container = one_entry();
    let end = container.len() - 22;
    container[end + 16] = 0xFF;
    container[end + 17] = 0xFF;
    assert_eq!(zip_reader::entries(&container), Err(refused(ArchiveProblem::Truncated)));
}

#[test]
fn aFlippedByteInThePayloadBreaksTheEntryChecksum() {
    let mut writer = ZipWriter::default();
    writer.add_text("a.txt", "payload that is long enough to be found").unwrap();
    let mut container = writer.finish().unwrap();
    container[30 + 5 + 10] ^= 0xFF;
    assert_eq!(zip_reader::entries(&container), Err(refused(ArchiveProblem::ChecksumMismatch)));
}

#[test]
fn compressedEntriesAreNotSupported() {
    let mut container = one_entry();
    let end = container.len() - 22;
    let directory = u32_at(&container, end + 16) as usize;
    // Claim method 8 (deflate) in the central directory.
    container[directory + 10] = 8;
    assert_eq!(zip_reader::entries(&container), Err(refused(ArchiveProblem::UnsupportedFormatVersion)));
}

/// A zip64 container keeps its counts, sizes and offsets in records of its own and puts -1 in
/// the classic fields (APPNOTE 4.4.1.4): unsupported, as a compressed one is, not damaged.
#[test]
fn aZip64ContainerIsUnsupportedNotDamaged() {
    let classic = one_entry();
    let end = classic.len() - 22;
    let directory_size = u64::from(u32_at(&classic, end + 12));
    let directory_offset = u64::from(u32_at(&classic, end + 16));
    let mut container = classic[..end].to_vec();
    let record_offset = container.len() as u64;
    // The zip64 end of central directory record, then its locator.
    container.extend(0x0606_4B50u32.to_le_bytes());
    container.extend(44u64.to_le_bytes());
    container.extend(45u16.to_le_bytes());
    container.extend(45u16.to_le_bytes());
    container.extend(0u32.to_le_bytes());
    container.extend(0u32.to_le_bytes());
    container.extend(1u64.to_le_bytes());
    container.extend(1u64.to_le_bytes());
    container.extend(directory_size.to_le_bytes());
    container.extend(directory_offset.to_le_bytes());
    container.extend(0x0706_4B50u32.to_le_bytes());
    container.extend(0u32.to_le_bytes());
    container.extend(record_offset.to_le_bytes());
    container.extend(1u32.to_le_bytes());
    // The classic end record, every field that zip64 holds set to -1.
    container.extend(0x0605_4B50u32.to_le_bytes());
    container.extend(0u16.to_le_bytes());
    container.extend(0u16.to_le_bytes());
    container.extend(u16::MAX.to_le_bytes());
    container.extend(u16::MAX.to_le_bytes());
    container.extend(u32::MAX.to_le_bytes());
    container.extend(u32::MAX.to_le_bytes());
    container.extend(0u16.to_le_bytes());
    assert_eq!(zip_reader::entries(&container), Err(refused(ArchiveProblem::UnsupportedFormatVersion)));
}

/// An entry whose sizes live in its zip64 extra field says -1 in the central directory.
#[test]
fn anEntryWithZip64SizesIsUnsupportedNotDamaged() {
    let mut container = one_entry();
    let end = container.len() - 22;
    let directory = u32_at(&container, end + 16) as usize;
    for offset in 20..28 {
        container[directory + offset] = 0xFF;
    }
    assert_eq!(zip_reader::entries(&container), Err(refused(ArchiveProblem::UnsupportedFormatVersion)));
}

#[test]
fn aDamagedCentralDirectorySignatureIsNotAZip() {
    let mut container = one_entry();
    let end = container.len() - 22;
    let directory = u32_at(&container, end + 16) as usize;
    container[directory + 3] = 0x00;
    assert_eq!(zip_reader::entries(&container), Err(refused(ArchiveProblem::NotAZipContainer)));
}

/// A container written by Python's `zipfile`: a directory marker, an entry carrying an extra
/// field the writer here never produces, an empty file and an archive comment after the end
/// record. Reading it proves the reader follows the specification rather than its own output.
fn foreign_container() -> Vec<u8> {
    bytes(concat!(
        "504b03041400000000000000210000000000000000000000000002000000642f504b03041400000800000000",
        "21000fe95bcd050000000500000010000800d0b4d0b0d0bdd0bdd18bd0b52e63737655540400030000006964",
        "0a310a504b03041400000000007d0d325d00000000000000000000000009000000656d7074792e62696e504b",
        "0102140314000000000000002100000000000000000000000000020000000000000000001000ed4100000000",
        "642f504b01021403140000080000000021000fe95bcd05000000050000001000080000000000000000008001",
        "20000000d0b4d0b0d0bdd0bdd18bd0b52e6373765554040003000000504b010214031400000000007d0d325d",
        "00000000000000000000000009000000000000000000000080015b000000656d7074792e62696e504b050600",
        "00000003000300ad00000082000000050044656d6f21"
    ))
}

#[test]
fn readsAContainerWrittenByAnotherImplementation() {
    let entries = zip_reader::entries(&foreign_container()).unwrap();
    // The directory marker carries no payload and is not an entry of the archive.
    assert_eq!(entries.iter().map(|e| e.path.as_str()).collect::<Vec<_>>(), ["данные.csv", "empty.bin"]);
    assert_eq!(entries[0].data, b"id\n1\n");
    assert!(entries[1].data.is_empty());
}

#[test]
fn anArchiveCommentAfterTheEndRecordIsAccepted() {
    let container = foreign_container();
    // The 5-byte comment baked into the fixture.
    assert_eq!(&container[container.len() - 5..], b"Demo!");
    assert_eq!(u16_at(&container, container.len() - 5 - 2), 5);
    assert_eq!(zip_reader::files(&container).unwrap().len(), 2);
}

#[test]
fn bytesBeforeTheContainerAreNotSilentlyIgnored() {
    let mut container = b"GARBAGE!".to_vec();
    container.extend(one_entry());
    assert!(zip_reader::entries(&container).is_err());
}

#[test]
fn bytesAfterTheEndRecordAreNotSilentlyIgnored() {
    let mut container = one_entry();
    container.extend(b"TRAILING");
    assert!(zip_reader::entries(&container).is_err());
}

#[test]
fn anEndRecordThatPromisesMoreEntriesThanItHoldsIsTruncated() {
    let mut container = one_entry();
    let end = container.len() - 22;
    container[end + 10] = 4; // total entries
    assert_eq!(zip_reader::entries(&container), Err(refused(ArchiveProblem::Truncated)));
}

#[test]
fn aPathRepeatedInsideOneContainerIsRejected() {
    let mut writer = ZipWriter::default();
    writer.add_text("a.txt", "first").unwrap();
    writer.add_text("b.txt", "first").unwrap();
    let mut container = writer.finish().unwrap();
    // Both entries hold the same bytes, so only the names have to be made equal for the CRC-32
    // of each entry to keep matching.
    let needle = b"b.txt";
    let mut index = 0;
    while index + needle.len() <= container.len() {
        if &container[index..index + needle.len()] == needle {
            container[index] = b'a';
        }
        index += 1;
    }
    assert_eq!(zip_reader::entries(&container).unwrap().len(), 2);
    assert_eq!(zip_reader::files(&container), Err(refused(ArchiveProblem::NotAZipContainer)));
}

#[test]
fn payloadsOnTheUsualBufferBoundariesSurvive() {
    let sizes = [0usize, 1, 4095, 4096, 4097, 65535, 65536, 65537];
    let mut writer = ZipWriter::default();
    for size in sizes {
        writer.add(&format!("b{size}.bin"), (0..size).map(|i| (i % 251) as u8).collect()).unwrap();
    }
    let files = zip_reader::files(&writer.finish().unwrap()).unwrap();
    for size in sizes {
        assert_eq!(files.get(&format!("b{size}.bin")).map(Vec::len), Some(size));
    }
}

#[test]
fn aNameOfSixtyFourKilobytesStillRoundTrips() {
    // The name length field is 16 bits wide; 65535 bytes is the last name that fits.
    let name = format!("{}.csv", "п".repeat(32_000));
    assert!(name.len() <= usize::from(u16::MAX));
    let mut writer = ZipWriter::default();
    writer.add_text(&name, "x").unwrap();
    let files = zip_reader::files(&writer.finish().unwrap()).unwrap();
    assert_eq!(files.get(&name), Some(&b"x".to_vec()));
}

#[test]
fn aNameThatDoesNotFitTheHeaderFieldIsRefused() {
    let mut writer = ZipWriter::default();
    let name = "a".repeat(usize::from(u16::MAX) + 1);
    assert_eq!(writer.add(&name, Vec::new()), Err(ZipWriterError::InvalidPath(name.clone())));
}

#[test]
fn theChecksumOfAnEmptyEntryIsZero() {
    let mut writer = ZipWriter::default();
    writer.add("empty.bin", Vec::new()).unwrap();
    let container = writer.finish().unwrap();
    assert_eq!(u32_at(&container, 14), 0); // local header CRC-32
    assert_eq!(zip_reader::entries(&container).unwrap()[0].checksum, 0);
}
