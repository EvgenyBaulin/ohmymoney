//! Raw DEFLATE is read back exactly, and a broken stream never traps; an Excel workbook reads into
//! rows of text without zlib or an XML library; files that are not tables say what they are;
//! amounts and dates of other applications.
#![allow(non_snake_case)]

mod common;

use core_csv::migration::inflate::{self, DEFAULT_LIMIT, InflateError};
use core_csv::migration::migration_amounts;
use core_csv::migration::migration_dates::{self, Order};
use core_csv::migration::migration_table::{self, MigrationFileReading, MigrationTable};
use core_csv::migration::xlsx_reader;
use core_csv::migration::xml_scanner;
use core_csv::migration::zip_entries::ZipEntries;
use core_kit::kit::decimal_math;
use core_kit::{CurrencyCode, DateOnly, Decimal};

/// Compressed with zlib (raw DEFLATE, level 9) from known text, so the decoder is checked against
/// an independent encoder. Synthetic content only.
mod deflate_vectors {
    /// «Кофе 250; coffee 250 — ok», a fixed-Huffman block.
    pub const FIXED: &str = "uzDrwr6LLRe2KhiZGlgrJOenpaWmgtgKjxqmKORnAwA=";
    /// The same text in a stored block.
    pub const STORED: &str = "AR8A4P/QmtC+0YTQtSAyNTA7IGNvZmZlZSAyNTAg4oCUIG9r";
    pub const FIXED_TEXT: &str = "Кофе 250; coffee 250 — ok";

    /// 200 lines `i;Магазин i%17;(i*13%1000).50`, a dynamic-Huffman block.
    pub fn dynamic_text() -> String {
        (0..200).map(|i| format!("{i};Магазин {};{}.50\n", i % 17, i * 13 % 1000)).collect()
    }

    pub const DYNAMIC: &[&str] = &[
        "bZg9juxGDAZzn8InMPrjT5OErupDPMCBnfgOeyRzSDkZMthEBBZQlaSu4Xl+/vz59fNX/v3988/Pv7+f5/yh5zd8X8cD/gzoe0AP",
        "3c+Avwf8cHwG8j2QR+kz0O+BPlc/g/s9uI/5Z2DfA3sCn4F/D/zBkc8kvifxAFa3eMY9nrzJvv15/wlAigAGgrwCLQgYFPIKbnHA",
        "AJFX4IUCg0VeQRQNDBx5hU4BgU1/RIUEPhUSFxPEIlEKCp2pkW4xIUyRZP1Q0FRJXkSIp0yKAkIydTKKB+kUylQ46E6jzEWDbDHK",
        "WjjIF6N8iwfFYpStgPBZjHIUEcZiVE4hYVqMCvpV4cWoUEFhmUZFCgrPh+QRLSh8p1G5BYVtGhUvJuzTqEQh4ZhG9RQROdOoUgER",
        "TKPKxUNoGlUpHMLTqGp/O2QxqlY4RBej6sVD7mJUo4CILUYvioj4YvRSIZFYjF4uJnoWo1cLimIavbeg6HxInmsFRXkavV5QVKZR",
        "O/1J1WnUUEj0TqNGRURt+eBKAVGfRk2Lh8Y0ardw3DONmheNi8WoReG4tBj1UzwuL0YdBeTKYtS5iFxdjLr0OXMXo67F5Npi1K2g",
        "XJ9G3QvKnQ/J41FQ7EyjgYJimEaDionRNBpcSIyn0ZAiYjKNxi0gpsshasXD7jQa3ievLedoDXw7RYuFxaKTioWfxaYUC8ciU4uF",
        "0/Z2FgvnRaUVC5fFZBQL1ykSp1j4XQoIxcJtigR3h/gUCSkaHlMktGjEmSJhRSMwRcKLRtAUiSgawVMknaIRMkUSFY3QRSVx4Yi7",
        "uZTiEbbIpFtAwhebZJ1msegkf+PsLEL5dJ0dLEq5AxWHplTuRsWZj0nGQ+fZkamVu1TzmVjqtmMV506x3L2KY9Msd7Li+FQrHa04",
        "Md3Km62zW/2R/7MV06682bp0a6bF261LuGZcvOG6lGu+rW+5LumagfGm69KuWf9vu854zf+lb70u+ZqZ8fbrDNisgg5YzILNKuiC",
        "xUzYrAJ7q56mYu2GxYzYvIuOWMyKzSroisXM2KyCzljMjrWsiSYzQ9azJhrMDNnIb2BzWUI2W6NDFkvJZm10yWJJWcqoaDRLy2Zx",
        "4P3Fw4ti65jFrNnPZ7lzFkvPZnd00GIWbWZCFy1m0iLzovHMps376KbFjNrMhI5azKrNTOiqxczazITOWsyuzUzorsUMW8u8eH8M",
        "ylTsHbaYZRvZF81lKduMjy5bLGmLbIwms7RtBki3LZa4zQTpuMVStxkhXbeYeZuKo/sWS+Dm2duFi5m4J3Oj8czGzeOmJ7qcvs1m",
        "Jm6eNU1mJm7+1GkuM3HzK9RUZuLm+9tMZuKm2yYyEzczqnnMws2M6sDFUrhZI124WBL3s5FpJEvjJhN5twd3W0l05GKp3KySrlzM",
        "zP0sJbpzsYRulkmXLmbqZkh06sKW1RJ168K27VLHLmxZMFHXLmzZMVHnLmxZM1H3LmzZNJG/m5Vl2cSnydiyb+KOXtiyceKuXvi2",
        "cuLuXvi2c+IuX/i2dOJuX/i2deKuX/i2duLuX/i2d5IuYPi2eJJuYPiyeRJ+N0/L6km6guHL7kk6gxHL8km6gxHL9kk6hBHL+km6",
        "hBHL/kk7hRHLAkq7hRHLBkq7hRHLCkq7hRHbDko7hhHbEkrtXcptWyjtHP4P",
    ];

