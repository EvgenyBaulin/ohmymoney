import CoreKit
import Testing

@testable import CoreParse

struct YearTypoLineTests {
  @Test func anExplicitFutureYearSurvivesParsingForTheDateReview() {
    let today = DateOnly(year: 2026, month: 11, day: 15)
    let parsed = InputLineParser(vocabulary: .empty, calendar: .utc)
      .parse("+120000 salary 15.11.2027", today: today)
    #expect(parsed.date == DateOnly(year: 2027, month: 11, day: 15))
    #expect(parsed.amount == 120000)
    #expect(parsed.kind == .income)
  }
}
