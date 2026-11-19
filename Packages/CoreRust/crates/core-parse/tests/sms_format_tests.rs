//! Bank message formats: the file, the reading, the validator, the built-in set, the library,
//! the folder, the proposal and the owner's own formats. Every text here is made up.
#![allow(non_snake_case)]

mod common;

use common::{dec, parser, today};
use core_kit::kit::calendar_context::TimeOfDay;
use core_kit::{AmountE4, CurrencyCode, DateOnly, Money};
use core_parse::quick_entry::{BankBrand, BankMessage, BankOperation, BankTextParser};
use core_parse::reading::CashbackReading;
use core_parse::sms_format::sms_built_in_formats::{self, FILES};
use core_parse::sms_format::*;

fn format_full(
    pattern: &str,
    columns: &str,
    operation: Option<BankOperation>,
    examples: &[&str],
    id: &str,
    bank: BankBrand,
) -> SmsFormat {
    let mut format = SmsFormat::new(
        id,
        pattern,
        columns.split(';').map(|c| SmsColumn::from_name(c).unwrap_or(SmsColumn::Skip)).collect(),
        examples.iter().map(|e| e.to_string()).collect(),
    );
    format.operation = operation;
    format.bank = bank;
    format
}

fn format(pattern: &str, columns: &str, examples: &[&str]) -> SmsFormat {
    format_full(pattern, columns, None, examples, "t", BankBrand::Unknown)
}

fn format_id(pattern: &str, columns: &str, examples: &[&str], id: &str) -> SmsFormat {
    format_full(pattern, columns, None, examples, id, BankBrand::Unknown)
}

fn money_in(text: &str, code: &str) -> Money {
    Money::new(AmountE4::from_decimal(dec(text)).unwrap(), CurrencyCode::new(code))
}

fn money(text: &str) -> Money {
    money_in(text, "RUB")
}

fn read(format: &SmsFormat, text: &str) -> Option<Result<SmsFormatReading, SmsUnreadable>> {
    format.read(text, &CurrencyCode::rub(), None)
}

fn reading(format: &SmsFormat, text: &str) -> SmsFormatReading {
    read(format, text).expect("matches").expect("reads")
}

fn outcome(library: &SmsFormatLibrary, text: &str) -> SmsFormatOutcome {
    library.outcome(text, None, &SmsFormatChoices::new(), None, &CurrencyCode::rub())
}

// MARK: - File

#[test]
fn fileTextRoundTrips() {
    let source = format_full(
        r"^Paid (\d+) at (.+)$",
        "outcome;payee",
        Some(BankOperation::Purchase),
        &["Paid 5 at SAMPLE", "Paid 7 at OTHER"],
        "t",
        BankBrand::Sber,
    );
    assert_eq!(SmsFormat::parse(&source.file_text(), "t"), Ok(source));
}

#[test]
fn theFileOfTheShapeOfASharedFormatIsRead() {
    let text = "^Card (\\d{4}) paid ([\\d.]+) (\\w{3}) at (.+) on (\\d{2}\\.\\d{2}\\.\\d{2}) mcc (\\d{4})$\n-----COLUMNS-----\ncard;outcome;instrument;payee;date#dd.MM.yy;mcc\n-----EXAMPLE-----\nCard 1234 paid 10.50 USD at SAMPLE on 03.04.26 mcc 5812";
    let parsed = SmsFormat::parse(text, "x").unwrap();
    assert_eq!(parsed.columns.len(), 6);
    assert_eq!(parsed.columns[4], SmsColumn::Date("dd.MM.yy".into()));
    assert!(SmsFormatValidator::problems(&parsed, &[]).is_empty());
}

#[test]
fn aFileWithoutAnExpressionIsRefused() {
    assert_eq!(SmsFormat::parse("\n\n", "x"), Err(SmsFormatProblem::MissingPattern));
}

#[test]
fn aFileWithoutColumnsIsRefused() {
    assert_eq!(SmsFormat::parse("^a$\n-----EXAMPLE-----\na", "x"), Err(SmsFormatProblem::MissingColumns));
}

#[test]
fn anUnknownColumnIsNamed() {
    assert_eq!(
        SmsFormat::parse("^(a)$\n-----COLUMNS-----\nrubbish", "x"),
        Err(SmsFormatProblem::UnknownColumn("rubbish".into()))
    );
}