    pub fn bytes(base64: &str) -> Vec<u8> {
        super::common::base64(base64).unwrap_or_default()
    }

    pub fn dynamic() -> Vec<u8> {
        bytes(&DYNAMIC.concat())
    }
}

use deflate_vectors as vectors;

#[test]
fn fixedHuffmanBlock() {
    let out = inflate::decompress(&vectors::bytes(vectors::FIXED), DEFAULT_LIMIT).unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), vectors::FIXED_TEXT);
}

#[test]
fn storedBlock() {
    let out = inflate::decompress(&vectors::bytes(vectors::STORED), DEFAULT_LIMIT).unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), vectors::FIXED_TEXT);
}

#[test]
fn dynamicHuffmanBlock() {
    let compressed = vectors::dynamic();
    assert_eq!((compressed[0] >> 1) & 3, 2);
    let out = inflate::decompress(&compressed, DEFAULT_LIMIT).unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), vectors::dynamic_text());
}

#[test]
fn truncatedAndCorruptStreamsThrow() {
    let compressed = vectors::dynamic();
    assert!(inflate::decompress(&compressed[..40], DEFAULT_LIMIT).is_err());
    assert!(inflate::decompress(&[0xFF, 0xFF, 0xFF], DEFAULT_LIMIT).is_err());
    assert!(inflate::decompress(&[], DEFAULT_LIMIT).is_err());
}

#[test]
fn outputPastTheLimitIsRefused() {
    assert_eq!(inflate::decompress(&vectors::dynamic(), 100), Err(InflateError::TooLarge));
}

/// A workbook written by Python's zipfile to a stream it cannot seek, so every entry carries the
/// «sizes follow the data» flag with zeros in its local header, as Excel writes them. The first
/// sheet in the workbook is the second file (`sheet2.xml`, through the relations); it has a gap in
/// its rows, a missing cell, shared strings with rich-text runs and entities, an inline string, a
/// boolean, a built-in and a custom date format, and binary fractions in numbers.
const WORKBOOK: &[&str] = &[
    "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",
];

fn workbook() -> Vec<u8> {
    common::base64(&WORKBOOK.concat()).unwrap_or_default()
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn firstSheetIsFollowedThroughTheRelations() {
    let zip = ZipEntries::new(workbook()).unwrap();
    let rows = xlsx_reader::first_sheet(&zip).unwrap();
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0], strings(&["Дата", "Сумма", "Категория", "Описание"]));
}

