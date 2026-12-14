import CoreKit
import Testing

@testable import CoreParse

@Suite("A bill paid by another person")
struct OtherPaidLineTests {
  @Test(arguments: [
    "ужин 6000 платил Петя поровну с Машей",
    "ужин 6000 платила Петя поровну с Машей",
    "dinner 6000 paid by Петя evenly with Маша",
  ])
  func payerAndCompanyAreReadSeparately(_ line: String) {
    let read = InputLineParser(vocabulary: PayingForLineTests.vocabulary, calendar: .utc)
      .parse(line, today: Fixture.today)
    #expect(read.billPayerId == PayingForLineTests.petya)
    #expect(read.payingFor?.personId == PayingForLineTests.masha)
    #expect(read.amount == 6000)
    #expect(read.note == "ужин" || read.note == "dinner")
  }

  @Test func anUnknownPayerStaysInTheNote() {
    let read = InputLineParser(vocabulary: PayingForLineTests.vocabulary, calendar: .utc)
      .parse("ужин 6000 платил Олег поровну с Машей", today: Fixture.today)
    #expect(read.billPayerId == nil)
    #expect(read.note.contains("Олег"))
  }
}
