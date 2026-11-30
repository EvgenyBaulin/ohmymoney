import CoreKit
import Foundation
import Testing

@testable import CoreParse

@Suite("Return verbs in the input line (0699)")
struct ReturnVerbLineTests {
  private let parser = InputLineParser(
    vocabulary: .init(people: [
      .init(id: Fixture.anya, name: "Аня", aliases: ["Anya"]),
      .init(id: Fixture.masha, name: "Маша", aliases: ["Masha"]),
      .init(id: Fixture.john, name: "Петя", aliases: ["Petya"]),
    ]), calendar: .utc)

  @Test func namedReturnsAreMoneyBackNeverIncome() {
    for line in [
      "Маша вернула 432 за кофе", "вернула Маша 432 за кофе",
      "Masha paid back 432 for кофе", "paid back Masha 432 for кофе",
      "Masha refunded 432 for кофе",
    ] {
      let result = parser.parse(line, today: Fixture.today)
      #expect(result.kind == .reimbursement, "\(line)")
      #expect(result.personId == Fixture.masha)
      #expect(result.amount == dec("432"))
      #expect(result.note == "кофе")
      #expect(!result.unclearReturn)
      #expect(result.isSaveable)
    }
    let petya = parser.parse("вернул Петя 500 за такси", today: Fixture.today)
    #expect(petya.kind == .reimbursement)
    #expect(petya.personId == Fixture.john)
    #expect(petya.note == "такси")
  }

  @Test func markedSendersClarifyReturnsAsMoneyBack() {
    for (line, note) in [
      ("вернули 432 от Ани", ""),
      ("Аня вернула 432", ""),
      ("got 432 back from Anya", ""),
      ("вернули 432 от Ани за кофе", "кофе"),
      ("refunded 432 from Anya for coffee", "coffee"),
      ("paid back 432 from Anya for coffee", "coffee"),
      ("got 432 back from Anya for coffee", "coffee"),
    ] {
      for readingTime in [false, true] {
        let result =
          readingTime
          ? parser.read(line, today: Fixture.today).parsed
          : parser.parse(line, today: Fixture.today)
        #expect(result.kind == .reimbursement, "\(line)")
        #expect(result.personId == Fixture.anya, "\(line)")
        #expect(result.unknownPersonName == nil)
        #expect(!result.unclearReturn)
        #expect(result.amount == dec("432"))
        #expect(result.note == note, "\(line)")
        #expect(result.isSaveable)
      }
    }
  }

  @Test func unknownMarkedSendersKeepTheMarkerForPersonCreation() {
    for (line, name, phrase) in [
      ("вернули 432 от Бориса за кофе", "Бориса", "от Бориса"),
      ("got 432 back from Boris for кофе", "Boris", "from Boris"),
    ] {
      let result = parser.parse(line, today: Fixture.today)
      #expect(result.kind == .reimbursement)
      #expect(result.personId == nil)
      #expect(result.unknownPersonName == name)
      #expect(result.unknownPersonPhrase == phrase)
      #expect(result.tokens.contains { $0.role == .person && $0.text == phrase })
      #expect(!result.unclearReturn)
      #expect(result.amount == dec("432"))
      #expect(result.note == "кофе")
    }
  }

  @Test func descriptiveSubjectsKeepTheirNarrative() {
    let line = "друг вернул 500 за кино"
    let result = parser.parse(line, today: Fixture.today)
    #expect(result.forWhom == nil)
    #expect(result.personId == nil)
    #expect(result.unknownPersonName == nil)
    #expect(result.amount == dec("500"))
    #expect(result.note == "друг вернул за кино")
  }

  @Test func fromAccountNamesNoSender() {
    let result = Fixture.parse("refunded 432 for coffee from account Cash")
    #expect(result.kind == .refund)
    #expect(result.unclearReturn)
    #expect(result.personId == nil)
    #expect(result.unknownPersonName == nil)
    #expect(result.paymentMethodId == Fixture.cash)
    #expect(result.withoutCard)
    #expect(result.note == "coffee")
  }

  @Test func gotWithoutBackIsNotAReturn() {
    let result = parser.parse("got coffee 432", today: Fixture.today)
    #expect(result.kind == .expense)
    #expect(!result.unclearReturn)
    #expect(result.note == "got coffee")
  }

  @Test func unknownNamedSendersUseTheExistingPersonCreationPath() {
    for line in ["вернул Борис 500 за такси", "Boris paid back 500 for такси"] {
      let result = parser.parse(line, today: Fixture.today)
      #expect(result.kind == .reimbursement)
      #expect(result.unknownPersonName != nil)
      #expect(result.unknownPersonPhrase == result.unknownPersonName)
      #expect(!result.unclearReturn)
      #expect(result.note == "такси")
    }
  }

  @Test func unnamedReturnsSaveAsRefundsAndAskAfterwards() {
    for line in [
      "вернули 432 за кофе", "refunded 432 for кофе", "paid back 432 for кофе",
      "got 432 back for кофе",
    ] {
      for readingTime in [false, true] {
        let result =
          readingTime
          ? parser.read(line, today: Fixture.today).parsed
          : parser.parse(line, today: Fixture.today)
        #expect(result.kind == .refund, "\(line)")
        #expect(result.unclearReturn)
        #expect(result.amount == dec("432"))
        #expect(result.personId == nil)
        #expect(result.unknownPersonName == nil)
        #expect(result.note == "кофе")
        #expect(result.isSaveable)
      }
    }
  }

  @Test func whatWasPaidForIsNotASender() {
    let result = parser.parse("вернули 318 за Машу", today: Fixture.today)
    #expect(result.kind == .refund)
    #expect(result.unclearReturn)
    #expect(result.personId == nil)
    #expect(result.note == "Машу")
  }

  @Test func explicitRefundAndDebtPhrasesKeepTheirMeaning() {
    for line in ["возврат 432 кофе", "refund 432 coffee", "вернул покупку 432 кофе"] {
      let result = parser.parse(line, today: Fixture.today)
      #expect(result.kind == .refund)
      #expect(!result.unclearReturn)
    }
    #expect(parser.parse("вернули долг 432", today: Fixture.today).kind == .reimbursement)
  }
}