#[test]
fn cellsAreTypedAndPlacedByReference() {
    let rows = xlsx_reader::first_sheet(&ZipEntries::new(workbook()).unwrap()).unwrap();
    // Built-in date format 14; a binary fraction rounded to four places; rich text with an entity.
    assert_eq!(rows[1], strings(&["2024-01-01", "-350.1", "Кафе & бар", "Латте"]));
    // A custom date format with a time; a numeric character reference.
    assert_eq!(rows[2], strings(&["2024-01-02 12:00", "120000", "Зарплата №1"]));
    // A missing cell stays empty; an exponent; a boolean.
    assert_eq!(rows[3], strings(&["2024-01-03", "-0.015", "", "TRUE"]));
}

#[test]
fn theWorkbookReadsAsATableWithItsHeader() {
    let MigrationFileReading::Table { table, .. } = migration_table::read(&workbook(), "x.xlsx") else {
        panic!("not a table");
    };
    assert_eq!(table.header, strings(&["Дата", "Сумма", "Категория", "Описание"]));
    assert_eq!(table.rows.len(), 3);
}

#[test]
fn serialDatesOfBothEpochs() {
    assert_eq!(xlsx_reader::serial_date(Decimal::from(45292), false).as_deref(), Some("2024-01-01"));
    assert_eq!(
        xlsx_reader::serial_date(decimal_math::foundation_decimal("45292.75").unwrap(), false).as_deref(),
        Some("2024-01-01 18:00")
    );
    assert_eq!(xlsx_reader::serial_date(Decimal::from(43830), true).as_deref(), Some("2024-01-01"));
    assert_eq!(xlsx_reader::serial_date(Decimal::from(0), false), None);
}

#[test]
fn dateFormatsAreRecognised() {
    assert!(xlsx_reader::is_date_format(14, None));
    assert!(!xlsx_reader::is_date_format(4, None));
    assert!(xlsx_reader::is_date_format(164, Some("dd/mm/yyyy")));
    assert!(!xlsx_reader::is_date_format(165, Some("#,##0.00\"р.\"")));
    assert!(!xlsx_reader::is_date_format(166, Some("[Red]0.00")));
}

#[test]
fn columnReferences() {
    assert_eq!(xlsx_reader::column_index("A1"), Some(0));
    assert_eq!(xlsx_reader::column_index("Z9"), Some(25));
    assert_eq!(xlsx_reader::column_index("AA10"), Some(26));
    assert_eq!(xlsx_reader::column_index("12"), None);
}

#[test]
fn xmlEntitiesAreDecoded() {
    assert_eq!(xml_scanner::decode_entities("a &amp; b &lt;&#1078;&#x416;&bogus; &".as_bytes()), "a & b <жЖ&bogus; &");
}

// MARK: Files that are not tables say what they are

#[test]
fn numbersAndOldExcelAreNamed() {
    assert_eq!(migration_table::read(&[1, 2, 3], "Бюджет.numbers"), MigrationFileReading::Numbers);
    assert_eq!(migration_table::read(&[0xD0, 0xCF, 0x11, 0xE0, 0, 0], "old.xls"), MigrationFileReading::LegacyExcel);
    assert_eq!(migration_table::read(b"just words", ""), MigrationFileReading::Unreadable);
}

#[test]
fn csvWithSemicolonsTitleRowAndLegacyEncoding() {
    let text = "Экспорт за 2024 год\n\nДата;Сумма;Категория\n01.02.2024;-350,50;Кафе\n";
    // windows-1251 for the Cyrillic letters this text uses.
    let bytes: Vec<u8> = text
        .chars()
        .map(|c| {
            let value = c as u32;
            if (0x410..=0x44F).contains(&value) { (value - 0x410 + 0xC0) as u8 } else { value as u8 }
        })
        .collect();
    let MigrationFileReading::Table { table, used_legacy_encoding } = migration_table::read(&bytes, "") else {
        panic!("not a table");
    };
    assert!(used_legacy_encoding);
    assert_eq!(table.header, strings(&["Дата", "Сумма", "Категория"]));
    assert_eq!(table.skipped_above, 1);
    assert_eq!(table.rows, vec![strings(&["01.02.2024", "-350,50", "Кафе"])]);
}

#[test]
fn utf16TabSeparatedText() {
    let text = "Date\tAmount\tCategory\n2024-02-01\t-12.50\tCafe\n";
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    let MigrationFileReading::Table { table, .. } = migration_table::read(&bytes, "") else {
        panic!("not a table");
    };
    assert_eq!(table.header, strings(&["Date", "Amount", "Category"]));
    assert_eq!(table.rows[0], strings(&["2024-02-01", "-12.50", "Cafe"]));
}

