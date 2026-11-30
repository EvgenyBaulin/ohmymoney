import Foundation
import Testing

// Floors at call sites are the measured phase 1 counts, including unsupported template shapes.
// Floors are fixed data, never calculated from the current parser's answers.
struct AccuracyMeasurement {
  var totals: [String: Int] = [:]
  var correct: [String: Int] = [:]
  var misses: [String] = []
  var count = 0
  var excluded = 0

  mutating func record(_ line: String, got: [String: String], expected: [String: String]) {
    count += 1
    for field in expected.keys.sorted() {
      totals[field, default: 0] += 1
      if got[field] == expected[field] {
        correct[field, default: 0] += 1
      } else {
        misses.append(
          "\(line) → got \(field)=\(got[field] ?? "nil") "
            + "expected \(expected[field]!)")
      }
    }
  }

  func finish(_ name: String, floors: [String: Int] = [:]) {
    var lines = ["ACCURACY \(name): count=\(count), ambiguous=\(excluded)"]
    for field in totals.keys.sorted() {
      let hits = correct[field, default: 0]
      let total = totals[field]!
      let percent = Decimal(hits) * 100 / Decimal(total)
      lines.append("\(field): \(hits)/\(total) (\(percent)%) floor=\(floors[field, default: 0])")
      lines.append("BASELINE \(name).\(field)=\(hits)")
      #expect(hits >= floors[field, default: 0], "\(name).\(field) regressed")
    }
    lines += misses
    print(lines.joined(separator: "\n"))
  }
}