#[test]
fn anUnknownSectionIsRefused() {
    assert_eq!(
        SmsFormat::parse("^(a)$\n-----COLUMNS-----\npayee\n-----SPAM-----\nx", "x"),
        Err(SmsFormatProblem::UnknownSection("-----SPAM-----".into()))
    );
}

#[test]
fn anUnknownOperationIsRefused() {
    assert_eq!(
        SmsFormat::parse("^(a)$\n-----COLUMNS-----\npayee\n-----OPERATION-----\nswim", "x"),
        Err(SmsFormatProblem::UnknownOperation("swim".into()))
    );
}

// MARK: - Reading

#[test]
fn readsAmountPlaceBalanceCardAndTime() {
    let f = format(
        r"^(\d{4}) (\d\d:\d\d) paid ([\d\s]+,\d\d) RUB at (.+), left ([\d\s]+,\d\d)$",
        "card;time;outcome;payee;balance",
        &[],
    );
    let reading = reading(&f, "1234 08:05 paid 1 250,50 RUB at SAMPLE CAFE, left 10 000,00");
    assert_eq!(reading.money, Some(money("1250.5")));
    assert_eq!(reading.operation, Some(BankOperation::Purchase));
    assert_eq!(reading.merchant.as_deref(), Some("SAMPLE CAFE"));
    assert_eq!(reading.card_last4.as_deref(), Some("1234"));
    assert_eq!(reading.time, Some(TimeOfDay::new(8, 5)));
    assert_eq!(reading.balance, Some(money("10000")));
}

#[test]
fn theForeignAmountKeepsItsOwnCurrency() {
    let f = format(r"^paid ([\d.]+) (\w{3}) of ([\d.]+) (\w{3})$", "op_outcome;op_instrument;outcome;instrument", &[]);
    assert_eq!(reading(&f, "paid 12.50 USD of 1100.00 RUB").money, Some(money_in("12.5", "USD")));
}

#[test]
fn feeAndCashbackAreFieldsOfTheOperation() {
    let f = format(r"^paid ([\d.]+), fee ([\d.]+), cashback ([\d.]+)$", "outcome;fee;cashback", &[]);
    let reading = reading(&f, "paid 100.00, fee 1.50, cashback 2.00");
    assert_eq!(reading.money, Some(money("100")));
    assert_eq!(reading.fee, Some(money("1.5")));
    assert_eq!(reading.cashback, Some(money("2")));
    let message = reading.message("x").unwrap();
    assert!(message.fee == Some(money("1.5")) && message.cashback == Some(money("2")));
}

#[test]
fn aFeeAloneIsTheOperation() {
    let f = format(r"^fee ([\d.]+)$", "fee", &[]);
    let reading = reading(&f, "fee 30.00");
    assert_eq!(reading.operation, Some(BankOperation::Fee));
    assert_eq!(reading.money, Some(money("30")));
    assert_eq!(reading.fee, None);
}

#[test]
fn readsMCCSyncidAndComment() {
    let f = format(r"^(\d+) ([\d.]+) (\w+) (.+)$", "mcc;outcome;syncid;comment", &[]);
    let reading = reading(&f, "5812 10.00 AB12 lunch with a friend");
    assert_eq!(reading.mcc, Some(5812));
    assert_eq!(reading.syncid.as_deref(), Some("AB12"));
    assert_eq!(reading.comment.as_deref(), Some("lunch with a friend"));
}

#[test]
fn readsADayByItsPattern() {
    let f = format(r"^(\d{2}\.\d{2}\.\d{4} \d{2}:\d{2}) ([\d.]+)$", "date#dd.MM.yyyy HH:mm;outcome", &[]);
    let reading = reading(&f, "03.04.2026 21:15 10.00");
    assert_eq!(reading.day, Some(DateOnly::new(2026, 4, 3)));
    assert_eq!(reading.time, Some(TimeOfDay::new(21, 15)));
}

#[test]
fn aDayWithoutAYearTakesTheYearOfToday() {
    let f = format(r"^(\d{2}\.\d{2}) ([\d.]+)$", "date#dd.MM;outcome", &[]);
    let with_today = f.read("03.04 10.00", &CurrencyCode::rub(), Some(DateOnly::new(2026, 6, 1))).unwrap().unwrap();
    assert_eq!(with_today.day, Some(DateOnly::new(2026, 4, 3)));
    assert_eq!(reading(&f, "03.04 10.00").day, None);
}

