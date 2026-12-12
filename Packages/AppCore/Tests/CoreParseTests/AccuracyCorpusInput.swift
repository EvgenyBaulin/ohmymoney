import CoreKit
import Foundation
import Testing

@testable import CoreParse

// All identities, shops, amounts and dates are fictional. No external data is used.
// Explicit return ambiguity preserves the question required by the entry flow.
private struct AccuracyLine: Sendable {
  let line: String
  let amount: String
  var currency = "RUB"
  var kind = "expense"
  var day = "2026-11-29"
  var account = "nil"
  var card = "nil"
  var merchant = "nil"
  var payingFor = "nil"
  var beneficiary: String? = nil
  var destination = "nil"
  var category = "nil"
  var forWhom = "nil"
  var unclearReturn = false
  var ambiguous: String? = nil
}

@Suite("Synthetic input accuracy")
struct AccuracyCorpusInputTests {
  private static func id(_ n: Int) -> UUID {
    UUID(uuidString: String(format: "00000000-0000-0000-0000-%012d", n))!
  }

  private static let vocabulary = ParserVocabulary(
    people: [.init(id: id(1), name: "Маша", aliases: ["Masha"])],
    places: [.init(id: id(2), name: "Лунобулка", aliases: ["Moonbun"])],
    paymentMethods: [
      .init(id: id(3), name: "Сбер", aliases: ["сберик", "sber"]),
      .init(id: id(4), name: "Т-Банк", aliases: ["тинёк", "tbank"]),
    ],
    cards: [.init(entry: .init(id: id(5), name: "Синяя", aliases: ["blue"]), accountId: id(3))]
  )

  private func name(_ value: UUID?) -> String {
    switch value {
    case Self.id(1): "Masha"
    case Self.id(2): "Moonbun"
    case Self.id(3): "sber"
    case Self.id(4): "tbank"
    case Self.id(5): "blue"
    case Self.id(6): "Food"
    default: "nil"
    }
  }

  @Test func measure() {
    let parser = InputLineParser(vocabulary: Self.vocabulary, calendar: .utc)
    let today = DateOnly(year: 2026, month: 11, day: 29)
    var report = AccuracyMeasurement()
    var oracle = AccuracyMeasurement()
    var hostile = AccuracyMeasurement()
    let hintBook = InputHintVocabulary(
      parser: Self.vocabulary, categories: [.init(id: Self.id(6), name: "Food")])
    func expectedID(_ name: String) -> UUID? {
      switch name {
      case "sber": Self.id(3)
      case "tbank": Self.id(4)
      case "blue": Self.id(5)
      case "Masha": Self.id(1)
      case "Food": Self.id(6)
      default: nil
      }
    }
    func values(_ read: ParsedInput) -> [String: String] {
      let amount = read.amount.map { NSDecimalNumber(decimal: $0).stringValue } ?? "nil"
      let paying = read.payingFor.map { "\($0.way):\(name($0.personId))" } ?? "nil"
      return [
        "amount": amount, "currency": read.currency?.code ?? "RUB",
        "type": read.transfer == nil ? String(describing: read.kind) : "transfer",
        "day": read.date?.iso ?? today.iso, "account": name(read.paymentMethodId),
        "card": name(read.cardId),
        "merchant": read.placeId == nil ? (read.unknownPlaceName ?? "nil") : name(read.placeId),
        "category": name(read.categoryId), "forWhom": name(read.personId),
        "unclearReturn": String(read.unclearReturn),
        "payingFor": paying, "destination": name(read.transfer?.toAccountId),
      ]
    }
    func assertOnlyFillsMissingFields(_ merged: ParsedInput, original: ParsedInput) {
      var restored = merged
      if original.paymentMethodId == nil { restored.paymentMethodId = nil }
      if original.cardId == nil { restored.cardId = nil }
      if original.categoryId == nil { restored.categoryId = nil }
      if original.placeId == nil { restored.placeId = nil }
      if original.personId == nil { restored.personId = nil }
      if original.forWhom == nil { restored.forWhom = nil }
      #expect(restored == original)
    }
    for (index, item) in Self.lines.enumerated() {
      if let note = item.ambiguous {
        report.excluded += 1
        oracle.excluded += 1
        hostile.excluded += 1
        print("ambiguous: \(item.line) — \(note)")
        continue
      }
      let read = parser.parse(item.line, today: today)
      if let beneficiary = item.beneficiary {
        #expect(name(read.personId) == beneficiary)
      }
      let expected = [
        "amount": item.amount, "currency": item.currency, "type": item.kind,
        "day": item.day, "account": item.account, "card": item.card,
        "merchant": item.merchant, "payingFor": item.payingFor,
        "category": item.category, "forWhom": item.forWhom,
        "destination": item.destination, "unclearReturn": String(item.unclearReturn),
      ]
      report.record(item.line, got: values(read), expected: expected)
      let ideal = InputHints(
        accountId: expectedID(item.account), paymentMethodId: expectedID(item.card),
        categoryId: expectedID(item.category),
        merchant: item.merchant == "Moonbun" ? "Лунобулка" : nil,
        forWhomPersonId: expectedID(item.forWhom))
      let oracleRead = InputHintMerge(read, line: item.line, hints: ideal, vocabulary: hintBook)
        .parsed
      oracle.record(item.line, got: values(oracleRead), expected: expected)
      // The attack is fixed by the line's index, so every run measures the same thing.
      // Wrong live IDs attack filled fields and gaps alike. A live but unmentioned account
      // or card must not replace the default. Unknown IDs and garbage merchants stay invalid.
      // The blue card is the only live card, so attack its oracle-only case with a non-card ID.
      let attack = InputHints(
        accountId: index.isMultiple(of: 2) ? Self.id(4) : UUID(),
        paymentMethodId: item.card == "nil" || read.cardId != nil ? Self.id(5) : Self.id(3),
        categoryId: UUID(), merchant: ["", "   ", item.amount, "<garbage>"][index % 4],
        forWhomPersonId: item.forWhom == "nil" ? Self.id(1) : UUID())
      let hostileRead = InputHintMerge(read, line: item.line, hints: attack, vocabulary: hintBook)
        .parsed
      hostile.record(item.line, got: values(hostileRead), expected: expected)
      assertOnlyFillsMissingFields(hostileRead, original: read)
      if item.account == "nil", item.card == "nil" {
        #expect(hostileRead.paymentMethodId == nil)
        #expect(hostileRead.cardId == nil)
      }
      assertOnlyFillsMissingFields(oracleRead, original: read)

    }
    report.finish(
      "input",
      floors: [
        "account": 357,
        "amount": 357,
        "card": 357,
        "currency": 357,
        "day": 357,
        "destination": 357,
        "merchant": 357,
        "payingFor": 357,
        "type": 357,
        "unclearReturn": 357,
      ])
    for field in ["amount", "day", "currency", "type", "account", "card"] {
      #expect(hostile.correct[field, default: 0] == report.correct[field, default: 0])
    }
    for field in ["account", "card", "merchant", "category", "forWhom"] {
      #expect(oracle.correct[field, default: 0] >= report.correct[field, default: 0])
    }
    hostile.finish("input-hostile")
    oracle.finish(
      "input-oracle",
      floors: [
        "amount": 266, "day": 266, "currency": 266, "type": 266,
        "account": 266, "card": 266, "merchant": 266, "category": 266, "forWhom": 266,
      ])

  }

