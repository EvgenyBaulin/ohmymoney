// The vectors are recorded on macOS, and the bytes are checked against the Foundation and ICU
// of macOS; on Linux the Rust core checks the same files (core-rust-linux.yml).
#if canImport(Darwin)

  import CoreKit
  import CoreParse
  import Foundation
  import Testing

  @Suite("CoreParse vectors")
  struct CoreParseVectors {
    private static let today = DateOnly(year: 2026, month: 11, day: 19)

    @Test func inputLines() throws {
      let samples: [(String, String)] = [
        ("uk", "вчора дохід 250"), ("be", "учора даход 250"), ("kk", "кеше кіріс 250"),
        ("uz", "kecha daromad 250"), ("ky", "кечээ киреше 250"), ("tg", "дирӯз даромад 250"),
        ("hy", "երեկ եկամուտ 250"), ("ka", "გუშინ შემოსავალი 250"), ("az", "dünən gəlir 250"),
        ("de", "gestern einkommen 250"), ("fr", "hier revenu 250"), ("es", "ayer ingreso 250"),
        ("it", "ieri entrata 250"), ("pt-PT", "ontem rendimento 250"), ("pl", "wczoraj dochód 250"),
        ("cs", "včera příjem 250"), ("nl", "gisteren inkomen 250"), ("tr", "dün gelir 250"),
        ("zh-Hans", "昨天收入250"), ("zh-Hant", "昨天收入250"), ("ja", "昨日収入250"),
        ("ko", "어제수입250"), ("vi", "hôm qua thu nhập 250"), ("id", "kemarin pendapatan 250"),
        ("th", "เมื่อวานรายได้250"), ("hi", "कल आय २५०"), ("pt-BR", "ontem renda 250"),
        ("ar", "أمس دخل ٢٥٠"), ("he", "אתמול הכנסה 250"),
        ("ru", "вчера доход 250"), ("en", "yesterday income 250"),
        ("ru", "кофе 1 250,50 вчера"), ("en", "coffee 1,250.50 yesterday"),
        ("ru", "продукты (100+50)/3"), ("en", "groceries (100+50)/3"),
        ("ru", "такси 10/0"), ("en", "taxi 10/0"),
        ("ru", "кофе 250 29.02.2024"), ("en", "coffee 250 2024-02-29"),
        ("ru", "кофе 250 29.02.2026"), ("en", "coffee 250 2026-02-29"),
        ("ru", ""), ("en", "−250"), ("en", "coffee ☕ 2*125"),
        ("en", "coffee 275 phone 5550182"),
        ("ru", "телефон +7 900 123 4567 кофе 275"),
        ("en", "coffee 275 79001234567"),
        ("en", "coffee 275 *1234"),
        ("ru", "заказ 9942 кофе 275"),
        ("en", "coffee 275 order 9942"),
        ("en", "ref 9942 coffee 275"),
        ("en", "coffee 275 # 9942"),
        ("ru", "кофе 275 №9942"),
        ("en", "coffee 275 at 14:30"),
        ("en", "cashback 5% coffee 275"),
        ("en", "coffee 275 cashback 5 %"),
        ("en", "coffee 275 fee 12"),
        ("en", "coffee 125 later 275"),
        ("en", "coffee 350+120"),
        ("en", "coffee two hundred"),
        ("ru", "кофе четыреста двадцать пять"),
        ("en", "coffee one thousand two hundred"),
        ("ru", "кофе две тысячи"),
        ("en", "coffee 1.5 thousand"),
        ("ru", "кофе 2 тыс"),
        ("ru", "кофе 275 3 дек"),
        ("ru", "кофе 275 в пятницу"),
        ("en", "coffee 275 on Monday"),
        ("en", "coffee 275 USD later 450"),
        ("en", "coffee $275 later 450"),
        ("en", "coffee 125 later 275 USD"),
      ]
      let cases: [[String: Any]] = samples.map { language, line in
        let parsed = InputLineParser(vocabulary: .empty, calendar: .utc, language: language)
          .parse(line, today: Self.today)
        let amountProblem: String?
        switch parsed.amountProblem {
        case .divisionByZero: amountProblem = "divisionByZero"
        case .tooLarge: amountProblem = "tooLarge"
        case .negative: amountProblem = "negative"
        case .malformed: amountProblem = "malformed"
        case nil: amountProblem = nil
        }
        let dateProblem: Any
        switch parsed.dateProblem {
        case .noSuchDate(let written): dateProblem = ["kind": "noSuchDate", "written": written]
        case .notInYear(let day, let month, let year):
          dateProblem = ["kind": "notInYear", "day": day, "month": month, "year": year]
        case nil: dateProblem = NSNull()
        }
        return [
          "input": [
            "language": language, "text": line, "today": Self.today.iso,
            "timeZone": "UTC", "vocabulary": [String: String](),
          ],
          "expected": [
            "amount": VectorFile.nullable(
              parsed.amount.map { NSDecimalNumber(decimal: $0).stringValue }),
            "amountCanonicalText": VectorFile.nullable(parsed.amountCanonicalText),
            "amountExpression": VectorFile.nullable(parsed.amountExpression),
            "amountProblem": VectorFile.nullable(amountProblem),
            "currency": VectorFile.nullable(parsed.currency?.code),
            "date": VectorFile.nullable(parsed.date?.iso), "dateProblem": dateProblem,
            "kind": parsed.kind.rawValue, "note": parsed.note,
            "tokens": parsed.tokens.map { ["role": $0.role.rawValue, "text": $0.text] },
          ],
        ]
      }
      try VectorFile.check("CoreParse/input-lines", cases: cases)
    }

    @Test func categories() throws {
      let id = try #require(UUID(uuidString: "00000000-0000-0000-0000-000000000001"))
      let cases: [[String: Any]] = [("ru", "Кафе", "кафе"), ("en", "Coffee", "coffee")].map {
        language, name, text in
        let resolved = QuestionResolver.resolve(
          QuestionTerm(text: text), measure: .spending,
          in: QuestionCatalog(categories: [.init(id: id, name: name, kind: .expense)]))
        let result: [String: String]
        switch resolved.chosen {
        case .category(let chosen, let name):
          result = ["id": chosen.uuidString, "kind": "category", "name": name]
        default: result = ["kind": "unresolved"]
        }
        return [
          "input": [
            "language": language, "text": text,
            "categories": [["id": id.uuidString, "kind": "expense", "name": name]],
            "measure": "spending",
          ], "expected": result,
        ]
      }
      try VectorFile.check("CoreParse/categories", cases: cases)
    }
  }

#endif