#[test]
fn theOperationOfTheFileOverridesTheColumn() {
    let f = format_full(r"^back ([\d.]+)$", "income", Some(BankOperation::Refund), &[], "t", BankBrand::Unknown);
    assert_eq!(reading(&f, "back 9.00").operation, Some(BankOperation::Refund));
}

#[test]
fn aFormatWithoutAnAmountColumnCreatesNothing() {
    let f = format(r"^balance ([\d.]+)$", "balance", &[]);
    let reading = reading(&f, "balance 5.00");
    assert!(f.is_informational());
    assert_eq!(reading.balance, Some(money("5")));
    assert_eq!(reading.message("x"), None);
}

#[test]
fn aTextTheExpressionDoesNotFitIsNotRead() {
    assert!(read(&format(r"^paid ([\d.]+)$", "outcome", &[]), "hello").is_none());
}

#[test]
fn aGroupThatIsNotANumberIsReportedByItsColumn() {
    let f = format(r"^paid (\w+)$", "outcome", &[]);
    let Some(Err(failure)) = read(&f, "paid lots") else { panic!("expected a failure") };
    assert_eq!(failure.column, "outcome");
}

#[test]
fn amountsAsBanksWriteThem() {
    for (text, value) in [
        ("1 250,50", "1250.5"),
        ("1,250.50", "1250.5"),
        ("1.250,50", "1250.5"),
        ("−450", "450"),
        ("450.5", "450.5"),
        ("1 000 000", "1000000"),
        ("1.250.000", "1250000"),
        ("7", "7"),
    ] {
        assert_eq!(SmsFormatNumbers::amount(text), Some(AmountE4::from_decimal(dec(value)).unwrap()), "{text}");
    }
}

// MARK: - Validator

fn good() -> SmsFormat {
    format_id(r"^paid (\d+) at (.+)$", "outcome;payee", &["paid 5 at SAMPLE"], "a")
}

#[test]
fn aGoodFormatHasNoProblems() {
    assert!(SmsFormatValidator::problems(&good(), &[]).is_empty());
}

#[test]
fn aBrokenExpressionIsNamed() {
    let mut f = good();
    f.pattern = "^(unclosed".into();
    assert_eq!(SmsFormatValidator::problems(&f, &[]), vec![SmsFormatProblem::InvalidPattern]);
}

#[test]
fn groupsMustEqualColumns() {
    let mut f = good();
    f.columns = vec![SmsColumn::Outcome];
    assert_eq!(
        SmsFormatValidator::problems(&f, &[]),
        vec![SmsFormatProblem::GroupCountMismatch { groups: 2, columns: 1 }]
    );
}

#[test]
fn aColumnTwiceIsRefused() {
    let mut f = good();
    f.columns = vec![SmsColumn::Outcome, SmsColumn::Outcome];
    assert_eq!(SmsFormatValidator::problems(&f, &[]), vec![SmsFormatProblem::DuplicateColumn("outcome".into())]);
}

#[test]
fn aBadDatePatternIsRefused() {
    let mut f = format(r"^(\S+)$", "date#xx", &["a"]);
    assert_eq!(SmsFormatValidator::problems(&f, &[]), vec![SmsFormatProblem::BadDateFormat("xx".into())]);
    f.columns = vec![SmsColumn::Date("dd.MM.yyyy".into())];
    assert!(!SmsFormatValidator::problems(&f, &[]).contains(&SmsFormatProblem::BadDateFormat("dd.MM.yyyy".into())));
}

#[test]
fn aFormatWithoutExamplesIsRefused() {
    let mut f = good();
    f.examples = Vec::new();
    assert_eq!(SmsFormatValidator::problems(&f, &[]), vec![SmsFormatProblem::NoExamples]);
}

#[test]
fn anExampleHasToFitItsOwnExpression() {
    let mut f = good();
    f.examples = vec!["paid 5 at SAMPLE".into(), "something else".into()];
    assert_eq!(SmsFormatValidator::problems(&f, &[]), vec![SmsFormatProblem::ExampleDoesNotMatch(2)]);
}