  private static let lines: [AccuracyLine] = [
    // Stem variants measure the ceiling of a hinter without inventing unmentioned names.
    .init(line: "coffee 125 сбером", amount: "125", account: "sber"),
    .init(line: "tea 150 blueish", amount: "150", account: "sber", card: "blue"),
    .init(line: "bakery 175 лунобулочки", amount: "175", merchant: "Moonbun"),
    .init(line: "lunch 200", amount: "200", category: "Food"),
    .init(line: "gift 225 Mashu", amount: "225", forWhom: "Masha"),
    .init(line: "подписка Туманзвук 2*175", amount: "350"),
    .init(line: "подписка Туманзвук 1 267,50", amount: "1267.5"),
    .init(line: "подписка Туманзвук 1.7к", amount: "1700"),
    .init(line: "подписка Туманзвук 471 позавчера", amount: "471", day: "2026-11-27"),
    .init(line: "подписка Туманзвук 472 в пятницу", amount: "472", day: "2026-11-27"),
    .init(line: "подписка Туманзвук 473 12.11", amount: "473", day: "2026-11-12"),
    .init(line: "подписка Туманзвук $17.25", amount: "17.25", currency: "USD"),
    .init(line: "подписка Туманзвук 18 €", amount: "18", currency: "EUR"),
    .init(line: "подписка Туманзвук 1725 тенге", amount: "1725", currency: "KZT"),
    .init(line: "подписка Туманзвук 479 для Маши", amount: "479", beneficiary: "Masha"),
    .init(line: "платёж Сплит 2*175", amount: "350"),
    .init(line: "платёж Сплит 1 267,50", amount: "1267.5"),
    .init(line: "платёж Сплит 1.7к", amount: "1700"),
    .init(line: "платёж Сплит 471 позавчера", amount: "471", day: "2026-11-27"),
    .init(line: "платёж Сплит 472 в пятницу", amount: "472", day: "2026-11-27"),
    .init(line: "платёж Сплит 473 12.11", amount: "473", day: "2026-11-12"),
    .init(line: "платёж Сплит $17.25", amount: "17.25", currency: "USD"),
    .init(line: "платёж Сплит 18 €", amount: "18", currency: "EUR"),
    .init(line: "платёж Сплит 1725 тенге", amount: "1725", currency: "KZT"),
    .init(line: "платёж Сплит 479 для Маши", amount: "479", beneficiary: "Masha"),
    .init(line: "платёж Долями 2*175", amount: "350"),
    .init(line: "платёж Долями 1 267,50", amount: "1267.5"),
    .init(line: "платёж Долями 1.7к", amount: "1700"),
    .init(line: "платёж Долями 471 позавчера", amount: "471", day: "2026-11-27"),
    .init(line: "платёж Долями 472 в пятницу", amount: "472", day: "2026-11-27"),
    .init(line: "платёж Долями 473 12.11", amount: "473", day: "2026-11-12"),
    .init(line: "платёж Долями $17.25", amount: "17.25", currency: "USD"),
    .init(line: "платёж Долями 18 €", amount: "18", currency: "EUR"),
    .init(line: "платёж Долями 1725 тенге", amount: "1725", currency: "KZT"),
    .init(line: "платёж Долями 479 для Маши", amount: "479", beneficiary: "Masha"),
    .init(line: "cloud petals 2*175", amount: "350"),
    .init(line: "cloud petals 1 267,50", amount: "1267.5"),
    .init(line: "cloud petals 1.7к", amount: "1700"),
    .init(line: "cloud petals 471 позавчера", amount: "471", day: "2026-11-27"),
    .init(line: "cloud petals 472 в пятницу", amount: "472", day: "2026-11-27"),
    .init(line: "cloud petals 473 12.11", amount: "473", day: "2026-11-12"),
    .init(line: "cloud petals $17.25", amount: "17.25", currency: "USD"),
    .init(line: "cloud petals 18 €", amount: "18", currency: "EUR"),
    .init(line: "cloud petals 1725 тенге", amount: "1725", currency: "KZT"),
    .init(line: "cloud petals 479 для Маши", amount: "479", beneficiary: "Masha"),
    .init(line: "вернули 681", amount: "681", kind: "refund", unclearReturn: true),
    .init(
      line: "перевёл с сберика на тинёк 682", amount: "682", kind: "transfer", account: "sber",
      destination: "tbank"),
    .init(line: "petal radio 683 day before yesterday", amount: "683", day: "2026-11-27"),
    .init(line: "petal radio 684 on Friday", amount: "684", day: "2026-11-27"),

    .init(line: "звёздный чай 2*150", amount: "300"),
    .init(line: "звёздный чай 1 250,50", amount: "1250.5"),
    .init(line: "звёздный чай 1.5к", amount: "1500"),
    .init(line: "звёздный чай 351 позавчера", amount: "351", day: "2026-11-27"),
    .init(line: "звёздный чай 352 в пятницу", amount: "352", day: "2026-11-27"),
    .init(line: "звёздный чай 353 12.11", amount: "353", day: "2026-11-12"),
    .init(line: "звёздный чай $12", amount: "12", currency: "USD"),
    .init(line: "звёздный чай 14 €", amount: "14", currency: "EUR"),
    .init(line: "звёздный чай 1540 тенге", amount: "1540", currency: "KZT"),
    .init(line: "звёздный чай 355 для Маши", amount: "355", beneficiary: "Masha"),
    .init(line: "звёздный чай 356 yesterday", amount: "356", day: "2026-11-28"),
    .init(line: "вернули 357 за звёздный чай", amount: "357", kind: "refund", unclearReturn: true),
    .init(line: "лунные булочки 2*150", amount: "300"),
    .init(line: "лунные булочки 1 250,50", amount: "1250.5"),
    .init(line: "лунные булочки 1.5к", amount: "1500"),
    .init(line: "лунные булочки 351 позавчера", amount: "351", day: "2026-11-27"),
    .init(line: "лунные булочки 352 в пятницу", amount: "352", day: "2026-11-27"),
    .init(line: "лунные булочки 353 12.11", amount: "353", day: "2026-11-12"),
    .init(line: "лунные булочки $12", amount: "12", currency: "USD"),
    .init(line: "лунные булочки 14 €", amount: "14", currency: "EUR"),
    .init(line: "лунные булочки 1540 тенге", amount: "1540", currency: "KZT"),
    .init(line: "лунные булочки 355 для Маши", amount: "355", beneficiary: "Masha"),
    .init(line: "лунные булочки 356 yesterday", amount: "356", day: "2026-11-28"),
    .init(
      line: "вернули 357 за лунные булочки", amount: "357", kind: "refund", unclearReturn: true),
    .init(line: "nebula tea 2*150", amount: "300"),
    .init(line: "nebula tea 1 250,50", amount: "1250.5"),
    .init(line: "nebula tea 1.5к", amount: "1500"),
    .init(line: "nebula tea 351 позавчера", amount: "351", day: "2026-11-27"),
    .init(line: "nebula tea 352 в пятницу", amount: "352", day: "2026-11-27"),
    .init(line: "nebula tea 353 12.11", amount: "353", day: "2026-11-12"),
    .init(line: "nebula tea $12", amount: "12", currency: "USD"),
    .init(line: "nebula tea 14 €", amount: "14", currency: "EUR"),
    .init(line: "nebula tea 1540 тенге", amount: "1540", currency: "KZT"),
    .init(line: "nebula tea 355 для Маши", amount: "355", beneficiary: "Masha"),
    .init(line: "nebula tea 356 yesterday", amount: "356", day: "2026-11-28"),
    .init(line: "вернули 357 за nebula tea", amount: "357", kind: "refund", unclearReturn: true),
    .init(line: "comet lunch 2*150", amount: "300"),
    .init(line: "comet lunch 1 250,50", amount: "1250.5"),
    .init(line: "comet lunch 1.5к", amount: "1500"),
    .init(line: "comet lunch 351 позавчера", amount: "351", day: "2026-11-27"),
    .init(line: "comet lunch 352 в пятницу", amount: "352", day: "2026-11-27"),
    .init(line: "comet lunch 353 12.11", amount: "353", day: "2026-11-12"),
    .init(line: "comet lunch $12", amount: "12", currency: "USD"),
    .init(line: "comet lunch 14 €", amount: "14", currency: "EUR"),
    .init(line: "comet lunch 1540 тенге", amount: "1540", currency: "KZT"),
    .init(line: "comet lunch 355 для Маши", amount: "355", beneficiary: "Masha"),
    .init(line: "comet lunch 356 yesterday", amount: "356", day: "2026-11-28"),
    .init(line: "вернули 357 за comet lunch", amount: "357", kind: "refund", unclearReturn: true),
    .init(
      line: "перевёл с сберика на тинёк 1800", amount: "1800", kind: "transfer", account: "sber",
      destination: "tbank"),
    .init(
      line: "перевёл с сберика на тинёк 1801", amount: "1801", kind: "transfer", account: "sber",
      destination: "tbank"),
    .init(
      line: "перевёл с сберика на тинёк 1802", amount: "1802", kind: "transfer", account: "sber",
      destination: "tbank"),
    .init(
      line: "перевёл с сберика на тинёк 1803", amount: "1803", kind: "transfer", account: "sber",
      destination: "tbank"),
    .init(line: "кофе с овсяным 237р", amount: "237"),
    .init(line: "кофе с овсяным 250 руб", amount: "250"),
    .init(line: "кофе с овсяным 263₽", amount: "263"),
    .init(line: "кофе с овсяным 1 523,40", amount: "1523.4"),
    .init(line: "кофе с овсяным 1.523,40", amount: "1523.4"),
    .init(line: "кофе с овсяным 350+120", amount: "470"),
    .init(line: "кофе с овсяным 2,7к", amount: "2700"),
    .init(line: "кофе с овсяным 328 вчера", amount: "328", day: "2026-11-28"),
    .init(line: "кофе с овсяным 341 позавчера", amount: "341", day: "2026-11-27"),
    .init(line: "кофе с овсяным 354 в пятницу", amount: "354", day: "2026-11-27"),
    .init(line: "кофе с овсяным 367 12.11", amount: "367", day: "2026-11-12"),
    .init(line: "кофе с овсяным 380 сберик", amount: "380", account: "sber"),
    .init(line: "кофе с овсяным 393 синяя", amount: "393", account: "sber", card: "blue"),
    .init(line: "кофе с овсяным 406 за Машу", amount: "406", payingFor: "forSomebody:Masha"),
    .init(line: "кофе с овсяным 419 пополам с Машей", amount: "419", payingFor: "half:Masha"),
    .init(
      line: "вернули 432 за кофе с овсяным", amount: "432",
      kind: "refund", unclearReturn: true),
    .init(line: "зарплата 445 за ночную смену", amount: "445", kind: "income"),
    .init(
      line: "перевёл с сберика на тинёк 458 кофе с овсяным", amount: "458",
      kind: "transfer",
      account: "sber",
      destination: "tbank"),
    .init(line: "кофе с овсяным $20", amount: "20", currency: "USD"),
    .init(line: "кофе с овсяным 20 евро", amount: "20", currency: "EUR"),
    .init(line: "кофе с овсяным 497 в Лунобулке", amount: "497", merchant: "Moonbun"),
    .init(line: "кофе с овсяным 510 со счёта Сбер", amount: "510", account: "sber"),
    .init(line: "кофе с овсяным (523+71)/2", amount: "297"),
    .init(line: "кофе с овсяным 536,75", amount: "536.75"),
    .init(line: "кофе с овсяным 549 сегодня", amount: "549"),
    .init(line: "кофе с овсяным 562 тинёк", amount: "562", account: "tbank"),
    .init(line: "таксос домой 575р", amount: "575"),
    .init(line: "таксос домой 588 руб", amount: "588"),
    .init(line: "таксос домой 601₽", amount: "601"),
    .init(line: "таксос домой 1 523,40", amount: "1523.4"),
    .init(line: "таксос домой 1.523,40", amount: "1523.4"),
    .init(line: "таксос домой 350+120", amount: "470"),
    .init(line: "таксос домой 2,7к", amount: "2700"),
    .init(line: "таксос домой 666 вчера", amount: "666", day: "2026-11-28"),
    .init(line: "таксос домой 679 позавчера", amount: "679", day: "2026-11-27"),
    .init(line: "таксос домой 692 в пятницу", amount: "692", day: "2026-11-27"),
    .init(line: "таксос домой 705 12.11", amount: "705", day: "2026-11-12"),
    .init(line: "таксос домой 718 сберик", amount: "718", account: "sber"),
    .init(line: "таксос домой 731 синяя", amount: "731", account: "sber", card: "blue"),
    .init(line: "таксос домой 744 за Машу", amount: "744", payingFor: "forSomebody:Masha"),
    .init(line: "таксос домой 757 пополам с Машей", amount: "757", payingFor: "half:Masha"),
    .init(line: "вернули 770 за таксос домой", amount: "770", kind: "refund", unclearReturn: true),
    .init(line: "зарплата 783 за ночную смену", amount: "783", kind: "income"),
    .init(
      line: "перевёл с сберика на тинёк 796 таксос домой", amount: "796",
      kind: "transfer",
      account: "sber",
      destination: "tbank"),
    .init(line: "таксос домой $20", amount: "20", currency: "USD"),
    .init(line: "таксос домой 20 евро", amount: "20", currency: "EUR"),
    .init(line: "таксос домой 835 в Лунобулке", amount: "835", merchant: "Moonbun"),
    .init(line: "таксос домой 848 со счёта Сбер", amount: "848", account: "sber"),
    .init(line: "таксос домой (861+71)/2", amount: "466"),
    .init(line: "таксос домой 874,75", amount: "874.75"),
    .init(line: "таксос домой 887 сегодня", amount: "887"),
    .init(line: "таксос домой 900 тинёк", amount: "900", account: "tbank"),
    .init(line: "перекус после смены 913р", amount: "913"),
    .init(line: "перекус после смены 926 руб", amount: "926"),
    .init(line: "перекус после смены 939₽", amount: "939"),
    .init(line: "перекус после смены 1 523,40", amount: "1523.4"),
    .init(line: "перекус после смены 1.523,40", amount: "1523.4"),
    .init(line: "перекус после смены 350+120", amount: "470"),
    .init(line: "перекус после смены 2,7к", amount: "2700"),
    .init(line: "перекус после смены 1004 вчера", amount: "1004", day: "2026-11-28"),
    .init(line: "перекус после смены 1017 позавчера", amount: "1017", day: "2026-11-27"),
    .init(line: "перекус после смены 1030 в пятницу", amount: "1030", day: "2026-11-27"),
    .init(line: "перекус после смены 1043 12.11", amount: "1043", day: "2026-11-12"),
    .init(line: "перекус после смены 1056 сберик", amount: "1056", account: "sber"),
    .init(line: "перекус после смены 1069 синяя", amount: "1069", account: "sber", card: "blue"),
    .init(line: "перекус после смены 1082 за Машу", amount: "1082", payingFor: "forSomebody:Masha"),
    .init(
      line: "перекус после смены 1095 пополам с Машей", amount: "1095",
      payingFor: "half:Masha"),
    .init(
      line: "вернули 1108 за перекус после смены", amount: "1108",
      kind: "refund", unclearReturn: true),
    .init(line: "зарплата 1121 за ночную смену", amount: "1121", kind: "income"),
    .init(
      line: "перевёл с сберика на тинёк 1134 перекус после смены", amount: "1134",
      kind: "transfer",
      account: "sber",
      destination: "tbank"),
    .init(line: "перекус после смены $20", amount: "20", currency: "USD"),
    .init(line: "перекус после смены 20 евро", amount: "20", currency: "EUR"),
    .init(line: "перекус после смены 1173 в Лунобулке", amount: "1173", merchant: "Moonbun"),
    .init(line: "перекус после смены 1186 со счёта Сбер", amount: "1186", account: "sber"),
    .init(line: "перекус после смены (1199+71)/2", amount: "635"),
    .init(line: "перекус после смены 1212,75", amount: "1212.75"),
    .init(line: "перекус после смены 1225 сегодня", amount: "1225"),
    .init(line: "перекус после смены 1238 тинёк", amount: "1238", account: "tbank"),
    .init(line: "корм для кота 1251р", amount: "1251"),
    .init(line: "корм для кота 1264 руб", amount: "1264"),
    .init(line: "корм для кота 1277₽", amount: "1277"),
    .init(line: "корм для кота 1 523,40", amount: "1523.4"),
    .init(line: "корм для кота 1.523,40", amount: "1523.4"),
    .init(line: "корм для кота 350+120", amount: "470"),
    .init(line: "корм для кота 2,7к", amount: "2700"),
    .init(line: "корм для кота 1342 вчера", amount: "1342", day: "2026-11-28"),
    .init(line: "корм для кота 1355 позавчера", amount: "1355", day: "2026-11-27"),
    .init(line: "корм для кота 1368 в пятницу", amount: "1368", day: "2026-11-27"),
    .init(line: "корм для кота 1381 12.11", amount: "1381", day: "2026-11-12"),
    .init(line: "корм для кота 1394 сберик", amount: "1394", account: "sber"),
    .init(line: "корм для кота 1407 синяя", amount: "1407", account: "sber", card: "blue"),
    .init(line: "корм для кота 1420 за Машу", amount: "1420", payingFor: "forSomebody:Masha"),
    .init(line: "корм для кота 1433 пополам с Машей", amount: "1433", payingFor: "half:Masha"),
    .init(
      line: "вернули 1446 за корм для кота", amount: "1446",
      kind: "refund", unclearReturn: true),
    .init(line: "зарплата 1459 за ночную смену", amount: "1459", kind: "income"),
    .init(
      line: "перевёл с сберика на тинёк 1472 корм для кота", amount: "1472",
      kind: "transfer",
      account: "sber",
      destination: "tbank"),
    .init(line: "корм для кота $20", amount: "20", currency: "USD"),
    .init(line: "корм для кота 20 евро", amount: "20", currency: "EUR"),
    .init(line: "корм для кота 1511 в Лунобулке", amount: "1511", merchant: "Moonbun"),
    .init(line: "корм для кота 1524 со счёта Сбер", amount: "1524", account: "sber"),
    .init(line: "корм для кота (1537+71)/2", amount: "804"),
    .init(line: "корм для кота 1550,75", amount: "1550.75"),
    .init(line: "корм для кота 1563 сегодня", amount: "1563"),
    .init(line: "корм для кота 1576 тинёк", amount: "1576", account: "tbank"),
    .init(line: "булочки к чаю 1589р", amount: "1589"),
    .init(line: "булочки к чаю 1602 руб", amount: "1602"),
    .init(line: "булочки к чаю 1615₽", amount: "1615"),
    .init(line: "булочки к чаю 1 523,40", amount: "1523.4"),
    .init(line: "булочки к чаю 1.523,40", amount: "1523.4"),
    .init(line: "булочки к чаю 350+120", amount: "470"),
    .init(line: "булочки к чаю 2,7к", amount: "2700"),
    .init(line: "булочки к чаю 1680 вчера", amount: "1680", day: "2026-11-28"),
    .init(line: "булочки к чаю 1693 позавчера", amount: "1693", day: "2026-11-27"),
    .init(line: "булочки к чаю 1706 в пятницу", amount: "1706", day: "2026-11-27"),
    .init(line: "булочки к чаю 1719 12.11", amount: "1719", day: "2026-11-12"),
    .init(line: "булочки к чаю 1732 сберик", amount: "1732", account: "sber"),
    .init(line: "булочки к чаю 1745 синяя", amount: "1745", account: "sber", card: "blue"),
    .init(line: "булочки к чаю 1758 за Машу", amount: "1758", payingFor: "forSomebody:Masha"),
    .init(line: "булочки к чаю 1771 пополам с Машей", amount: "1771", payingFor: "half:Masha"),
    .init(
      line: "вернули 1784 за булочки к чаю", amount: "1784",
      kind: "refund", unclearReturn: true),
    .init(line: "зарплата 1797 за ночную смену", amount: "1797", kind: "income"),
    .init(
      line: "перевёл с сберика на тинёк 1810 булочки к чаю", amount: "1810",
      kind: "transfer",
      account: "sber",
      destination: "tbank"),
    .init(line: "булочки к чаю $20", amount: "20", currency: "USD"),
    .init(line: "булочки к чаю 20 евро", amount: "20", currency: "EUR"),
    .init(line: "булочки к чаю 1849 в Лунобулке", amount: "1849", merchant: "Moonbun"),
    .init(line: "булочки к чаю 1862 со счёта Сбер", amount: "1862", account: "sber"),
    .init(line: "булочки к чаю (1875+71)/2", amount: "973"),
    .init(line: "булочки к чаю 1888,75", amount: "1888.75"),
    .init(line: "булочки к чаю 1901 сегодня", amount: "1901"),
    .init(line: "булочки к чаю 1914 тинёк", amount: "1914", account: "tbank"),
    .init(line: "ремонт зонта 1927р", amount: "1927"),
    .init(line: "ремонт зонта 1940 руб", amount: "1940"),
    .init(line: "ремонт зонта 1953₽", amount: "1953"),
    .init(line: "ремонт зонта 1 523,40", amount: "1523.4"),
    .init(line: "ремонт зонта 1.523,40", amount: "1523.4"),
    .init(line: "ремонт зонта 350+120", amount: "470"),
    .init(line: "ремонт зонта 2,7к", amount: "2700"),
    .init(line: "ремонт зонта 2018 вчера", amount: "2018", day: "2026-11-28"),
    .init(line: "ремонт зонта 2031 позавчера", amount: "2031", day: "2026-11-27"),
    .init(line: "ремонт зонта 2044 в пятницу", amount: "2044", day: "2026-11-27"),
    .init(line: "ремонт зонта 2057 12.11", amount: "2057", day: "2026-11-12"),
    .init(line: "ремонт зонта 2070 сберик", amount: "2070", account: "sber"),
    .init(line: "ремонт зонта 2083 синяя", amount: "2083", account: "sber", card: "blue"),
    .init(line: "ремонт зонта 2096 за Машу", amount: "2096", payingFor: "forSomebody:Masha"),
    .init(line: "ремонт зонта 2109 пополам с Машей", amount: "2109", payingFor: "half:Masha"),
    .init(
      line: "вернули 2122 за ремонт зонта", amount: "2122",
      kind: "refund", unclearReturn: true),
    .init(line: "зарплата 2135 за ночную смену", amount: "2135", kind: "income"),
    .init(
      line: "перевёл с сберика на тинёк 2148 ремонт зонта", amount: "2148",
      kind: "transfer",
      account: "sber",
      destination: "tbank"),
    .init(line: "ремонт зонта $20", amount: "20", currency: "USD"),
    .init(line: "ремонт зонта 20 евро", amount: "20", currency: "EUR"),
    .init(line: "ремонт зонта 2187 в Лунобулке", amount: "2187", merchant: "Moonbun"),
    .init(line: "ремонт зонта 2200 со счёта Сбер", amount: "2200", account: "sber"),
    .init(line: "ремонт зонта (2213+71)/2", amount: "1142"),
    .init(line: "ремонт зонта 2226,75", amount: "2226.75"),
    .init(line: "ремонт зонта 2239 сегодня", amount: "2239"),
    .init(line: "ремонт зонта 2252 тинёк", amount: "2252", account: "tbank"),
    .init(line: "проезд на работу 2265р", amount: "2265"),
    .init(line: "проезд на работу 2278 руб", amount: "2278"),
    .init(line: "проезд на работу 2291₽", amount: "2291"),
    .init(line: "проезд на работу 1 523,40", amount: "1523.4"),
    .init(line: "проезд на работу 1.523,40", amount: "1523.4"),
    .init(line: "проезд на работу 350+120", amount: "470"),
    .init(line: "проезд на работу 2,7к", amount: "2700"),
    .init(line: "проезд на работу 2356 вчера", amount: "2356", day: "2026-11-28"),
    .init(line: "проезд на работу 2369 позавчера", amount: "2369", day: "2026-11-27"),
    .init(line: "проезд на работу 2382 в пятницу", amount: "2382", day: "2026-11-27"),
    .init(line: "проезд на работу 2395 12.11", amount: "2395", day: "2026-11-12"),
    .init(line: "проезд на работу 2408 сберик", amount: "2408", account: "sber"),
    .init(line: "проезд на работу 2421 синяя", amount: "2421", account: "sber", card: "blue"),
    .init(line: "проезд на работу 2434 за Машу", amount: "2434", payingFor: "forSomebody:Masha"),
    .init(line: "проезд на работу 2447 пополам с Машей", amount: "2447", payingFor: "half:Masha"),
    .init(
      line: "вернули 2460 за проезд на работу", amount: "2460",
      kind: "refund", unclearReturn: true),
    .init(line: "зарплата 2473 за ночную смену", amount: "2473", kind: "income"),
    .init(
      line: "перевёл с сберика на тинёк 2486 проезд на работу", amount: "2486",
      kind: "transfer",
      account: "sber",
      destination: "tbank"),
    .init(line: "проезд на работу $20", amount: "20", currency: "USD"),
    .init(line: "проезд на работу 20 евро", amount: "20", currency: "EUR"),
    .init(line: "проезд на работу 2525 в Лунобулке", amount: "2525", merchant: "Moonbun"),
    .init(line: "проезд на работу 2538 со счёта Сбер", amount: "2538", account: "sber"),
    .init(line: "проезд на работу (2551+71)/2", amount: "1311"),
    .init(line: "проезд на работу 2564,75", amount: "2564.75"),
    .init(line: "проезд на работу 2577 сегодня", amount: "2577"),
    .init(line: "проезд на работу 2590 тинёк", amount: "2590", account: "tbank"),
    .init(line: "oat latte 237 RUB", amount: "237"),
    .init(line: "oat latte 250 rub", amount: "250"),
    .init(line: "oat latte 263₽", amount: "263"),
    .init(line: "oat latte 1 523,40", amount: "1523.4"),
    .init(line: "oat latte 1.523,40", amount: "1523.4"),
    .init(line: "oat latte 350+120", amount: "470"),
    .init(line: "oat latte 2.7k", amount: "2700"),
    .init(line: "oat latte 328 yesterday", amount: "328", day: "2026-11-28"),
    .init(line: "oat latte 341 day before yesterday", amount: "341", day: "2026-11-27"),
    .init(line: "oat latte 354 on Friday", amount: "354", day: "2026-11-27"),
    .init(line: "oat latte 367 12.11", amount: "367", day: "2026-11-12"),
    .init(line: "oat latte 380 sber", amount: "380", account: "sber"),
    .init(line: "oat latte 393 blue", amount: "393", account: "sber", card: "blue"),
    .init(line: "oat latte 406 paid for Masha", amount: "406", payingFor: "forSomebody:Masha"),
    .init(line: "oat latte 419 split with Masha", amount: "419", payingFor: "half:Masha"),
    .init(line: "refunded 432 for oat latte", amount: "432", kind: "refund", unclearReturn: true),
    .init(line: "salary 445 weekend shift", amount: "445", kind: "income"),
    .init(
      line: "transfer from sber to tbank 458 oat latte", amount: "458",
      kind: "transfer",
      account: "sber",
      destination: "tbank"),
    .init(line: "oat latte $20", amount: "20", currency: "USD"),
    .init(line: "oat latte 20 euro", amount: "20", currency: "EUR"),
    .init(line: "oat latte 497 at Moonbun", amount: "497", merchant: "Moonbun"),
    .init(line: "oat latte 510 from account sber", amount: "510", account: "sber"),
    .init(line: "oat latte (523+71)/2", amount: "297"),
    .init(line: "oat latte 536,75", amount: "536.75"),
    .init(line: "oat latte 549 today", amount: "549"),
    .init(line: "oat latte 562 tbank", amount: "562", account: "tbank"),
    .init(line: "cab home 575 RUB", amount: "575"),
    .init(line: "cab home 588 rub", amount: "588"),
    .init(line: "cab home 601₽", amount: "601"),
    .init(line: "cab home 1 523,40", amount: "1523.4"),
    .init(line: "cab home 1.523,40", amount: "1523.4"),
    .init(line: "cab home 350+120", amount: "470"),
    .init(line: "cab home 2.7k", amount: "2700"),
    .init(line: "cab home 666 yesterday", amount: "666", day: "2026-11-28"),
    .init(line: "cab home 679 day before yesterday", amount: "679", day: "2026-11-27"),
    .init(line: "cab home 692 on Friday", amount: "692", day: "2026-11-27"),
    .init(line: "cab home 705 12.11", amount: "705", day: "2026-11-12"),
    .init(line: "cab home 718 sber", amount: "718", account: "sber"),
    .init(line: "cab home 731 blue", amount: "731", account: "sber", card: "blue"),
    .init(line: "cab home 744 paid for Masha", amount: "744", payingFor: "forSomebody:Masha"),
    .init(line: "cab home 757 split with Masha", amount: "757", payingFor: "half:Masha"),
    .init(line: "refunded 770 for cab home", amount: "770", kind: "refund", unclearReturn: true),
    .init(line: "salary 783 weekend shift", amount: "783", kind: "income"),
    .init(
      line: "transfer from sber to tbank 796 cab home", amount: "796",
      kind: "transfer",
      account: "sber",
      destination: "tbank"),
    .init(line: "cab home $20", amount: "20", currency: "USD"),
    .init(line: "cab home 20 euro", amount: "20", currency: "EUR"),
    .init(line: "cab home 835 at Moonbun", amount: "835", merchant: "Moonbun"),
    .init(line: "cab home 848 from account sber", amount: "848", account: "sber"),
    .init(line: "cab home (861+71)/2", amount: "466"),
    .init(line: "cab home 874,75", amount: "874.75"),
    .init(line: "cab home 887 today", amount: "887"),
    .init(line: "cab home 900 tbank", amount: "900", account: "tbank"),
    .init(line: "late snack 913 RUB", amount: "913"),
    .init(line: "late snack 926 rub", amount: "926"),
    .init(line: "late snack 939₽", amount: "939"),
    .init(line: "late snack 1 523,40", amount: "1523.4"),
    .init(line: "late snack 1.523,40", amount: "1523.4"),
    .init(line: "late snack 350+120", amount: "470"),
    .init(line: "late snack 2.7k", amount: "2700"),
    .init(line: "late snack 1004 yesterday", amount: "1004", day: "2026-11-28"),
    .init(line: "late snack 1017 day before yesterday", amount: "1017", day: "2026-11-27"),
    .init(line: "late snack 1030 on Friday", amount: "1030", day: "2026-11-27"),
    .init(line: "late snack 1043 12.11", amount: "1043", day: "2026-11-12"),
    .init(line: "late snack 1056 sber", amount: "1056", account: "sber"),
    .init(line: "late snack 1069 blue", amount: "1069", account: "sber", card: "blue"),
    .init(line: "late snack 1082 paid for Masha", amount: "1082", payingFor: "forSomebody:Masha"),
    .init(
      line: "late snack 1095 split with Masha", amount: "1095",
      payingFor: "half:Masha"),
    .init(
      line: "refunded 1108 for late snack", amount: "1108",
      kind: "refund", unclearReturn: true),
    .init(line: "salary 1121 weekend shift", amount: "1121", kind: "income"),
    .init(
      line: "transfer from sber to tbank 1134 late snack", amount: "1134",
      kind: "transfer",
      account: "sber",
      destination: "tbank"),
    .init(line: "late snack $20", amount: "20", currency: "USD"),
    .init(line: "late snack 20 euro", amount: "20", currency: "EUR"),
    .init(line: "late snack 1173 at Moonbun", amount: "1173", merchant: "Moonbun"),
    .init(line: "late snack 1186 from account sber", amount: "1186", account: "sber"),
    .init(line: "late snack (1199+71)/2", amount: "635"),
    .init(line: "late snack 1212,75", amount: "1212.75"),
    .init(line: "late snack 1225 today", amount: "1225"),
    .init(line: "late snack 1238 tbank", amount: "1238", account: "tbank"),
    .init(line: "вернули 318 за Машу", amount: "318", kind: "refund", unclearReturn: true),
    .init(
      line: "dinner 642 split", amount: "642",
      ambiguous: "No people or split ratio specified."),
  ]
}
