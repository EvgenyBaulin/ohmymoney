//! Statement text helpers; the semicolon statements with and without quotes; the text layer of a
//! PDF turnover certificate; format recognition.
#![allow(non_snake_case)]

mod common;

use common::statement_fixtures::{self as fixtures, TBankFile, TBankRow};
use core_csv::statements::statement_descriptions::{clean_merchant, month_number};
use core_csv::statements::statement_model::*;
use core_csv::statements::statement_parsers;
use core_csv::statements::statement_profile::{self, Layout, StatementProfile};
use core_csv::statements::statement_text::{self, civil};
use core_kit::{AmountE4, CurrencyCode, DateOnly};
use core_regex::Regex;

fn rub() -> CurrencyCode {
    CurrencyCode::new("RUB")
}

// MARK: Statement text helpers read the bank's way of writing money, dates and names

#[test]
fn parsesAmounts() {
    let cases: [(&str, i64); 10] = [
        ("-3 014.00 ₽", -30_140_000),
        ("2 208,50", 22_085_000),
        ("-1786,0", -17_860_000),
        ("+ 4,88 ₽", 48_800),
        ("– 5 000 ₽", -50_000_000),
        ("162,5", 1_625_000),
        ("\u{2212}12,30", -123_000),
        ("1\u{00A0}234,56", 12_345_600),
        ("1 234 567,00", 12_345_670_000),
        ("0,00", 0),
    ];
    for (text, raw) in cases {
        assert_eq!(statement_text::parse_amount(text).map(|a| a.raw), Some(raw), "{text}");
    }
}

#[test]
fn refusesWhatIsNoAmount() {
    for text in ["", "abc", "12 abc", "1,2,3,4x", "--5", "5-", "₽", "1.2.3,4"] {
        assert_eq!(statement_text::parse_amount(text), None, "{text}");
    }
}

#[test]
fn repairsRecognitionSlipsOnlyWhenTheResultIsANumber() {
    let repaired = |text: &str| statement_text::parse_repairing_recognition(text).map(|a| a.raw);
    assert_eq!(repaired("3 O14.00 Р"), Some(30_140_000));
    assert_eq!(repaired("l 2S0,50"), Some(12_505_000));
    assert_eq!(repaired("3 014 .00 ₽"), Some(30_140_000));
    assert_eq!(repaired("hello"), None);
}

#[test]
fn collapsesBlanksOfEveryKind() {
    assert_eq!(statement_text::collapse("  a\u{00A0}\u{00A0}b \n c\u{202F}d "), "a b c d");
}

#[test]
fn foldsRepeatedPhrases() {
    let fold = statement_text::collapsing_repeated_phrase;
    assert_eq!(fold("На отпуск На отпуск"), "На отпуск");
    assert_eq!(fold("КИОН Оплата услуг КИОН Оплата услуг"), "КИОН Оплата услуг");
    assert_eq!(fold("Кофе Кофе"), "Кофе");
    assert_eq!(fold("Кофе и чай"), "Кофе и чай");
    assert_eq!(fold("a b a c"), "a b a c");
}

#[test]
fn phoneKeyIgnoresFormatting() {
    assert_eq!(statement_text::phone_key("+7 900 111-22-33"), statement_text::phone_key("89001112233"));
    assert_eq!(statement_text::phone_key("79001112233"), "9001112233");
}

#[test]
fn civilArithmeticRoundTrips() {
    for offset in (-40_000..=40_000).step_by(997) {
        assert_eq!(civil::day_number(civil::date(offset)), offset);
    }
    assert_eq!(civil::day_number(DateOnly::new(1970, 1, 1)), 0);
    assert!(civil::is_valid(DateOnly::new(2028, 2, 29)));
    assert!(!civil::is_valid(DateOnly::new(2026, 2, 29)));
    let a = StatementMoment::new(DateOnly::new(2026, 9, 15), Some(23 * 60 + 5));
    let b = StatementMoment::new(DateOnly::new(2026, 9, 16), Some(7 * 60 + 6));
    assert_eq!(StatementMoment::minutes(&a, &b), Some(8 * 60 + 1));
    assert_eq!(StatementMoment::minutes(&a, &StatementMoment::day(b.day)), None);
}