#[test]
fn anExampleThatCannotBeReadIsNamedWithItsColumn() {
    let mut f = good();
    f.pattern = r"^paid (\d+) (\w+) SAMPLE$".into();
    f.columns = vec![SmsColumn::Outcome, SmsColumn::OpOutcome];
    f.examples = vec!["paid 5 abc SAMPLE".into()];
    assert_eq!(
        SmsFormatValidator::problems(&f, &[]),
        vec![SmsFormatProblem::ExampleUnreadable { number: 1, column: "op_outcome".into() }]
    );
}

#[test]
fn anExampleThatFitsAnotherFormatOfTheBankIsNamed() {
    let rival = format_id(r"^paid (\d+) at (.+)$", "outcome;payee", &["paid 9 at ELSE"], "b");
    assert_eq!(
        SmsFormatValidator::problems(&good(), &[good(), rival]),
        vec![SmsFormatProblem::ExampleMatchesOther { number: 1, other: "b".into() }]
    );
}

#[test]
fn otherBanksAreNotCompared() {
    let alien = format_full(r"^paid (\d+) at (.+)$", "outcome;payee", None, &["paid 9 at ELSE"], "b", BankBrand::Alfa);
    assert!(SmsFormatValidator::problems(&good(), &[alien]).is_empty());
}

#[test]
fn theSetReportsOnlyTheFormatsWithProblems() {
    let mut bad = good();
    bad.id = "bad".into();
    bad.examples = vec!["nope".into()];
    let mut other = format_id(r"^got (\d+)$", "income", &["got 4"], "ok");
    other.bank = good().bank;
    let report = SmsFormatValidator::problems_of_set(&[bad, other]);
    assert_eq!(report.keys().cloned().collect::<Vec<_>>(), vec!["bad".to_string()]);
}

// MARK: - Built-in formats

fn examples() -> Vec<(SmsFormat, usize)> {
    sms_built_in_formats::formats()
        .into_iter()
        .flat_map(|f| (1..=f.examples.len()).map(move |n| (f.clone(), n)).collect::<Vec<_>>())
        .collect()
}

#[test]
fn everyFileIsReadable() {
    assert_eq!(sms_built_in_formats::formats().len(), FILES.len());
}

#[test]
fn theWholeSetIsValid() {
    assert!(SmsFormatValidator::problems_of_set(&sms_built_in_formats::formats()).is_empty());
}

#[test]
fn everyExampleIsReadByItsFormatAndOnlyByIt() {
    let all = sms_built_in_formats::formats();
    for (format, number) in examples() {
        let text = &format.examples[number - 1];
        let Some(Ok(reading)) = format.read(text, &CurrencyCode::rub(), None) else {
            panic!("{} #{number} not read", format.id)
        };
        // Informational formats give nothing to write; every other one gives an operation.
        assert_eq!(reading.is_informational(), format.is_informational(), "{} #{number}", format.id);
        for other in all.iter().filter(|o| o.id != format.id) {
            assert!(read(other, text).is_none(), "{} also reads {}", other.id, format.id);
        }
    }
}

#[test]
fn aFormatAgreesWithTheScan() {
    for (format, number) in examples().into_iter().filter(|(f, _)| !f.is_informational()) {
        let text = &format.examples[number - 1];
        let by_format = BankTextParser::default().parse(text, None).unwrap();
        let by_scan = BankTextParser::default().scanned(text, None).unwrap();
        let what = format!("{} #{number}", format.id);
        assert_eq!(by_format.operation, by_scan.operation, "{what}");
        assert_eq!(by_format.money, by_scan.money, "{what}");
        assert_eq!(by_format.merchant, by_scan.merchant, "{what}");
        assert_eq!(by_format.card_last4, by_scan.card_last4, "{what}");
        assert_eq!(by_format.balance, by_scan.balance, "{what}");
        assert_eq!(by_format.format_id.as_deref(), Some(format.id.as_str()), "{what}");
    }
}

#[test]
fn theCodeTextCreatesNothing() {
    let parser = BankTextParser::default();
    assert_eq!(parser.parse("Код: 123456. Никому не сообщайте его.", None), None);
    assert!(matches!(
        parser.outcome("Код: 123456. Никому не сообщайте его.", None),
        SmsFormatOutcome::Informational(_)
    ));
}

// MARK: - Library

