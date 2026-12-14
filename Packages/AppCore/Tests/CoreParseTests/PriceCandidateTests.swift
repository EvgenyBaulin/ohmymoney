import CoreKit
import Foundation
import Testing

@testable import CoreParse

@Suite("Price candidates in synthetic entry lines")
struct PriceCandidateTests {
  @Test func aCurrencyOutranksOtherNumbers() {
    let parser = InputLineParser(vocabulary: .empty, calendar: .utc)
    let today = DateOnly(year: 2026, month: 11, day: 29)
    for line in [
      "coffee 275 USD later 450", "coffee $275 later 450", "coffee USD 275 later 450",
      "coffee 125 $275", "coffee 275$ 450",
    ] {
      let read = parser.parse(line, today: today)
      #expect(read.amount == Decimal(275), "\(line)")
      #expect(read.currency?.code == "USD")
    }
  }

  @Test func distractorsDoNotCreateIncomeOrTurnThePriceIntoADate() {
    let parser = InputLineParser(vocabulary: .empty, calendar: .utc)
    let today = DateOnly(year: 2026, month: 11, day: 29)
    let phone = parser.parse("+7 900 123 4567 coffee 275", today: today)
    #expect(phone.kind == .expense)
    #expect(phone.amount == Decimal(275))
    let decimal = parser.parse("coffee 12.09 phone 5550182", today: today)
    #expect(decimal.amount == Decimal(1209) / 100)
    #expect(decimal.date == nil)
    let written = parser.parse("phone 5550182 coffee two hundred", today: today)
    #expect(written.amount == Decimal(200))
  }

  @Test func aPhoneBoughtIsAPurchaseNotAPhoneNumber() {
    let parser = InputLineParser(vocabulary: .empty, calendar: .utc)
    let today = DateOnly(year: 2026, month: 11, day: 29)
    for (line, amount) in [
      ("телефон 30000", 30_000), ("phone 899", 899), ("телефон 60000 black", 60_000),
      ("такси 450 телефон 9161234567", 450),
    ] {
      #expect(parser.parse(line, today: today).amount == Decimal(amount), "\(line)")
    }
  }

  @Test func multiplicationIsNotACardTail() {
    let parser = InputLineParser(vocabulary: .empty, calendar: .utc)
    for line in ["coffee 100 * 2", "coffee 100 *2"] {
      #expect(
        parser.parse(line, today: .init(year: 2026, month: 11, day: 29)).amount == Decimal(200))
    }
  }

  @Test func aFutureReturnNamesTheKnownSender() {
    let person = UUID(uuidString: "00000000-0000-0000-0000-000000000001")!
    let parser = InputLineParser(
      vocabulary: .init(people: [.init(id: person, name: "Маша", aliases: ["Masha"])]),
      calendar: .utc)
    for line in ["Masha вернёт 275", "Маша вернёт 275 за кофе", "вернёт Маша 275 за чай"] {
      let read = parser.parse(line, today: .init(year: 2026, month: 11, day: 29))
      #expect(read.amount == Decimal(275))
      #expect(read.kind == .reimbursement)
      #expect(read.personId == person)
      #expect(!read.unclearReturn)
    }
  }
}
