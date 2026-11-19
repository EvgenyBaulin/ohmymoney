import CoreKit
import Foundation
import Testing

/// Source-relative fixtures deliberately remain outside the test bundle so recording is explicit.
enum VectorFile {
  static var root: URL {
    URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent()
      .deletingLastPathComponent().deletingLastPathComponent()
      .appendingPathComponent("Fixtures/vectors")
  }

  static func check(_ topic: String, cases: [[String: Any]]) throws {
    let payload: [String: Any] = ["cases": cases, "schemaVersion": 1]
    var actual = try JSONSerialization.data(
      withJSONObject: payload, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
    actual.append(10)
    let url = root.appendingPathComponent(topic + ".json")
    if ProcessInfo.processInfo.environment["OHMYMONEY_RECORD_VECTORS"] == "1" {
      try FileManager.default.createDirectory(
        at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
      try actual.write(to: url, options: .atomic)
      return
    }
    let expected = try Data(contentsOf: url)
    if let difference = difference(expected, actual) {
      Issue.record("\(topic): \(difference)")
    }
  }

  static func difference(_ expected: Data, _ actual: Data) -> String? {
    let left = Array(expected), right = Array(actual)
    let offset =
      zip(left, right).enumerated().first { $0.element.0 != $0.element.1 }?.offset
      ?? min(left.count, right.count)
    guard offset < max(left.count, right.count) else { return nil }
    let line = left.prefix(offset).filter { $0 == 10 }.count + 1
    let wanted = offset < left.count ? String(left[offset]) : "EOF"
    let got = offset < right.count ? String(right[offset]) : "EOF"
    return "first difference at byte \(offset) (line \(line)): expected \(wanted), got \(got)"
  }

  static func instant(_ date: Date) -> String {
    let formatter = ISO8601DateFormatter()
    formatter.timeZone = TimeZone(secondsFromGMT: 0)
    formatter.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
    return formatter.string(from: date)
  }

  static func money(_ value: AmountE4) -> String {
    NSDecimalNumber(decimal: value.decimal).stringValue
  }

  static func nullable(_ value: String?) -> Any { value.map { $0 as Any } ?? NSNull() }
}

@Suite("Vector comparison diagnostics")
struct VectorFileTests {
  @Test func firstDifference() {
    #expect(
      VectorFile.difference(Data("a\nb".utf8), Data("a\nc".utf8))
        == "first difference at byte 2 (line 2): expected 98, got 99")
    #expect(
      VectorFile.difference(Data(), Data([10]))
        == "first difference at byte 0 (line 1): expected EOF, got 10")
    #expect(VectorFile.difference(Data([10]), Data()) != nil)
    #expect(VectorFile.difference(Data([10]), Data([10])) == nil)
  }
}