fn entry_with(id: &str, source: SmsFormatSource, pattern: &str, columns: &str, senders: &[&str]) -> SmsFormatEntry {
    SmsFormatEntry::with(
        format_id(pattern, columns, &[], id),
        source,
        senders.iter().map(|s| s.to_string()).collect(),
        None,
    )
    .unwrap()
}

fn entry(id: &str, source: SmsFormatSource, columns: &str) -> SmsFormatEntry {
    entry_with(id, source, r"^paid (\d+) at (.+)$", columns, &[])
}

#[test]
fn theOwnFormatBeatsTheFolderAndTheFolderTheBuiltInOne() {
    let library = SmsFormatLibrary::new(vec![
        entry("built", SmsFormatSource::BuiltIn, "income;payee"),
        entry("folder", SmsFormatSource::Folder, "outcome;payee"),
        entry("own", SmsFormatSource::Own, "outcome;payee"),
    ]);
    let SmsFormatOutcome::Operation(message) = outcome(&library, "paid 5 at SAMPLE") else { panic!("an operation") };
    assert_eq!(message.format_id.as_deref(), Some("own"));
    assert_eq!(message.operation, BankOperation::Purchase);
}

#[test]
fn twoFormatsOfOneTierThatReadDifferentlyAreAQuestion() {
    let library = SmsFormatLibrary::new(vec![
        entry("one", SmsFormatSource::Folder, "outcome;payee"),
        entry("two", SmsFormatSource::Folder, "income;payee"),
    ]);
    let SmsFormatOutcome::Ambiguous(candidates) = outcome(&library, "paid 5 at SAMPLE") else { panic!("a question") };
    assert_eq!(candidates.iter().map(|c| c.format_id.as_str()).collect::<Vec<_>>(), vec!["one", "two"]);
}

#[test]
fn twoFormatsThatReadTheSameAreNotAQuestion() {
    let library = SmsFormatLibrary::new(vec![
        entry("one", SmsFormatSource::Folder, "outcome;payee"),
        entry("two", SmsFormatSource::Folder, "outcome;payee"),
    ]);
    assert!(matches!(outcome(&library, "paid 5 at SAMPLE"), SmsFormatOutcome::Operation(_)));
}

#[test]
fn theOwnersPickIsRememberedAndUsed() {
    let library = SmsFormatLibrary::new(vec![
        entry("one", SmsFormatSource::Folder, "outcome;payee"),
        entry("two", SmsFormatSource::Folder, "income;payee"),
    ]);
    let mut choices = SmsFormatChoices::new();
    let ids = vec!["one".to_string(), "two".to_string()];
    choices.remember("two", &ids);
    let again = SmsFormatChoices::decoded(choices.encoded().as_deref());
    assert_eq!(again, choices);
    let SmsFormatOutcome::Operation(message) =
        library.outcome("paid 5 at SAMPLE", None, &again, None, &CurrencyCode::rub())
    else {
        panic!("an operation")
    };
    assert_eq!(message.format_id.as_deref(), Some("two"));
}

#[test]
fn aPickOfAFormatOutsideTheSetIsNotRemembered() {
    let mut choices = SmsFormatChoices::new();
    let ids = vec!["one".to_string(), "two".to_string()];
    choices.remember("three", &ids);
    assert_eq!(choices.pick(&ids), None);
}

#[test]
fn aFormatOfASenderIsNotTriedOnAnother() {
    let library = SmsFormatLibrary::new(vec![entry_with(
        "a",
        SmsFormatSource::Folder,
        r"^paid (\d+) at (.+)$",
        "outcome;payee",
        &["SAMPLEBANK"],
    )]);
    let with = |sender: Option<&str>| {
        library.outcome("paid 5 at SAMPLE", sender, &SmsFormatChoices::new(), None, &CurrencyCode::rub())
    };
    assert!(matches!(with(Some("OTHERBANK")), SmsFormatOutcome::NoFormat), "a format of another sender was tried");
    assert!(matches!(with(Some("SampleBank")), SmsFormatOutcome::Operation(_)), "sender not matched");
    assert!(matches!(with(None), SmsFormatOutcome::Operation(_)), "no sender: every format is tried");
}

#[test]
fn aTextNoFormatFitsFallsBackToTheScan() {
    let parser = BankTextParser::new(SmsFormatLibrary::default());
    let text = "MIR-1111 07:55 Покупка 450р SAMPLE CAFE Баланс: 12300р";
    assert_eq!(parser.parse(text, None).unwrap().format_id, None);
}