#[test]
fn decodesWindows1251WhenTheBytesAreNotUTF8() {
    // «Выписка;Сумма» in windows-1251.
    let bytes = [0xC2, 0xFB, 0xEF, 0xE8, 0xF1, 0xEA, 0xE0, 0x3B, 0xD1, 0xF3, 0xEC, 0xEC, 0xE0];
    let decoded = statement_text::decode(&bytes);
    assert_eq!(decoded.text, "Выписка;Сумма");
    assert!(decoded.used_legacy_encoding);
    let utf8 = statement_text::decode("\u{FEFF}Выписка".as_bytes());
    assert!(utf8.text == "Выписка" && !utf8.used_legacy_encoding);
}

#[test]
fn delimitedReaderKeepsStrayQuotesAndMixedEndings() {
    let text = "a;b;c\r\n1;5\" screen;3\n\"x;y\";\"he said \"\"hi\"\"\";\r\n\n4;5;6";
    let rows = statement_text::delimited_rows(text, ';');
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[1], ["1", "5\" screen", "3"]);
    assert_eq!(rows[2], ["x;y", "he said \"hi\"", ""]);
    assert_eq!(rows[3], ["4", "5", "6"]);
}

#[test]
fn cleansMerchantNames() {
    assert_eq!(clean_merchant("FUEL 12345_INT"), "FUEL");
    assert_eq!(clean_merchant("Оплата в SAMPLE SHOP MOSCOW RUS"), "SAMPLE SHOP");
    assert_eq!(clean_merchant("Y.M*Sample Taxi"), "Sample Taxi");
    assert_eq!(clean_merchant("IP Ivanov Bakery"), "Ivanov Bakery");
    assert_eq!(clean_merchant("Оплата в SAMPLE.TECH G TULA RUS"), "SAMPLE.TECH");
    assert_eq!(clean_merchant("KFC"), "KFC");
    assert_eq!(clean_merchant("7 Eleven"), "7 Eleven");
}

#[test]
fn readsMonthNames() {
    assert_eq!(month_number("сентябрь"), Some(9));
    assert_eq!(month_number("Мая"), Some(5));
    assert_eq!(month_number("март"), Some(3));
    assert_eq!(month_number("привет"), None);
}

// MARK: Semicolon statements with every field quoted and no bank named

fn parse_csv(data: &[u8]) -> StatementParseResult {
    match statement_parsers::parse_csv(data, &statement_profile::all()) {
        StatementOutcome::Parsed(result) => *result,
        other => panic!("not parsed: {other:?}"),
    }
}

fn check(result: &StatementParseResult, kind: StatementCheckKind) -> Option<&StatementCheck> {
    result.checks.iter().find(|c| c.kind == kind)
}

#[test]
fn readsEveryRowWithoutLoss() {
    let result = parse_csv(&fixtures::raiffeisen_csv());
    assert_eq!(result.profile_id, "raiffeisen-csv-v1");
    assert_eq!(result.operations.len(), fixtures::raiffeisen_rows().len());
    assert!(result.unparsed.is_empty());
    assert!(result.declined.is_empty());
    assert!(result.is_importable());
    assert_eq!(result.checks.iter().map(|c| c.kind).collect::<Vec<_>>(), [StatementCheckKind::OneAmountPerRow]);
    assert!(result.checks.iter().all(|c| c.passed));
}

#[test]
fn readsAmountsDatesAndStatus() {
    let ops = parse_csv(&fixtures::raiffeisen_csv()).operations;
    assert_eq!(ops[0].amount, AmountE4::whole(-150));
    assert_eq!(ops[0].moment, StatementMoment::new(DateOnly::new(2026, 9, 14), Some(615)));
    assert_eq!(ops[0].posted_on, Some(DateOnly::new(2026, 9, 15)));
    assert_eq!(ops[0].status, StatementStatus::Posted);
    assert_eq!(ops[0].card_tail.as_deref(), Some("1111"));
    assert!(ops[2].status == StatementStatus::Pending && ops[2].posted_on.is_none());
    assert_eq!(ops[2].amount.raw, -22_085_000);
    assert_eq!(ops[4].amount, AmountE4::whole(10_000));
    assert_eq!(ops[3].card_tail, None);
    assert!(ops[0].currency == rub() && ops[0].account_currency == Some(rub()));
}

