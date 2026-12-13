// The vectors are recorded on macOS, and the bytes are checked against the Foundation and ICU
// of macOS; on Linux the Rust core checks the same files (core-rust-linux.yml).
#if canImport(Darwin)

  import CoreKit
  import Foundation
  import Testing

  @testable import CoreCSV

  /// The CSV vectors: every key is lower-case letters and underscores, so the keys sort the same in
  /// `JSONSerialization` (case-insensitive, numeric) and in a plain byte order. Bytes that need not be
  /// UTF-8 travel as base64.
  @Suite("CoreCSV vectors")
  struct CoreCSVVectors {
    // MARK: Values

    @Test func values() throws {
      var cases: [[String: Any]] = []
      for raw: Int64 in [0, 1, -1, 5_000, -12_345_678, 10_000, 2_500_000, Int64.max, Int64.min] {
        cases.append([
          "input": ["amount_raw": String(raw)],
          "expected": ["text": CSVValue.string(amount: AmountE4(raw: raw))],
        ])
      }
      for text in ["92.3456", "0.1", "-0.000001", "100", "1e3", "12345678901234567890.123"] {
        let decimal = try #require(Decimal(string: text, locale: Locale(identifier: "en_US_POSIX")))
        cases.append([
          "input": ["decimal": text], "expected": ["text": CSVValue.string(decimal: decimal)],
        ])
      }
      for millis: Int64 in [
        0, 1_789_680_600_000, 1_789_680_600_999, -1, -500, -86_400_000, 951_782_400_000,
        4_102_444_800_000, -12_219_292_800_000, -12_219_292_800_001, -62_135_769_600_000,
      ] {
        let date = Date(timeIntervalSince1970: Double(millis) / 1000)
        cases.append([
          "input": ["instant_millis": String(millis)],
          "expected": ["text": CSVValue.string(instant: date)],
        ])
      }
      for text in [
        "2026-09-17T21:30:00Z", "", "2026-09-17", "2026-13-17T21:30:00Z", "x026-09-17T21:30:00Z",
        "2026-02-31T00:00:00Z", "2026-12-31T23:59:60Z", "+999-01-01T00:00:00Z",
        "1582-10-04T12:00:00Z",
        "1582-10-15T00:00:00Z", "2026-09-17T24:00:00Z", "２026-09-17T21:30:00Z",
        "2026-09-17 21:30:00Z",
      ] {
        let read = CSVValue.instant(text).map { Int64(($0.timeIntervalSince1970 * 1000).rounded()) }
        cases.append([
          "input": ["read_instant": text],
          "expected": ["millis": VectorFile.nullable(read.map(String.init))],
        ])
      }
      try VectorFile.check("CoreCSV/values", cases: cases)
    }

    // MARK: Writer

    static let writerTables: [[[String]]] = [
      [["id", "note"], ["1", "plain"], ["2", "comma, inside"], ["3", "quote \" inside"]],
      [["a", "b"], ["line\nbreak", "cr\rhere"], ["crlf\r\nboth", ""], ["", ""]],
      [["only"], [""], ["x"], [""]],
      [["unicode"], ["Привет, мир"], ["e\u{301}"], [",\u{301}"], ["\r\n"], ["😀"], ["\u{FEFF}"]],
      [["sum", "day"], ["-1234.5678", "2026-09-17"], ["\"", "\"\""], [" lead", "trail "]],
      [["empty"]],
    ]

    @Test func writer() throws {
      let cases: [[String: Any]] = Self.writerTables.map { table in
        var writer = CSVWriter(columns: table[0])
        for row in table.dropFirst() { writer.append(row) }
        return [
          "input": ["rows": table],
          "expected": ["text": String(decoding: writer.data(), as: UTF8.self)],
        ]
      }
      try VectorFile.check("CoreCSV/writer", cases: cases)
    }

    // MARK: Reader

    static let readerInputs: [[UInt8]] = {
      let texts = [
        "id,note\n1,plain\n", "id,note\r\n1,plain\r\n2,x", "a,b\r1,2\r", "a,b\n\n1,2\n\n",
        "a,b\n\"x,y\",\"he said \"\"hi\"\"\"\n", "a\n\"multi\nline\"\n", "a,b\n\"open,1\n2,3\n",
        "a,b\n1\n", "a,a\n1,2\n", "\u{FEFF}id\n1", "\u{FEFF}\u{FEFF}id\n1", "", "\u{FEFF}", "\"\"",
        "a,b\nx\"y,z\n", "a\n\"q\"tail\n", "col\n,\n", "a,b\n1,2,3\n", "\r\n\r\n", "x,\"\"\n",
        "a,b\n\"\"\n",
      ]
      var inputs = texts.map { Array($0.utf8) }
      inputs.append([0xEF, 0xBB, 0xBF, 0x41, 0xFF, 0x0A])
      inputs.append([0xC3])
      inputs.append([0x61, 0x2C, 0x62, 0x0A, 0xC0, 0x80])
      return inputs
    }()

    static func readerError(_ error: Error) -> [String: Any] {
      switch error as? CSVError {
      case .invalidEncoding?: return ["error": "invalid_encoding"]
      case .columnCountMismatch(let expected, let found, let row)?:
        return ["error": "column_count_mismatch", "expected": expected, "found": found, "row": row]
      case .duplicateColumn(let name)?: return ["error": "duplicate_column", "name": name]
      case nil: return ["error": "unknown"]
      }
    }

    @Test func reader() throws {
      let cases: [[String: Any]] = Self.readerInputs.map { bytes in
        let data = Data(bytes)
        let rows: Any
        do { rows = try CSVReader.rows(from: data) } catch { rows = Self.readerError(error) }
        let maps: Any
        do {
          let all = try CSVReader.rows(from: data)
          let header = all.first ?? []
          let dictionaries = try CSVReader.dictionaries(from: data)
          // Each map as pairs in the order of the header, so no key order is left to a writer.
          maps = dictionaries.map { map in header.map { [$0, map[$0] ?? ""] } }
        } catch { maps = Self.readerError(error) }
        return [
          "input": ["base64": data.base64EncodedString()],
          "expected": ["dictionaries": maps, "rows": rows],
        ]
      }
      try VectorFile.check("CoreCSV/reader", cases: cases)
    }

    // MARK: Tables

    @Test func tables() throws {
      let cases: [[String: Any]] = ExportTables.all.enumerated().map { index, table in
        [
          "input": ["position": index],
          "expected": ["columns": table.columns, "file_name": table.fileName],
        ]
      }
      try VectorFile.check("CoreCSV/tables", cases: cases)
    }

    // MARK: Paste

    @Test func paste() throws {
      let tables = [
        PasteTable(
          columns: ["Дата", "Описание\tс табом", "Сумма"],
          rows: [
            [
              .day(DateOnly(year: 2026, month: 9, day: 17)), .text("Кофе <и> \"чай\" & сок"),
              .amount(AmountE4(raw: -12_345_678)),
            ],
            [.empty, .text("строка\r\nдве\u{2028}три\nчетыре"), .amount(AmountE4(raw: 10_000))],
            [.text("&\u{301}"), .text("\t"), .empty],
          ])
      ]
      let cases: [[String: Any]] = tables.map { table in
        let cells = table.rows.map { row in row.map { PasteTable.text(of: $0) } }
        return [
          "input": ["cells": cells, "columns": table.columns],
          "expected": ["html": table.html, "tab_separated": table.tabSeparated],
        ]
      }
      // The cells are rebuilt on the Rust side from their kinds: amounts by their units.
      let kinds = tables[0].rows.map { row in
        row.map { cell -> [String: Any] in
          switch cell {
          case .text(let text): ["text": text]
          case .amount(let amount): ["amount_raw": String(amount.raw)]
          case .day(let day): ["day": day.iso]
          case .empty: ["empty": true]
          }
        }
      }
      var withKinds = cases
      withKinds[0]["input"] = ["columns": tables[0].columns, "rows": kinds]
      try VectorFile.check("CoreCSV/paste", cases: withKinds)
    }

    // MARK: Regular expressions

    static var profilePatterns: [(pattern: String, insensitive: Bool)] {
      var patterns: [(String, Bool)] = []
      // Preserve the historical regex corpus; the new PDF's rows have dedicated cases below.
      for profile in StatementProfiles.all where profile.id != StatementProfiles.raiffeisenPDF.id {
        patterns += profile.descriptionRules.map { ($0.pattern, true) }
        if case .pdfText(let layout) = profile.layout {
          patterns += [
            layout.rowPattern, layout.timePattern, layout.contractPattern, layout.accountPattern,
            layout.openedPattern, layout.periodPattern, layout.footerIncomePattern,
            layout.footerExpensePattern,
          ].map { ($0, false) }
          patterns += layout.skipPatterns.map { ($0, false) }
        }
      }
      patterns += [
        #"(?i)(?:исходящий остаток|остаток на конец(?: периода)?|closing balance)\s*:?\s*([−\-+\d][\d\s.,]*)(?:\s*(₽|RUB|USD|EUR|\$|€))?\s*$"#,
        #"(?i)(₽|RUB|USD|EUR|\$|€)\s*$"#, #"^\d{2}\.\d{2}\.\d{4}\s+\d{2}\.\d{2}\.\d{4}(?:\s|$)"#,
      ].map { ($0, false) }
      return patterns
    }

    static var sampleTexts: [String] {
      var texts = StatementFixtures.raiffeisenRows.map { StatementText.collapse($0.details) }
      texts += StatementFixtures.vtbLines.map { line in
        let cells = line.split(separator: ";", omittingEmptySubsequences: false).map(String.init)
        return cells.count > 12 ? StatementText.collapse(cells[12] + " | " + cells[11]) : line
      }
      texts += StatementFixtures.tbankLines().map { $0.trimmingCharacters(in: .whitespaces) }
      texts += StatementFixtures.tbankRows.map(\.description)
      texts += [
        "Исходящий остаток: 1 234,56 ₽", "остаток на конец периода 500 USD",
        "Closing balance: -12.00",
        "Кешбэк от Shop", "Кэшбэк за Октябрь", "ВНЕСЕНИЕ НАЛИЧНЫХ", "иван петрович с На счет:",
        "Иван Петрович С. Подарок На счет: *1", "Анна-Мария Ф На счет: *2", "", "   ",
        "Оплата в SAMPLE café", "Перевод себе", "перевод себе", "Ёлка Ёж ёж",
        "CARD *1 1JAN RUB 1.00 X",
      ]
      return texts
    }

    /// Patterns and texts that tell ICU's meanings apart: blanks, line ends, case, digits, groups.
    static let probes: [(pattern: String, text: String, insensitive: Bool)] = [
      (#"\s"#, "\u{85}", false), (#"\s"#, "\u{0B}", false), (#"\s"#, "\u{A0}", false),
      (#"\s"#, "\u{180E}", false), (#"\s"#, "\u{200B}", false),
      (#"\s+"#, "a\u{2028}\u{3000}b", false),
      ("^a$", "a\n", false), ("^a$", "a\r\n", false), ("^a$", "a\u{2028}", false),
      ("^a$", "a\n\n", false), ("a.b", "a\rb", false), ("a.b", "a\u{2028}b", false),
      ("a.b", "a\u{85}b", false), ("a.b", "a\u{0C}b", false), ("ё", "Ё", true),
      (#"\p{Lu}"#, "a", true),
      ("[А-Я]", "ё", true), ("[^А-Яа-яЁё]+", "ABCёd", true), (#"\d+"#, "١٢٣", false),
      (#"\p{Lu}"#, "Ⅻ", false), (#"\p{L}+"#, "Ⅻab", false), ("σ", "ς", true), ("Σ", "ς", true),
      (#"\p{Ll}"#, "ª", false), (#"\p{Lu}"#, "ǅ", false), (#"\w+"#, "a_b1é", false),
      ("(a)|(b)", "b", false), ("(a)?b", "b", false), ("(a*)*b", "aab", false),
      ("(a+?)(b*)", "aabb", false), ("a{2,3}", "aaaa", false), ("(?i:ab)c", "ABc", false),
      ("(?i:ab)c", "ABC", false), ("x(?!y)", "xyxz", false), ("x(?=z)", "xyxz", false),
      ("(?-i:A)b", "aB", true), ("(?-i:A)b", "AB", true), ("^(?:a|ab)c$", "abc", false),
      (#"\.\$\|\+"#, ".$|+", false), (#"[\d.,]+"#, "1 234,56", false), ("(", "x", false),
      ("[z-a]", "x", false), ("a**", "a", false), (#"\p{Nonsense}"#, "x", false),
      ("(?<name>x)y", "xy", false), (#"[\p{Lu}\d]+"#, "AБ12c", false), ("é", "e\u{301}", false),
      (#"\bab\b"#, "ab cab ab", false), ("[^a]", "\n", false), ("(?i)[^а]", "А", false),
    ]

    static func regexCase(_ pattern: String, _ text: String, _ insensitive: Bool) -> [String: Any] {
      let input: [String: Any] = ["insensitive": insensitive, "pattern": pattern, "text": text]
      guard
        let regex = try? NSRegularExpression(
          pattern: pattern, options: insensitive ? [.caseInsensitive] : [])
      else { return ["input": input, "expected": ["error": "invalid_pattern"]] }
      guard let match = regex.firstMatch(in: text, range: NSRange(text.startIndex..., in: text))
      else { return ["input": input, "expected": ["groups": NSNull()]] }
      let groups: [Any] = (0..<match.numberOfRanges).map { index in
        Range(match.range(at: index), in: text).map { String(text[$0]) as Any } ?? NSNull()
      }
      return ["input": input, "expected": ["groups": groups]]
    }

    @Test func regex() throws {
      var cases: [[String: Any]] = []
      for (pattern, insensitive) in Self.profilePatterns {
        for text in Self.sampleTexts { cases.append(Self.regexCase(pattern, text, insensitive)) }
      }
      for probe in Self.probes {
        cases.append(Self.regexCase(probe.pattern, probe.text, probe.insensitive))
      }
      if case .pdfText(let layout) = StatementProfiles.raiffeisenPDF.layout {
        for pattern in [layout.rowPattern, layout.timePattern] {
          for line in StatementFixtures.raiffeisenPDFLines() {
            cases.append(Self.regexCase(pattern, StatementText.collapse(line), false))
          }
        }
      }
      if case .pdfText(let layout) = StatementProfiles.raiffeisenPDF.layout {
        cases.append(
          Self.regexCase(
            layout.rowPattern, "DOC-CARD - 12,00 ₽ - 12,00 ₽ *4242", false))
      }
      try VectorFile.check("CoreCSV/regex", cases: cases)
    }

    // MARK: Statements

    static func amount(_ value: AmountE4?) -> Any {
      value.map { String($0.raw) as Any } ?? NSNull()
    }

    static func operation(_ operation: ImportedOperation) -> [String: Any] {
      [
        "account_amount": amount(operation.accountAmount),
        "account_currency": VectorFile.nullable(operation.accountCurrency?.code),
        "account_ref": operation.accountRef, "amount": String(operation.amount.raw),
        "bank_category": VectorFile.nullable(operation.bankCategory),
        "card_tail": VectorFile.nullable(operation.cardTail),
        "cashback_accrued": amount(operation.cashbackAccrued),
        "cashback_month": operation.cashbackMonth.map { $0 as Any } ?? NSNull(),
        "comment": VectorFile.nullable(operation.comment),
        "counterparty": [
          "bank_name": VectorFile.nullable(operation.counterparty.bankName),
          "card_mask": VectorFile.nullable(operation.counterparty.cardMask),
          "contract_ref": VectorFile.nullable(operation.counterparty.contractRef),
          "name": VectorFile.nullable(operation.counterparty.name),
          "phone": VectorFile.nullable(operation.counterparty.phone),
        ],
        "currency": operation.currency.code, "day": operation.moment.day.iso,
        "description": operation.description, "document": VectorFile.nullable(operation.documentID),
        "fee_amount": amount(operation.feeAmount), "kind": operation.kind.rawValue,
        "mcc": VectorFile.nullable(operation.mcc),
        "merchant": VectorFile.nullable(operation.merchant),
        "message": VectorFile.nullable(operation.message),
        "minute": operation.moment.minuteOfDay.map { $0 as Any } ?? NSNull(),
        "posted_on": VectorFile.nullable(operation.postedOn?.iso), "profile": operation.profileID,
        "source_index": operation.sourceIndex, "status": operation.status.rawValue,
      ]
    }

    static func outcome(_ outcome: StatementOutcome) -> [String: Any] {
      switch outcome {
      case .unreadable: return ["outcome": "unreadable"]
      case .unknownFormat(let hint): return ["header_hint": hint, "outcome": "unknown_format"]
      case .parsed(let result):
        let header = result.header
        return [
          "checks": result.checks.map {
            [
              "blocking": $0.blocking, "kind": $0.kind.rawValue,
              "missing_expense": String($0.missingExpense.raw),
              "missing_income": String($0.missingIncome.raw), "passed": $0.passed,
              "violations": $0.violations,
            ]
          },
          "declined": result.declined.map(Self.operation),
          "header": [
            "account_number": VectorFile.nullable(header.accountNumber),
            "balance_currency": VectorFile.nullable(header.balanceCurrency?.code),
            "closing_balance": amount(header.closingBalance),
            "contract_number": VectorFile.nullable(header.contractNumber),
            "footer_expense": amount(header.footerExpense),
            "footer_income": amount(header.footerIncome),
            "opened_on": VectorFile.nullable(header.openedOn?.iso),
            "period_from": VectorFile.nullable(header.periodFrom?.iso),
            "period_to": VectorFile.nullable(header.periodTo?.iso),
            "product_name": VectorFile.nullable(header.productName),
          ],
          "importable": result.isImportable, "legacy_encoding": result.usedLegacyEncoding,
          "operations": result.operations.map(Self.operation), "outcome": "parsed",
          "profile": result.profileID,
          "unparsed": result.unparsed.map {
            [
              "amount": amount($0.amount), "reason": $0.reason.rawValue,
              "source_index": $0.sourceIndex,
            ]
          },
        ]
      }
    }

    /// windows-1251 of a text whose every character is in the code page.
    static func cp1251(_ text: String) -> [UInt8] {
      var table: [UInt32: UInt8] = [:]
      for byte in 0x80...0xFF {
        let decoded = StatementTextDecoder.decode(Data([UInt8(byte)])).text.unicodeScalars.first
        if let decoded, decoded.value != 0xFFFD { table[decoded.value] = UInt8(byte) }
      }
      return text.unicodeScalars.map { $0.value < 0x80 ? UInt8($0.value) : table[$0.value] ?? 0x3F }
    }

    @Test func statements() throws {
      var csv: [(String, [UInt8])] = []
      csv.append(("raiffeisen", [UInt8](StatementFixtures.raiffeisenCSV())))
      csv.append(("vtb", [UInt8](StatementFixtures.vtbCSV())))
      let raifText =
        ([StatementFixtures.raiffeisenHeader]
        + StatementFixtures.raiffeisenRows.map(StatementFixtures.raiffeisenLine)).joined(
          separator: "\n")
      csv.append(("raiffeisen_cp1251", Self.cp1251(raifText)))
      csv.append(("unknown_header", Array("Дата;Сумма;Что\n01.01.2026;1;x\n".utf8)))
      csv.append(("empty", []))
      csv.append(("blank", Array(" \n\r\n\t".utf8)))
      csv.append(("high_bytes", (0x80...0xFF).map { UInt8($0) }))
      let quotedHeader = StatementFixtures.raiffeisenHeader.split(separator: ";").map {
        "\"\($0)\""
      }
      .joined(separator: ";")
      csv.append(
        (
          "raiffeisen_quoted_header",
          Array(
            ([quotedHeader]
              + StatementFixtures.raiffeisenRows.prefix(3).map(StatementFixtures.raiffeisenLine))
              .joined(separator: "\r\n").utf8)
        ))
      var cases: [[String: Any]] = csv.map { name, bytes in
        [
          "input": ["base64": Data(bytes).base64EncodedString(), "format": "csv", "name": name],
          "expected": Self.outcome(StatementImporter.parseCSV(Data(bytes))),
        ]
      }
      var pdf: [(String, [String])] = []
      pdf.append(("tbank", StatementFixtures.tbankLines()))
      pdf.append(("tbank_no_break", StatementFixtures.tbankLines(pageBreakAfter: nil)))
      pdf.append(("tbank_footer_off", StatementFixtures.tbankLines(footerIncome: 1)))
      pdf.append(
        (
          "tbank_no_footer",
          StatementFixtures.tbankLines().filter {
            !$0.hasPrefix("Пополнения:") && !$0.hasPrefix("Расходы:")
          }
        ))
      pdf.append(
        ("tbank_closing", StatementFixtures.tbankLines() + ["Исходящий остаток: 12 345,67 ₽"]))
      pdf.append(("foreign", ["Some other bank", "Statement of account"]))
      pdf.append(("blank_lines", ["", "   ", "\t"]))
      pdf.append(("raiffeisen_pdf", StatementFixtures.raiffeisenPDFLines()))
      pdf.append(
        ("raiffeisen_pdf_page_break", StatementFixtures.raiffeisenPDFLines(pageBreak: true)))
      pdf.append(
        (
          "raiffeisen_pdf_missing_anchor",
          StatementFixtures.raiffeisenPDFLines().filter {
            !$0.contains("ZR1111111BBB0043")
          }
        ))
      pdf.append(
        (
          "raiffeisen_pdf_centred_card",
          StatementFixtures.raiffeisenPDFDescriptionLines(
            firstPart: "SAMPLE FIRST", continuation: "SAMPLE CENTRED CARD", secondPart: "")
        ))
      for (name, firstPart, continuation) in [
        ("lowercase", "SAMPLE FIRST", "continued text"),
        ("unfinished_word", "SAMPLE Банк", "SYNTHETIC BANK"),
        ("hyphen", "SAMPLE FIRST -", "SYNTHETIC SUFFIX"),
        ("comma", "SAMPLE FIRST,", "SYNTHETIC SUFFIX"),
      ] {
        pdf.append(
          (
            "raiffeisen_pdf_continuation_" + name,
            StatementFixtures.raiffeisenPDFDescriptionLines(
              firstPart: firstPart, continuation: continuation)
          ))
      }
      pdf.append(
        ("raiffeisen_pdf_sbp_and_centred_card", StatementFixtures.raiffeisenPDFCentredCardLines()))
      pdf.append(("raiffeisen_pdf_rows_at_gaps", StatementFixtures.raiffeisenPDFRowsAtGaps()))
      cases += pdf.map { name, lines in
        [
          "input": ["format": "pdf", "lines": lines, "name": name],
          "expected": Self.outcome(StatementImporter.parsePDFText(lines)),
        ]
      }
      try VectorFile.check("CoreCSV/statements", cases: cases)
    }

    // MARK: Profiles

    static func profile(_ profile: StatementProfile) -> [String: Any] {
      let layout: [String: Any]
      switch profile.layout {
      case .delimited(let delimited):
        layout = [
          "amount_style": delimited.amountStyle.rawValue,
          "columns": delimited.columns.keys.sorted().map { [$0, delimited.columns[$0] ?? ""] },
          "credit_words": delimited.creditWords, "debit_words": delimited.debitWords,
          "declined_markers": delimited.declinedMarkers, "delimiter": delimited.delimiter,
          "description_fields": delimited.descriptionFields, "kind": "delimited",
          "pending_markers": delimited.pendingMarkers,
          "required_headers": delimited.requiredHeaders,
        ]
      case .pdfText(let pdf):
        layout = [
          "account_pattern": pdf.accountPattern, "contract_pattern": pdf.contractPattern,
          "footer_expense_pattern": pdf.footerExpensePattern,
          "footer_income_pattern": pdf.footerIncomePattern, "kind": "pdf_text",
          "opened_pattern": pdf.openedPattern, "period_pattern": pdf.periodPattern,
          "row_pattern": pdf.rowPattern, "signature_fragments": pdf.signatureFragments,
          "skip_patterns": pdf.skipPatterns, "time_pattern": pdf.timePattern,
        ]
      }
      return [
        "bank_name": profile.bankName, "file_names_the_bank": profile.fileNamesTheBank,
        "id": profile.id, "layout": layout,
        "rules": profile.descriptionRules.map {
          [
            "card": $0.card.rawValue, "direction": $0.direction.rawValue, "groups": $0.groups,
            "id": $0.id, "kind": $0.kind.rawValue, "pattern": $0.pattern,
          ]
        },
        "time_zone": profile.timeZoneID,
      ]
    }

    /// The profiles are data the Rust side spells out again: every field of every one, in order.
    @Test func profiles() throws {
      let cases: [[String: Any]] = StatementProfiles.all.enumerated().map { index, profile in
        ["input": ["position": index], "expected": Self.profile(profile)]
      }
      try VectorFile.check("CoreCSV/profiles", cases: cases)
    }

    // MARK: Move from other applications

    static let migrationTexts: [(String, String)] = [
      (
        "coinkeeper",
        """
        Данные,Тип,Из,В,Метки,Сумма,Валюта,Сумма в валюте получателя,Валюта получателя,Повторение,Примечание
        05.03.2024,Расход,Наличные,Кафе,,350,RUB,350,RUB,,Латте у дома
        06.03.2024,Доход,Зарплата,Карта Мир,,120000,RUB,120000,RUB,,
        07.03.2024,Перевод,Карта Мир,Наличные,,5000,RUB,5000,RUB,,Снятие
        08.03.2024,Расход,Карта Мир,Еда вне дома,,"1 250,50",RUB,"1 250,50",RUB,,Ужин
        """
      ),
      (
        "zenmoney",
        """
        date;categoryName;payee;comment;outcomeAccountName;outcome;outcomeCurrencyShortTitle;incomeAccountName;income;incomeCurrencyShortTitle;createdDate;changedDate;qrCode
        2024-03-05;Еда / Кафе;Кофейня;Латте;Карта;350;RUB;Карта;0;RUB;2024-03-05 10:00:00;2024-03-05 10:00:00;
        2024-03-06;Зарплата;;;Карта;0;RUB;Карта;120000;RUB;2024-03-06 10:00:00;2024-03-06 10:00:00;
        2024-03-07;;;;Карта;5000;RUB;Наличные;5000;RUB;2024-03-07 10:00:00;2024-03-07 10:00:00;
        2024-03-08;Путешествия;Hotel;;Карта USD;100;USD;Карта USD;0;USD;2024-03-08 10:00:00;2024-03-08 10:00:00;
        """
      ),
      (
        "moneymanager",
        """
        Period,Accounts,Category,Subcategory,Note,RUB,Income/Expense,Description,Amount,Currency,Accounts
        03/05/2024 10:15:00,Cash,Food,Eating out,Latte,350,Exp.,near home,350,RUB,350
        03/06/2024 09:00:00,Card,Salary,,March,120000,Income,,120000,RUB,120000
        03/07/2024 12:00:00,Card,Cash,,,5000,Transfer-Out,,5000,RUB,5000
        03/13/2024 18:30:00,Card,Food,Groceries,Market,"1,250.50",Exp.,,"1,250.50",RUB,"1,250.50"
        """
      ),
      (
        "spreadsheet",
        """
        Отчёт за февраль
        Дата;Описание;Сумма;Категория;Счёт
        01.02.2024;Кофе;-350,00;Кафе;Т-Банк
        02.02.2024;Аванс;45 000,00;Зарплата;Т-Банк
        03.02.2024;Такси;-0,00;Такси;Т-Банк
        04.02.2024;Продукты;-1 200,00;;Наличные
        05.02.2024;Возврат;(300);Кафе;Т-Банк
        xx.02.2024;Ошибка;1;Кафе;Т-Банк
        06.02.2024;Без суммы;;Кафе;Т-Банк
        """
      ),
      ("tabs", "Date\tAmount\tNote\n2024-01-02\t$12.40\tLunch\n2024-01-03\t-7 USD\tBus\n"),
    ]

    static func migration(_ reading: MigrationFileReading) -> [String: Any] {
      switch reading {
      case .numbers: return ["reading": "numbers"]
      case .legacyExcel: return ["reading": "legacy_excel"]
      case .unreadable: return ["reading": "unreadable"]
      case .table(let table, let legacy):
        let mapping = MigrationColumnGuesser.guess(table)
        let parse = MigrationRowReader.read(table, mapping: mapping)
        return [
          "categories": parse.categories.map(\.id), "date_order": mapping.dateOrder.rawValue,
          "header": table.header, "legacy_encoding": legacy,
          "operations": parse.operations.map {
            [
              "category": VectorFile.nullable($0.category?.id),
              "operation": Self.operation($0.operation),
            ]
          },
          "reading": "table",
          "roles": table.header.indices.map { mapping.roles[$0]?.rawValue as Any? ?? NSNull() },
          "rows": table.rows, "signature": table.signature, "skipped_above": table.skippedAbove,
          "source": mapping.source.rawValue, "transfers": parse.transfers,
          "unparsed": parse.unparsed.map {
            [
              "amount": Self.amount($0.amount), "reason": $0.reason.rawValue,
              "source_index": $0.sourceIndex,
            ]
          },
          "zero_lines": parse.zeroLines,
        ]
      }
    }

    static func utf16(_ text: String, littleEndian: Bool) -> [UInt8] {
      var bytes: [UInt8] = littleEndian ? [0xFF, 0xFE] : [0xFE, 0xFF]
      for unit in text.utf16 {
        let pair = [UInt8(unit & 0xFF), UInt8(unit >> 8)]
        bytes += littleEndian ? pair : pair.reversed()
      }
      return bytes
    }

    @Test func migration() throws {
      var files: [(String, String, [UInt8])] = Self.migrationTexts.map {
        ($0.0, "", Array($0.1.utf8))
      }
      let first = Self.migrationTexts[3].1
      files.append(("utf16le", "", Self.utf16(first, littleEndian: true)))
      files.append(("utf16be", "", Self.utf16(first, littleEndian: false)))
      files.append(("cp1251", "", Self.cp1251(first.replacingOccurrences(of: "ё", with: "е"))))
      files.append(("numbers_name", "Budget.numbers", Array("a,b\n1,2\n".utf8)))
      files.append(("legacy_excel", "", [0xD0, 0xCF, 0x11, 0xE0, 0, 0]))
      files.append(("broken_zip", "", [0x50, 0x4B, 0x03, 0x04, 0, 0]))
      files.append(("one_column", "", Array("a\n1\n".utf8)))
      var cases: [[String: Any]] = files.map { name, fileName, bytes in
        [
          "input": [
            "base64": Data(bytes).base64EncodedString(), "file_name": fileName, "name": name,
            "kind": "file",
          ],
          "expected": Self.migration(MigrationTableReader.read(Data(bytes), fileName: fileName)),
        ]
      }
      for text in [
        "1 250,50", "-1,250.50", "(300)", "300 руб.", "$12.40", "12.40 USD", "1.250.000",
        "01.02.2024",
        "1,5", "1,500", "12 34", "€ 5", "−7", "--5", "5-", "abc", "", "1 234 567,89", "0,00",
        "100 долл", "₸1000", "10 xyz", "10 ab", "+42", "1.2.3", ".5", "5.", "1,000.50", "1.000,50",
        "١٢", "1\u{00A0}000", "1\u{202F}000,5",
      ] {
        let reading = MigrationAmounts.parse(text)
        cases.append([
          "input": ["kind": "amount", "text": text],
          "expected": [
            "amount": Self.amount(reading?.amount),
            "currency": VectorFile.nullable(reading?.currency?.code),
            "statement_amount": Self.amount(StatementAmount.parse(text)),
            "statement_repaired": Self.amount(StatementAmount.parseRepairingRecognition(text)),
          ],
        ])
      }
      for text in [
        "2023-05-01", "2023-05-01 14:05:00", "2023-05-01T14:05:00Z", "01.05.2023", "01.05.23 14:05",
        "1/5/2023 2:05 PM", "13/04/2024", "04/13/2024", "12/12/2024 12:30 am", "31.02.2024",
        "2024-01-01 25:00", "May 1 2023", "", "1.2", "01.05.1899", "2024-1-1",
      ] {
        let day = MigrationDates.parse(text, order: .dayFirst)
        let month = MigrationDates.parse(text, order: .monthFirst)
        func moment(_ value: StatementMoment?) -> Any {
          guard let value else { return NSNull() }
          return ["day": value.day.iso, "minute": value.minuteOfDay.map { $0 as Any } ?? NSNull()]
        }
        cases.append([
          "input": ["kind": "date", "text": text],
          "expected": [
            "day_first": moment(day), "month_first": moment(month),
            "order": MigrationDates.order(for: [text]).rawValue,
          ],
        ])
      }
      try VectorFile.check("CoreCSV/migration", cases: cases)
    }
  }

#endif