#[test]
fn theOwnerFormatReadsABankNobodyWroteATemplateFor() {
    let own = entry_with("mine", SmsFormatSource::Own, r"^Spent (\d+) EUR at (.+)$", "outcome;payee", &[]);
    let parser = BankTextParser::new(SmsFormatLibrary::built_in().adding(vec![own]));
    let message = parser.parse("Spent 12 EUR at SAMPLE BAKERY", None).unwrap();
    assert_eq!(message.merchant.as_deref(), Some("SAMPLE BAKERY"));
    assert_eq!(message.format_id.as_deref(), Some("mine"));
}

// MARK: - Folder

fn file(path: &str, text: &str) -> SmsFolderFile {
    SmsFolderFile::new(path, text.as_bytes().to_vec())
}

const FORMAT_TEXT: &str =
    "^paid (\\d+) at (.+)$\n-----COLUMNS-----\noutcome;payee\n-----EXAMPLE-----\npaid 5 at SAMPLE";

#[test]
fn readsSendersFormatsAndCategories() {
    let contents = SmsFormatFolder::read(&[
        file("samplebank_7/senders.txt", "# comment\nSAMPLEBANK\n\n900\n"),
        file("samplebank_7/formats/purchase_1.txt", FORMAT_TEXT),
        file(
            "samplebank_7/categories/main.json",
            r#"[{"category":"Cafe","unified_category":"restaurants","include_mcc":[5812,"5814"],"exclude_mcc":[5815]}]"#,
        ),
    ]);
    assert!(contents.skipped.is_empty());
    assert_eq!(contents.bank_count, 1);
    let entry = contents.entries.first().unwrap();
    assert_eq!(entry.senders, vec!["SAMPLEBANK", "900"]);
    assert_eq!(entry.bank_name.as_deref(), Some("samplebank"));
    assert_eq!(entry.source, SmsFormatSource::Folder);
    let category = contents.categories.first().unwrap();
    assert!(category.include_mcc == vec![5812, 5814] && category.exclude_mcc == vec![5815]);
    assert!(category.covers(5812) && !category.covers(5815) && !category.covers(1));
}

#[test]
fn aBrokenFileIsSkippedWithItsReasonAndTheRestStillCount() {
    let contents = SmsFormatFolder::read(&[
        file("b_1/formats/good.txt", FORMAT_TEXT),
        file("b_1/formats/bad.txt", "^(unclosed\n-----COLUMNS-----\npayee\n-----EXAMPLE-----\nx"),
        file("b_1/formats/rubbish.txt", "^(a)$\n-----COLUMNS-----\nnonsense"),
        file("b_1/categories/broken.json", "{not json"),
    ]);
    assert_eq!(contents.entries.len(), 1);
    let reason = |path: &str| contents.skipped.iter().find(|s| s.path == path).map(|s| s.problems.clone());
    assert_eq!(reason("b_1/formats/bad.txt"), Some(vec![SmsFormatProblem::InvalidPattern]));
    assert_eq!(reason("b_1/formats/rubbish.txt"), Some(vec![SmsFormatProblem::UnknownColumn("nonsense".into())]));
    assert_eq!(reason("b_1/categories/broken.json"), Some(vec![SmsFormatProblem::BadCategoryFile]));
}

#[test]
fn aFileThatIsNotTextIsSkipped() {
    let bad = SmsFolderFile::new("b/formats/x.txt", vec![0xFF, 0xFE, 0x00, 0xC3]);
    assert_eq!(
        SmsFormatFolder::read(&[bad]).skipped.into_iter().map(|s| s.problems).collect::<Vec<_>>(),
        vec![vec![SmsFormatProblem::NotText]]
    );
}

#[test]
fn theLaterOfTwoFormatsThatClashIsLeftOut() {
    let contents = SmsFormatFolder::read(&[file("b/formats/a.txt", FORMAT_TEXT), file("b/formats/b.txt", FORMAT_TEXT)]);
    assert_eq!(contents.entries.len(), 1);
    assert_eq!(contents.skipped.first().map(|s| s.path.as_str()), Some("b/formats/b.txt"));
    assert_eq!(
        contents.skipped.first().map(|s| s.problems.clone()),
        Some(vec![SmsFormatProblem::ExampleMatchesOther { number: 1, other: "folder.b/formats/a".into() }])
    );
}