#[test]
fn readsTheWordingTemplates() {
    use StatementOperationKind as K;
    let ops = parse_csv(&fixtures::raiffeisen_csv()).operations;
    assert!(ops[0].kind == K::Purchase && ops[0].merchant.as_deref() == Some("SAMPLE CAFE"));
    assert_eq!(ops[3].kind, K::SbpTransferOut);
    assert_eq!(ops[3].counterparty.phone.as_deref(), Some("79001112233"));
    assert_eq!(ops[3].counterparty.bank_name.as_deref(), Some("Яндекс"));
    assert_eq!(ops[3].message, None);
    assert_eq!(ops[4].kind, K::PersonTransferIn);
    assert_eq!(ops[4].counterparty.name.as_deref(), Some("Анна Ивановна Т"));
    assert_eq!(ops[4].message.as_deref(), Some("На отпуск"));
    assert_eq!(ops[5].kind, K::PersonTransferOut);
    assert_eq!(ops[5].counterparty.name.as_deref(), Some("Иван П."));
    assert!(ops[6].kind == K::ServicePayment && ops[6].merchant.as_deref() == Some("КИОН Оплата услуг"));
    assert_eq!(ops[7].kind, K::MobileTopUp);
    assert!(ops[8].kind == K::CashbackPayout && ops[8].cashback_month == Some(9));
    assert!(ops[9].kind == K::PurchaseRefund && ops[9].merchant.as_deref() == Some("SAMPLE SHOP"));
    assert_eq!(ops[10].kind, K::ContractIncome);
    assert!(ops[11].kind == K::UnnamedTransferIn && ops[11].counterparty.bank_name.as_deref() == Some("Т-Банк"));
    assert!(ops[12].kind == K::RawCardLine && ops[12].merchant.as_deref() == Some("SAMPLESHOP"));
}

#[test]
fn readsTheLaterWordings() {
    use StatementOperationKind as K;
    let ops = parse_csv(&fixtures::raiffeisen_csv()).operations;
    assert!(ops[13].kind == K::PersonTransferIn && ops[13].counterparty.name.as_deref() == Some("Алексей В."));
    assert!(ops[14].kind == K::OwnContractTransferOut && ops[14].counterparty.is_empty());
    assert!(ops[15].kind == K::CashbackPayout && ops[15].merchant.as_deref() == Some("SAMPLE MARKET"));
    // A two-word name: the repeated message after it is not part of the name.
    assert!(ops[16].kind == K::PersonTransferIn && ops[16].counterparty.name.as_deref() == Some("Мария А"));
    assert_eq!(ops[16].message.as_deref(), Some("Мария"));
    // Transfer by phone without a message and without an identifier, and with a message.
    assert!(ops[17].kind == K::SbpTransferOut && ops[17].counterparty.bank_name.as_deref() == Some("Сбербанк"));
    assert_eq!(ops[17].message, None);
    assert!(
        ops[18].message.as_deref() == Some("За обед") && ops[18].counterparty.bank_name.as_deref() == Some("Т-Банк")
    );
}

#[test]
fn documentNumberIsOptionalAndKept() {
    let ops = parse_csv(&fixtures::raiffeisen_csv()).operations;
    assert_eq!(ops[0].document_id.as_deref(), Some("DOC0001"));
    assert_eq!(ops[4].document_id, None);
}

#[test]
fn theHeaderMayBeQuotedToo() {
    let quoted: Vec<String> = fixtures::RAIFFEISEN_HEADER.split(';').map(|c| format!("\"{c}\"")).collect();
    let text = format!("{}\n{}", quoted.join(";"), fixtures::raiffeisen_line(&fixtures::raiffeisen_rows()[0]));
    assert_eq!(parse_csv(text.as_bytes()).operations.len(), 1);
}