#[test]
fn signatureIgnoresCaseAndBlanks() {
    let a = MigrationTable::new(strings(&["Дата", " Сумма "]), vec![], 0);
    let b = MigrationTable::new(strings(&["дата", "СУММА"]), vec![], 0);
    let c = MigrationTable::new(strings(&["дата", "сумма", "счёт"]), vec![], 0);
    assert_eq!(a.signature(), b.signature());
    assert_ne!(a.signature(), c.signature());
}

// MARK: Amounts and dates of other applications

fn amount(text: &str) -> Option<i64> {
    migration_amounts::parse(text).map(|r| r.amount.raw)
}

fn currency(text: &str) -> Option<CurrencyCode> {
    migration_amounts::parse(text).and_then(|r| r.currency)
}

#[test]
fn amountsInEveryCommonShape() {
    assert_eq!(amount("-1 234,56"), Some(-12_345_600));
    assert_eq!(amount("1,234.56"), Some(12_345_600));
    assert_eq!(amount("1.234,56"), Some(12_345_600));
    assert_eq!(amount("(1 234,56)"), Some(-12_345_600));
    assert_eq!(amount("1,500"), Some(15_000_000));
    assert_eq!(amount("1,5"), Some(15_000));
    assert_eq!(amount("350"), Some(3_500_000));
    assert_eq!(amount("−350 ₽"), Some(-3_500_000));
    assert_eq!(amount("1\u{00A0}000,00"), Some(10_000_000));
    assert_eq!(amount("1 250 000"), Some(12_500_000_000));
    assert_eq!(amount("-0.015"), Some(-150));
}

#[test]
fn currencyOfTheCell() {
    assert_eq!(currency("$12.50"), Some(CurrencyCode::new("USD")));
    assert_eq!(currency("12.50 USD"), Some(CurrencyCode::new("USD")));
    assert_eq!(currency("1 234 руб."), Some(CurrencyCode::new("RUB")));
    assert_eq!(currency("5 000 ₸"), Some(CurrencyCode::new("KZT")));
    assert_eq!(currency("350"), None);
}

#[test]
fn notAmounts() {
    for text in ["", "Кафе", "12 5", "1-2", "01.02.2024"] {
        assert_eq!(amount(text), None, "{text}");
    }
}

#[test]
fn dates() {
    let may1 = Some(DateOnly::new(2023, 5, 1));
    let day = |text: &str, order: Order| migration_dates::parse(text, order).map(|m| m.day);
    let minute = |text: &str, order: Order| migration_dates::parse(text, order).and_then(|m| m.minute_of_day);
    assert_eq!(day("2023-05-01", Order::DayFirst), may1);
    assert_eq!(day("01.05.2023", Order::MonthFirst), may1);
    assert_eq!(day("01.05.23", Order::DayFirst), may1);
    assert_eq!(day("5/1/2023", Order::MonthFirst), may1);
    assert_eq!(day("1/5/2023", Order::DayFirst), may1);
    assert_eq!(minute("2023-05-01T14:05:00Z", Order::DayFirst), Some(14 * 60 + 5));
    assert_eq!(minute("5/1/2023 2:05 PM", Order::MonthFirst), Some(845));
    assert_eq!(minute("5/1/2023 12:10 AM", Order::MonthFirst), Some(10));
    assert_eq!(minute("01.05.2023", Order::DayFirst), None);
}

#[test]
fn notDates() {
    for text in ["31.02.2023", "1 234,56", "Кафе 12.05.2023", "350"] {
        assert!(migration_dates::parse(text, Order::DayFirst).is_none(), "{text}");
    }
}

#[test]
fn theOrderIsDecidedForTheWholeColumn() {
    let order = |texts: &[&str]| migration_dates::order_for(&strings(texts));
    assert_eq!(order(&["03/04/2023", "13/04/2023"]), Order::DayFirst);
    assert_eq!(order(&["03/04/2023", "04/13/2023"]), Order::MonthFirst);
    assert_eq!(order(&["03/04/2023"]), Order::DayFirst);
    assert_eq!(order(&["2023-04-13"]), Order::DayFirst);
}