#[test]
fn theFolderFormatsAreReadAfterTheOwnOnes() {
    let contents = SmsFormatFolder::read(&[file("b/formats/a.txt", FORMAT_TEXT)]);
    let own = SmsFormatEntry::new(format_id(r"^paid (\d+) at (.+)$", "income;payee", &[], "own"), SmsFormatSource::Own)
        .unwrap();
    let library = SmsFormatLibrary::default().adding(contents.entries).adding(vec![own]);
    let SmsFormatOutcome::Operation(message) = outcome(&library, "paid 5 at SAMPLE") else { panic!("an operation") };
    assert_eq!(message.format_id.as_deref(), Some("own"));
}

#[test]
fn filesOutsideTheLayoutAreIgnored() {
    let contents = SmsFormatFolder::read(&[
        file("readme.txt", "x"),
        file("b/notes.md", "x"),
        file("b/formats/deep/a.txt", FORMAT_TEXT),
    ]);
    assert!(contents.entries.is_empty() && contents.skipped.is_empty() && contents.bank_count == 0);
}

// MARK: - Proposal

const PROPOSAL_TEXT: &str = "Покупка 450,50 р KOFEMANIYA, карта 4417, остаток 12 300,00 р";

fn proposal_message() -> BankMessage {
    let mut message = BankMessage::new(BankOperation::Purchase, money("450.5"));
    message.merchant = Some("KOFEMANIYA".into());
    message.card_last4 = Some("4417".into());
    message.balance = Some(money("12300"));
    message
}

#[test]
fn theProposedFormatReadsTheTextItCameFrom() {
    let proposed = SmsFormatProposal::propose(PROPOSAL_TEXT, &proposal_message(), "own.1").unwrap();
    assert_eq!(proposed.columns, vec![SmsColumn::Outcome, SmsColumn::Payee, SmsColumn::Card, SmsColumn::Balance]);
    let reading = reading(&proposed, PROPOSAL_TEXT);
    assert_eq!(reading.money, Some(money("450.5")));
    assert_eq!(reading.merchant.as_deref(), Some("KOFEMANIYA"));
    assert_eq!(reading.card_last4.as_deref(), Some("4417"));
    assert_eq!(reading.balance, Some(money("12300")));
}

#[test]
fn theKeptExampleHoldsNoFigureOrShopOfTheText() {
    let proposed = SmsFormatProposal::propose(PROPOSAL_TEXT, &proposal_message(), "own.1").unwrap();
    let example = proposed.examples.first().unwrap();
    assert!(!example.contains("4417") && !example.contains("KOFEMANIYA"));
    assert!(!example.contains("450") && !example.contains("12 300"));
    assert_eq!(proposed.examples.len(), 1);
}

#[test]
fn theProposedFormatIsValidAndFitsAnotherTextOfTheSameShape() {
    let proposed = SmsFormatProposal::propose(PROPOSAL_TEXT, &proposal_message(), "own.1").unwrap();
    assert!(SmsFormatValidator::problems(&proposed, &[]).is_empty());
    let reading = reading(&proposed, "Покупка 99 р VKUSVILL, карта 4417, остаток 800,25 р");
    assert_eq!(reading.money, Some(money("99")));
    assert_eq!(reading.merchant.as_deref(), Some("VKUSVILL"));
    assert_eq!(reading.balance, Some(money("800.25")));
}

#[test]
fn theOperationOfTheCorrectedMessageIsKept() {
    let mut corrected = proposal_message();
    corrected.operation = BankOperation::Refund;
    let proposed = SmsFormatProposal::propose(PROPOSAL_TEXT, &corrected, "own.1").unwrap();
    assert_eq!(proposed.operation, Some(BankOperation::Refund));
    assert_eq!(proposed.columns.first(), Some(&SmsColumn::Income));
}

#[test]
fn withoutTheAmountInTheTextThereIsNothingToPropose() {
    let mut wrong = proposal_message();
    wrong.money = money("777");
    assert_eq!(SmsFormatProposal::propose(PROPOSAL_TEXT, &wrong, "own.1"), None);
}

// MARK: - The line of a message