#[test]
fn bothAmountColumnsFilledIsAnUnreadableRowNotAGuess() {
    let mut rows = fixtures::raiffeisen_rows();
    rows[0].income = "10,00".into();
    rows[1].income = String::new();
    rows[1].expense = String::new();
    let result = parse_csv(&fixtures::raiffeisen_csv_of(&rows));
    assert_eq!(result.operations.len(), rows.len() - 2);
    assert_eq!(result.unparsed.len(), 2);
    assert!(result.unparsed.iter().all(|u| u.reason == StatementUnparsedReason::AmountColumnsConflict));
    assert_eq!(check(&result, StatementCheckKind::OneAmountPerRow).map(|c| c.violations), Some(2));
}

#[test]
fn badDateAndBadAmountAreCountedWithTheirSum() {
    let mut rows = fixtures::raiffeisen_rows();
    rows[0].moment = "31.02.2026 10:00".into();
    rows[1].expense = "12x".into();
    let result = parse_csv(&fixtures::raiffeisen_csv_of(&rows));
    assert_eq!(
        result.unparsed.iter().map(|u| u.reason).collect::<Vec<_>>(),
        [StatementUnparsedReason::BadDate, StatementUnparsedReason::BadAmount]
    );
    assert_eq!(result.unparsed_sum(), AmountE4::whole(-150));
}

#[test]
fn rowOfTheWrongWidthIsReportedNotPadded() {
    let text = format!(
        "{}\n\"14.09.2026 10:15\";\"15.09.2026\";\"X\"\n{}",
        fixtures::RAIFFEISEN_HEADER,
        fixtures::raiffeisen_line(&fixtures::raiffeisen_rows()[0])
    );
    let result = parse_csv(text.as_bytes());
    assert_eq!(result.operations.len(), 1);
    assert_eq!(
        result.unparsed,
        [StatementUnparsedLine { source_index: 0, reason: StatementUnparsedReason::ColumnCountMismatch, amount: None }]
    );
}

#[test]
fn readsWindows1251Files() {
    let text =
        format!("{}\n{}", fixtures::RAIFFEISEN_HEADER, fixtures::raiffeisen_line(&fixtures::raiffeisen_rows()[0]));
    // Encode through a scalar table: every character of the fixture is in the code page.
    let bytes: Vec<u8> = text
        .chars()
        .map(|c| match c as u32 {
            value @ 0..128 => value as u8,
            value @ 0x0410..=0x044F => (value - 0x0410 + 0xC0) as u8,
            0x0401 => 0xA8,
            0x0451 => 0xB8,
            _ => panic!("fixture holds a character outside the code page"),
        })
        .collect();
    let result = parse_csv(&bytes);
    assert!(result.used_legacy_encoding);
    assert_eq!(result.operations[0].merchant.as_deref(), Some("SAMPLE CAFE"));
}

// MARK: Semicolon statements with unquoted fields and a debit/credit word

#[test]
fn separatesImportedDeclinedAndUnreadable() {
    let result = parse_csv(&fixtures::vtb_csv());
    assert_eq!(result.profile_id, "vtb-csv-v1");
    assert_eq!(result.operations.len(), 5);
    assert_eq!(result.declined.len(), 1);
    assert_eq!(result.declined[0].amount, AmountE4::whole(-3588));
    assert_eq!(
        result.unparsed.iter().map(|u| u.reason).collect::<Vec<_>>(),
        [StatementUnparsedReason::SignContradictsDirection, StatementUnparsedReason::ColumnCountMismatch]
    );
    // The contradicting line's sum is not lost.
    assert_eq!(result.unparsed[0].amount, Some(AmountE4::whole(700)));
    assert_eq!(result.unparsed_sum(), AmountE4::whole(700));
    let sign = check(&result, StatementCheckKind::SignMatchesDirection).unwrap();
    assert!(!sign.passed && sign.violations == 1 && !sign.blocking);
}

