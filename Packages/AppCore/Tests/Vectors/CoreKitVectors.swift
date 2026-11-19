// The vectors are recorded on macOS, and the bytes are checked against the Foundation and ICU
// of macOS; on Linux the Rust core checks the same files (core-rust-linux.yml).
#if canImport(Darwin)

  import CoreKit
  import Foundation
  import Testing

  @Suite("CoreKit vectors")
  struct CoreKitVectors {
    @Test func rounding() throws {
      var cases: [[String: Any]] = []
      for text in [
        "0", "0.4999", "0.5", "1.5", "2.5", "-0.4999", "-0.5", "-1.5",
        "-2.5", "1.23445", "-1.23445", "9223372036854775808", "-9223372036854775809",
      ] {
        let value = try #require(Decimal(string: text, locale: Locale(identifier: "en_US_POSIX")))
        let integer: [String: Any]
        do { integer = ["value": String(try DecimalMath.int64(rounding: value))] } catch CoreError
          .amountOutOfRange
        { integer = ["error": "amountOutOfRange"] }
        cases.append([
          "input": ["decimal": text],
          "expected": [
            "integer": integer,
            "scale4": NSDecimalNumber(decimal: DecimalMath.round(value, scale: 4)).stringValue,
          ],
        ])
      }
      try VectorFile.check("CoreKit/rounding", cases: cases)
    }

    @Test func splits() throws {
      let cases: [[String: Any]] = [Int64.min, -10001, -10, -2, 0, 2, 10, 10001, Int64.max]
        .flatMap { raw in
          [1, 2, 3, 7].map { count in
            let amount = AmountE4(raw: raw)
            return [
              "input": ["amount": VectorFile.money(amount), "parts": count],
              "expected": amount.split(into: count).map(VectorFile.money),
            ]
          }
        }
      try VectorFile.check("CoreKit/splits", cases: cases)
    }

    @Test func amounts() throws {
      let cases: [[String: Any]] = try [
        "0", "1 250,50", "1,250.50", "-0.00005", "0.00005",
        "-42", "1\u{00A0}250,50", "1 5", "", "abc", "1..2",
        "922337203685477.5807", "-922337203685477.5808",
      ].map { text in
        var result: [String: Any] = [:]
        if let decimal = DecimalMath.parse(text) {
          do {
            let amount = try AmountE4(decimal: decimal)
            result = [
              "amount": VectorFile.money(amount), "rawE4": String(amount.raw),
              "printed": NumberText.amount(amount, grouping: false, minus: "-"),
            ]
          } catch CoreError.amountOutOfRange { result = ["error": "amountOutOfRange"] }
        } else {
          result = ["error": "invalidDecimal"]
        }
        return ["input": ["text": text], "expected": result]
      }
      try VectorFile.check("CoreKit/amounts", cases: cases)
    }

    @Test func dates() throws {
      let cases: [[String: Any]] = try [
        "1970-01-01", "2000-02-28", "2000-02-29", "2024-02-29",
        "2026-02-28", "2026-12-31", "2100-02-28", "2026-04-30",
      ].map { text in
        let day = try #require(DateOnly(iso: text))
        let month = day.monthKey
        return [
          "input": ["date": text, "timeZone": "UTC"],
          "expected": [
            "date": day.iso, "daysInMonth": CalendarContext.utc.daysInMonth(month),
            "monthStart": month.firstDay.iso, "nextMonthStart": month.next.firstDay.iso,
            "previousMonthStart": month.previous.firstDay.iso,
            "nextDay": CalendarContext.utc.adding(days: 1, to: day).iso,
            "previousDay": CalendarContext.utc.adding(days: -1, to: day).iso,
          ],
        ]
      }
      try VectorFile.check("CoreKit/dates", cases: cases)
    }
  }

#endif