fn line_message(pattern: &str, columns: &str, text: &str) -> BankMessage {
    reading(&format(pattern, columns, &[]), text).message(text).unwrap()
}

#[test]
fn cashbackFromTheTextTravelsInTheLine() {
    let message = line_message(
        r"^paid ([\d.]+) at (.+), cashback ([\d.]+)$",
        "outcome;payee;cashback",
        "paid 450.00 at KOFEMANIYA, cashback 9.00",
    );
    let reading = parser().read(&message.suggested_line(None), today(), None);
    assert_eq!(reading.parsed.amount, Some(dec("450")));
    assert_eq!(reading.cashback, Some(CashbackReading::Amount(dec("9"))));
}

#[test]
fn aCashbackInAnotherCurrencyThanTheAmountIsNotWritten() {
    let message = line_message(
        r"^paid ([\d.]+) (\w{3}) at (.+), cashback ([\d.]+)$",
        "op_outcome;op_instrument;payee;cashback",
        "paid 12.00 USD at SAMPLE, cashback 9.00",
    );
    assert_eq!(message.cashback.as_ref().map(|c| c.currency.clone()), Some(CurrencyCode::rub()));
    assert!(!message.suggested_line(None).contains("кэшбэк"));
}

#[test]
fn anIncomeHasNoCashbackInItsLine() {
    let mut message = line_message(
        r"^got ([\d.]+) from (.+), cashback ([\d.]+)$",
        "income;payee;cashback",
        "got 100.00 from SAMPLE, cashback 1.00",
    );
    assert_eq!(message.operation, BankOperation::Income);
    message.cashback = Some(Money::new(AmountE4::whole(1), CurrencyCode::rub()));
    assert!(!message.suggested_line(None).contains("кэшбэк"));
}

#[test]
fn theFeeIsKeptOnTheMessageNotWrittenAsAnOperation() {
    let message = line_message(r"^paid ([\d.]+), fee ([\d.]+)$", "outcome;fee", "paid 100.00, fee 1.50");
    assert_eq!(message.fee, Some(money("1.5")));
    assert_eq!(message.operation, BankOperation::Purchase);
    assert!(!message.suggested_line(None).contains("1.5"));
}

// MARK: - The owner's formats

fn own_good() -> SmsFormat {
    format_id(r"^paid (\d+) at (.+)$", "outcome;payee", &["paid 5 at SAMPLE"], "own.1")
}

#[test]
fn aValidFormatIsKeptAndReadBack() {
    let mut own = OwnSmsFormats::new();
    assert!(own.add(&own_good()).is_empty());
    let again = OwnSmsFormats::decoded(own.encoded().as_deref());
    assert_eq!(again, own);
    assert_eq!(again.formats(), vec![own_good()]);
    assert_eq!(again.entries().first().map(|e| e.source), Some(SmsFormatSource::Own));
}

#[test]
fn anInvalidFormatKeepsNothing() {
    let mut own = OwnSmsFormats::new();
    let mut bad = own_good();
    bad.examples = vec!["nope".into()];
    assert_eq!(own.add(&bad), vec![SmsFormatProblem::ExampleDoesNotMatch(1)]);
    assert!(own.items().is_empty());
}

#[test]
fn aFormatThatClashesWithAKeptOneIsRefused() {
    let mut own = OwnSmsFormats::new();
    own.add(&own_good());
    let mut twin = own_good();
    twin.id = "own.2".into();
    assert_eq!(own.add(&twin), vec![SmsFormatProblem::ExampleMatchesOther { number: 1, other: "own.1".into() }]);
    assert_eq!(own.items().len(), 1);
}

#[test]
fn theSameIdReplacesTheFormat() {
    let mut own = OwnSmsFormats::new();
    own.add(&own_good());
    let mut changed = own_good();
    changed.columns = vec![SmsColumn::Income, SmsColumn::Payee];
    own.add(&changed);
    assert_eq!(own.formats(), vec![changed]);
}

#[test]
fn aFormatIsRemovedById() {
    let mut own = OwnSmsFormats::new();
    own.add(&own_good());
    own.remove("own.1");
    assert!(own.items().is_empty());
}

#[test]
fn garbageDecodesToNothing() {
    assert!(OwnSmsFormats::decoded(Some("not json")).items().is_empty());
    assert!(OwnSmsFormats::decoded(None).items().is_empty());
}