#[test]
fn readsPurchaseCashbackFeeAndCard() {
    let ops = parse_csv(&fixtures::vtb_csv()).operations;
    assert_eq!(ops[0].kind, StatementOperationKind::Purchase);
    assert_eq!(ops[0].amount, AmountE4::whole(-1786));
    assert_eq!(ops[0].cashback_accrued, Some(AmountE4::whole(130)));
    assert_eq!(ops[0].card_tail.as_deref(), Some("1111"));
    assert_eq!(ops[0].merchant.as_deref(), Some("FUEL"));
    assert_eq!(ops[0].mcc.as_deref(), Some("5541"));
    assert_eq!(ops[0].bank_category.as_deref(), Some("Транспорт"));
    assert_eq!(ops[0].fee_amount, None);
    let with_fee = &ops[4];
    assert_eq!(with_fee.fee_amount, Some(AmountE4::whole(15)));
    assert_eq!(with_fee.merchant.as_deref(), Some("SAMPLE KIOSK"));
    assert_eq!(with_fee.comment.as_deref(), Some("Комментарий"));
}

#[test]
fn statusAndWording() {
    let result = parse_csv(&fixtures::vtb_csv());
    let ops = &result.operations;
    assert!(
        ops[1].kind == StatementOperationKind::SbpTransferIn
            && ops[1].counterparty.name.as_deref() == Some("Анна Ивановна Т")
    );
    assert_eq!(ops[2].status, StatementStatus::Pending);
    assert_eq!(ops[3].kind, StatementOperationKind::CashDeposit);
    assert_eq!(result.header.account_tail().as_deref(), Some("0402"));
    assert_eq!(result.header.product_name.as_deref(), Some("Мастер-счёт в рублях"));
}

// MARK: The text layer of a PDF turnover certificate

fn parse_pdf(lines: &[String]) -> StatementParseResult {
    match statement_parsers::parse_pdf_text(lines, &statement_profile::all()) {
        StatementOutcome::Parsed(result) => *result,
        other => panic!("not parsed: {other:?}"),
    }
}

fn with_rows(rows: Vec<TBankRow>) -> Vec<String> {
    TBankFile { rows, ..TBankFile::default() }.lines()
}

#[test]
fn readsTheClosingBalanceWithoutInferringItFromTurnover() {
    let mut lines = fixtures::tbank_lines();
    lines.push("Исходящий остаток: 1 234,56 ₽".into());
    let result = parse_pdf(&lines);
    assert_eq!(result.header.closing_balance, Some(AmountE4::new(12_345_600)));
    assert_eq!(result.header.balance_currency, Some(rub()));
    assert_eq!(parse_pdf(&fixtures::tbank_lines()).header.closing_balance, None);
}

#[test]
fn readsRowsAcrossPagesAndChecksTheFooter() {
    let result = parse_pdf(&fixtures::tbank_lines());
    assert_eq!(result.profile_id, "tbank-pdf-v1");
    assert_eq!(result.operations.len(), fixtures::tbank_rows().len());
    assert!(result.unparsed.is_empty());
    assert!(result.is_importable());
    let footer = check(&result, StatementCheckKind::FooterTotals).unwrap();
    assert!(footer.passed && footer.blocking);
    assert_eq!(result.header.footer_income.map(|a| a.raw), Some(500_123_400));
    assert_eq!(result.header.footer_expense, Some(AmountE4::whole(14_914)));
    assert_eq!(result.header.contract_number.as_deref(), Some("1000000001"));
    assert_eq!(result.header.account_tail().as_deref(), Some("0001"));
    assert_eq!(result.header.period_from, Some(DateOnly::new(2026, 9, 1)));
    assert_eq!(result.header.period_to, Some(DateOnly::new(2026, 9, 30)));
    assert_eq!(result.header.opened_on, Some(DateOnly::new(2026, 1, 1)));
    assert_eq!(check(&result, StatementCheckKind::DatesInPeriod).map(|c| c.passed), Some(true));
}

