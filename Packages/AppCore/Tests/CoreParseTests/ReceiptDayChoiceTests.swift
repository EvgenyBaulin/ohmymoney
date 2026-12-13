import CoreKit
import Foundation
import Testing

@testable import CoreParse

/// A receipt the owner already wrote down by hand: before a new operation is made, the
/// operations of its day are listed and the owner ticks those that are this purchase.
@Suite("Чек: «Это уже записано» — операции дня")
struct ReceiptDayChoiceTests {
  static let calendar = ReceiptMatchTests.calendar
  /// 1 000.00 at 18:32 on 29 October 2026.
  static let receipt = ReceiptQRParser.parse("t=20261029T183200&s=1000.00&n=1")!

  static func candidate(
    _ id: String, day: Int, hour: Int = 12, rubles: Int64, kind: TransactionKind = .expense,
    currency: CurrencyCode = .rub, receipt: ReceiptNumbers? = nil
  ) -> ReceiptCandidate {
    ReceiptCandidate(
      id: Fixture.id(id), kind: kind,
      occurredAt: calendar.moment(DateOnly(year: 2026, month: 10, day: day), hour: hour, minute: 0),
      currency: currency, amountE4: AmountE4(raw: rubles * 10_000), receipt: receipt)
  }

  private func draft(_ candidates: [ReceiptCandidate]) -> ReceiptDraft? {
    if case .new(let draft) = ReceiptMatch.propose(
      Self.receipt, among: candidates, calendar: Self.calendar)
    {
      return draft
    }
    return nil
  }

  /// Paid 600 in cash and 400 by card, written as two; one more purchase in dollars; the receipt
  /// is 1 000: all three are offered, none is chosen.
  @Test func everyOperationOfTheDayOfTheReceiptsKindIsListed() throws {
    let candidates = [
      Self.candidate("01", day: 29, hour: 18, rubles: 600),
      Self.candidate("02", day: 29, hour: 17, rubles: 400),
      Self.candidate("03", day: 29, hour: 9, rubles: 1_000, currency: CurrencyCode("USD")),
      Self.candidate("04", day: 29, hour: 10, rubles: 5_000),  // larger than the receipt
      Self.candidate("05", day: 28, hour: 18, rubles: 300),  // another day
      Self.candidate("06", day: 29, hour: 18, rubles: 700, kind: .income),
    ]
    let draft = try #require(draft(candidates))
    #expect(
      draft.ofTheDay.map(\.id) == [
        Fixture.id("01"), Fixture.id("02"), Fixture.id("04"), Fixture.id("03"),
      ], "nearest to the receipt's moment first")
  }

  @Test func anOperationHoldingAReceiptIsNotListed() throws {
    let held = ReceiptNumbers(fiscalDrive: "9999000000000001", documentNumber: "7", fiscalSign: "1")
    let candidates = [
      Self.candidate("01", day: 29, rubles: 600, receipt: held),
      Self.candidate("02", day: 29, rubles: 400),
    ]
    #expect(try #require(draft(candidates)).ofTheDay.map(\.id) == [Fixture.id("02")])
  }

  @Test func theListIsShort() throws {
    let candidates = (0..<30).map {
      Self.candidate(
        String(format: "%02d", $0 + 10), day: 29, hour: $0 % 24, rubles: 10 + Int64($0))
    }
    #expect(try #require(draft(candidates)).ofTheDay.count == ReceiptMatch.ofTheDayLimit)
  }

  @Test func overflowingCoverHasAnUnknownSum() {
    var first = Self.candidate("01", day: 29, rubles: 1)
    var second = Self.candidate("02", day: 29, rubles: 1)
    first.amountE4 = AmountE4(raw: 5_000_000_000_000_000_000)
    second.amountE4 = first.amountE4
    let covered = ReceiptMatch.cover(Self.receipt, by: [first, second])
    #expect(covered.count == 2)
    #expect(covered.totalE4 == nil)
    #expect(covered.differenceE4 == nil)
    #expect(!covered.isExact)
  }

  @Test func whatTheTickedOperationsCoverIsSaidAgainstTheReceipt() {
    let cash = Self.candidate("01", day: 29, rubles: 600)
    let card = Self.candidate("02", day: 29, rubles: 400)
    let dollars = Self.candidate("03", day: 29, rubles: 10, currency: CurrencyCode("USD"))

    let both = ReceiptMatch.cover(Self.receipt, by: [cash, card])
    #expect(both.totalE4 == AmountE4(raw: 10_000_000))
    #expect(both.differenceE4 == 0)
    #expect(both.isExact)

    let one = ReceiptMatch.cover(Self.receipt, by: [cash])
    #expect(one.differenceE4 == -4_000_000)
    #expect(!one.isExact)

    let mixed = ReceiptMatch.cover(Self.receipt, by: [cash, dollars])
    #expect(mixed.totalE4 == nil, "sums of two currencies are not added")
    #expect(!mixed.isExact)
    #expect(mixed.count == 2)

    let none = ReceiptMatch.cover(Self.receipt, by: [])
    #expect(none.count == 0 && !none.isExact)
  }
}
