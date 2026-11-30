import CoreKit
import Foundation
import Testing

@testable import CoreParse

@Suite("Weekdays in the input line (0698)")
struct WeekdayLineTests {
  private let today = DateOnly(year: 2026, month: 9, day: 16)
  private let weekdays = [
    ("в понедельник", "в прошлый понедельник", "Monday", 14),
    ("во вторник", "в прошлый вторник", "Tuesday", 15),
    ("в среду", "в прошлую среду", "Wednesday", 16),
    ("в четверг", "в прошлый четверг", "Thursday", 10),
    ("в пятницу", "в прошлую пятницу", "Friday", 11),
    ("в субботу", "в прошлую субботу", "Saturday", 12),
    ("в воскресенье", "в прошлое воскресенье", "Sunday", 13),
  ]

  @Test func allWeekdaysArePastOrTodayAndLeaveTheNote() {
    for (ru, _, en, day) in weekdays {
      for phrase in [ru, "on \(en)", en] {
        for readingTime in [false, true] {
          let line = "coffee 354 \(phrase)"
          let result =
            readingTime
            ? Fixture.parser.read(line, today: today).parsed
            : Fixture.parser.parse(line, today: today)
          #expect(result.date == DateOnly(year: 2026, month: 9, day: day), "\(line)")
          #expect(result.amount == dec("354"))
          #expect(result.note == "coffee")
          #expect(result.unknownPlaceName == nil)
          #expect(result.tokens.contains { $0.role == .date && $0.text == phrase })
        }
      }
    }
  }

  @Test func lastMeansOneMoreWeekEarlierIncludingToday() {
    for (_, ru, en, day) in weekdays {
      let nearest = DateOnly(year: 2026, month: 9, day: day)
      for phrase in [ru, "last \(en)", "on last \(en)"] {
        let result = Fixture.parser.parse("coffee 354 \(phrase)", today: today)
        #expect(result.date == CalendarContext.utc.adding(days: -7, to: nearest))
        #expect(result.note == "coffee")
        #expect(result.unknownPlaceName == nil)
      }
    }
  }

  @Test func everyWeekdayMatchesToday() {
    for (ru, last, en, day) in weekdays {
      let same = DateOnly(year: 2026, month: 9, day: day)
      for phrase in [ru, "on \(en)", en] {
        #expect(Fixture.parser.parse("coffee 354 \(phrase)", today: same).date == same)
      }
      for phrase in [last, "last \(en)"] {
        #expect(
          Fixture.parser.parse("coffee 354 \(phrase)", today: same).date
            == CalendarContext.utc.adding(days: -7, to: same))
      }
    }
  }

  @Test func monthYearAndDaylightSavingBoundariesUseTheGivenCalendar() {
    let cases: [(DateOnly, String, DateOnly)] = [
      (.init(year: 2026, month: 10, day: 1), "в среду", .init(year: 2026, month: 9, day: 30)),
      (.init(year: 2026, month: 1, day: 1), "on Friday", .init(year: 2025, month: 12, day: 26)),
      (.init(year: 2026, month: 1, day: 1), "last Friday", .init(year: 2025, month: 12, day: 19)),
      (.init(year: 2026, month: 11, day: 2), "on Sunday", .init(year: 2026, month: 11, day: 1)),
      (.init(year: 2026, month: 3, day: 9), "last Sunday", .init(year: 2026, month: 3, day: 1)),
    ]
    for zone in ["UTC", "Europe/Moscow", "America/Los_Angeles", "Pacific/Kiritimati"] {
      let calendar = CalendarContext(timeZone: TimeZone(identifier: zone)!)
      let parser = InputLineParser(vocabulary: .init(), calendar: calendar)
      for (today, phrase, expected) in cases {
        let result = parser.parse("coffee 354 \(phrase)", today: today)
        #expect(result.date == expected, "\(zone): \(phrase)")
        #expect(result.note == "coffee")
      }
    }
  }

  @Test func longerKnownNamesKeepTheirWeekday() {
    let id = Fixture.id("81")
    let parser = InputLineParser(
      vocabulary: .init(places: [.init(id: id, name: "Friday Coffee")]), calendar: .utc)
    let result = parser.parse("354 at Friday Coffee", today: today)
    #expect(result.placeId == id)
    #expect(result.date == nil)
    #expect(result.note.isEmpty)
  }
}