#[test]
fn theLineWithOneBlankBeforeTheCardIsNotLost() {
    let result = parse_pdf(&fixtures::tbank_lines());
    let tight = &result.operations[3];
    assert_eq!(tight.amount, AmountE4::whole(-841));
    assert_eq!(tight.card_tail.as_deref(), Some("1111"));
    assert_eq!(tight.merchant.as_deref(), Some("SAMPLE.TECH"));
}

#[test]
fn joinsDescriptionContinuationAndTimes() {
    let result = parse_pdf(&fixtures::tbank_lines());
    let transfer = &result.operations[2];
    assert_eq!(transfer.description, "Внешний перевод по номеру телефона +70001112233");
    assert_eq!(transfer.kind, StatementOperationKind::SbpTransferOut);
    assert_eq!(transfer.counterparty.phone.as_deref(), Some("+70001112233"));
    assert_eq!(transfer.card_tail, None);
    assert_eq!(transfer.moment.minute_of_day, Some(12 * 60));
    assert_eq!(transfer.posted_on, Some(DateOnly::new(2026, 9, 15)));
}

#[test]
fn classifiesTheWordings() {
    use StatementOperationKind as K;
    let ops = parse_pdf(&fixtures::tbank_lines()).operations;
    assert_eq!(
        ops.iter().map(|o| o.kind).collect::<Vec<_>>(),
        [
            K::SbpTransferIn,
            K::Purchase,
            K::SbpTransferOut,
            K::Purchase,
            K::CashbackPayout,
            K::BankFee,
            K::OwnContractTransferOut
        ]
    );
    assert_eq!(ops[1].merchant.as_deref(), Some("SAMPLE SHOP"));
    assert_eq!(ops[6].counterparty.contract_ref.as_deref(), Some("1000000002"));
}

#[test]
fn aFormFeedInFrontOfTheRepeatedTableHeadDoesNotLeakIntoTheRow() {
    let mut lines = fixtures::tbank_lines();
    if let Some(last) = lines.iter().rposition(|l| l.starts_with("Дата и время")) {
        lines[last] = format!("\u{0C}{}", lines[last]);
    }
    let result = parse_pdf(&lines);
    assert!(result.operations.iter().all(|o| !o.description.contains("Дата и время")));
    assert_eq!(check(&result, StatementCheckKind::FooterTotals).map(|c| c.passed), Some(true));
}

#[test]
fn theMirrorOfAnInternalTransferNamesTheSendingContract() {
    let mut rows = fixtures::tbank_rows();
    rows.push(TBankRow::new(1_000_000, "Внутрибанковский перевод с договора 1000000002", "—").at("17:00", "17:00"));
    rows.push(TBankRow::new(-2_500, "AIA*Sample MOSCOW RU", "1111").at("18:00", "18:00"));
    let ops = parse_pdf(&with_rows(rows)).operations;
    assert!(
        ops[7].kind == StatementOperationKind::OwnContractTransferIn
            && ops[7].counterparty.contract_ref.as_deref() == Some("1000000002")
    );
    assert!(ops[8].kind == StatementOperationKind::Purchase && ops[8].merchant.as_deref() == Some("AIA*Sample"));
}

#[test]
fn theSignatureBlockIsNotAppendedToTheLastRow() {
    let ops = parse_pdf(&fixtures::tbank_lines()).operations;
    assert_eq!(ops.last().unwrap().description, "Внутренний перевод на договор 1000000002");
}

#[test]
fn aMissingLineAllowsImportAndSaysHowMuchNeedsReview() {
    let mut rows = fixtures::tbank_rows();
    let lost = rows.remove(1);
    // The footer still shows what the bank printed for the full list.
    let full = fixtures::tbank_rows();
    let income: i64 = full.iter().map(|r| r.amount_cents).filter(|c| *c > 0).sum();
    let expense: i64 = -full.iter().map(|r| r.amount_cents).filter(|c| *c < 0).sum::<i64>();
    let lines =
        TBankFile { rows, footer_income: Some(income), footer_expense: Some(expense), page_break_after: Some(3) }
            .lines();
    let result = parse_pdf(&lines);
    let footer = check(&result, StatementCheckKind::FooterTotals).unwrap();
    assert!(!footer.passed && footer.blocking);
    assert_eq!(footer.missing_expense.raw, -lost.amount_cents * 100);
    assert_eq!(footer.missing_income, AmountE4::ZERO);
    assert!(result.is_importable());
}

#[test]
fn aLineThatLooksLikeARowButIsNotIsCountedWithItsAmount() {
    let mut lines = fixtures::tbank_lines();
    let at = lines.iter().position(|l| l.starts_with("16.09.2026")).unwrap_or(0);
    lines.insert(at, "16.09.2026     16.09.2026     -77.00 ₽   garbled without a second amount".into());
    let result = parse_pdf(&lines);
    assert_eq!(result.unparsed.len(), 1);
    assert_eq!(result.unparsed[0].reason, StatementUnparsedReason::UnreadableLine);
    assert_eq!(result.unparsed[0].amount, Some(AmountE4::whole(-77)));
}

#[test]
fn aMissingFooterIsAFailedBlockingCheck() {
    let lines: Vec<String> = fixtures::tbank_lines()
        .into_iter()
        .filter(|l| !l.starts_with("Пополнения:") && !l.starts_with("Расходы:"))
        .collect();
    let result = parse_pdf(&lines);
    let footer = check(&result, StatementCheckKind::FooterTotals).unwrap();
    assert!(!footer.passed && footer.blocking);
}

#[test]
fn foreignCurrencyMarksAreKept() {
    let mut rows = fixtures::tbank_rows();
    rows.push(TBankRow::new(-1_000, "Оплата в SAMPLE SHOP", "1111"));
    let mut lines = with_rows(rows);
    if let Some(index) = lines.iter().rposition(|l| l.contains("-10.00 ₽")) {
        lines[index] = lines[index].replace("-10.00 ₽", "-10.00 $");
    }
    assert_eq!(parse_pdf(&lines).operations.last().unwrap().currency, CurrencyCode::new("USD"));
}

// MARK: Format recognition

#[test]
fn eachFixtureHasExactlyOneProfile() {
    let all = statement_profile::all();
    for (expected, header) in [("vtb-csv-v1", fixtures::VTB_HEADER), ("raiffeisen-csv-v1", fixtures::RAIFFEISEN_HEADER)]
    {
        let cells = statement_text::delimited_rows(header, ';').remove(0);
        let matching: Vec<&str> = all
            .iter()
            .filter(|p| statement_parsers::detect_header_row(&cells, std::slice::from_ref(*p)).is_some())
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(matching, [expected]);
    }
    let pdf = fixtures::tbank_lines();
    let matching: Vec<&str> = all
        .iter()
        .filter(|p| statement_parsers::detect_text_lines(&pdf, std::slice::from_ref(*p)).is_some())
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(matching, ["tbank-pdf-v1"]);
}

#[test]
fn theFileNameDoesNotMatterOnlyTheContent() {
    // There is no name in the API at all; this documents that detection reads bytes only.
    assert!(matches!(
        statement_parsers::parse_csv(&fixtures::raiffeisen_csv(), &statement_profile::all()),
        StatementOutcome::Parsed(_)
    ));
}

#[test]
fn unknownHeaderIsReportedWithItsCells() {
    match statement_parsers::parse_csv(b"Date;Amount;Memo\n2026-01-01;5;x\n", &statement_profile::all()) {
        StatementOutcome::UnknownFormat { header_hint } => assert_eq!(header_hint, ["Date", "Amount", "Memo"]),
        other => panic!("expected unknown format, got {other:?}"),
    }
}

#[test]
fn emptyAndForeignTextAreHandledWithoutCrashing() {
    let all = statement_profile::all();
    assert!(matches!(statement_parsers::parse_csv(&[], &all), StatementOutcome::Unreadable));
    assert!(matches!(statement_parsers::parse_pdf_text(&[], &all), StatementOutcome::Unreadable));
    let foreign = ["Some other document".to_string(), "Total 5".to_string()];
    assert!(matches!(statement_parsers::parse_pdf_text(&foreign, &all), StatementOutcome::UnknownFormat { .. }));
    assert!(matches!(
        statement_parsers::parse_csv(&[0xFF, 0xFE, 0x00, 0x41], &all),
        StatementOutcome::UnknownFormat { .. } | StatementOutcome::Unreadable
    ));
}

#[test]
fn profilesAreDataThatSurvivesStorage() {
    let all = statement_profile::all();
    let encoded = serde_json::to_vec(&all).unwrap();
    let decoded: Vec<StatementProfile> = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(decoded, all);
    match statement_parsers::parse_csv(&fixtures::raiffeisen_csv(), &decoded) {
        StatementOutcome::Parsed(result) => assert_eq!(result.operations.len(), fixtures::raiffeisen_rows().len()),
        other => panic!("not parsed with decoded profiles: {other:?}"),
    }
}

fn alfa_row(day: &str, text: &str, income: &str, expense: &str) -> Vec<String> {
    ["Текущий", "40817000000000000001", "RUR", day, "REF", text, income, expense]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

fn alfa_header() -> Vec<String> {
    [
        "Тип счёта",
        "Номер счета",
        "Валюта",
        "Дата операции",
        "Референс проводки",
        "Описание операции",
        "Приход",
        "Расход",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

#[test]
fn aSpreadsheetTableIsFoundBelowATitleAndZeroColumnsAreEmpty() {
    let rows = vec![
        vec!["Выписка по счёту".to_string()],
        alfa_header(),
        alfa_row("24.11.2026", "Комиссия за обслуживание", "0", "150"),
        alfa_row("2026-11-25 14:30", "SAMPLE SHOP", "0", "1234.5"),
        alfa_row("26.11.2026", "Пополнение", "5000", "0"),
    ];
    let StatementOutcome::Parsed(result) = statement_parsers::parse_table(&rows, &statement_profile::all()) else {
        panic!("not recognised");
    };
    assert_eq!(result.profile_id, "alfa-table-v1");
    assert!(result.unparsed.is_empty());
    assert_eq!(result.operations.len(), 3);
    assert_eq!(result.operations[0].amount, AmountE4::new(-1_500_000));
    assert_eq!(result.operations[0].kind, StatementOperationKind::BankFee);
    assert_eq!(result.operations[0].currency, rub());
    assert_eq!(result.operations[1].amount, AmountE4::new(-12_345_000));
    assert_eq!(result.operations[1].moment.minute_of_day, Some(14 * 60 + 30));
    assert_eq!(result.operations[2].amount, AmountE4::new(50_000_000));
}

#[test]
fn aTableRowWithBothColumnsFilledIsNotGuessed() {
    let rows = vec![alfa_header(), alfa_row("24.11.2026", "X", "10", "20")];
    let StatementOutcome::Parsed(result) = statement_parsers::parse_table(&rows, &statement_profile::all()) else {
        panic!("not recognised");
    };
    assert!(result.operations.is_empty());
    assert_eq!(result.unparsed.len(), 1);
}

#[test]
fn anUnknownTableIsReportedWithItsFirstRowAndTextIsNotAWorkbook() {
    let rows = vec![vec!["a".to_string(), "b".to_string()], vec!["1".to_string(), "2".to_string()]];
    let StatementOutcome::UnknownFormat { header_hint } =
        statement_parsers::parse_table(&rows, &statement_profile::all())
    else {
        panic!("expected unknownFormat");
    };
    assert_eq!(header_hint, ["a", "b"]);
    assert!(statement_parsers::parse_spreadsheet(b"a;b\n1;2\n", &statement_profile::all()).is_none());
}

#[test]
fn everyRulePatternCompiles() {
    for profile in statement_profile::all() {
        for rule in &profile.description_rules {
            assert!(Regex::new(&rule.pattern, true).is_ok(), "{}/{}", profile.id, rule.id);
        }
        if let Layout::PdfText { layout } = &profile.layout {
            for pattern in [&layout.row_pattern, &layout.time_pattern].into_iter().chain(&layout.skip_patterns) {
                assert!(Regex::new(pattern, false).is_ok(), "{}", profile.id);
            }
        }
    }
}
