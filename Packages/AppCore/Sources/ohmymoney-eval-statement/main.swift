import CoreCSV
import CoreKit
import Foundation

// Deliberately never interpolate an error, path, header hint or operation into output.
// This executable is used on private bank exports; only aggregate metrics may leave it.
func textLines(_ text: String) -> [String] {
  var lines = text.replacingOccurrences(of: "\r\n", with: "\n")
    .replacingOccurrences(of: "\r", with: "\n").components(separatedBy: "\n")
  if lines.last == "" { lines.removeLast() }
  return lines
}

func read(_ path: String) throws -> (outcome: StatementOutcome, lines: Int) {
  let url = URL(fileURLWithPath: path)
  let data = try Data(contentsOf: url)
  if ["csv", "xlsx"].contains(url.pathExtension.lowercased()) {
    // Like the application, try a workbook before falling back to delimited text.
    if let zip = try? ZipEntries([UInt8](data)),
      let rows = try? XLSXReader.firstSheet(zip)
    {
      return (StatementImporter.parseTable(rows), rows.count)
    }
    let lines = textLines(StatementTextDecoder.decode(data).text)
    return (StatementImporter.parseCSV(data), lines.count)
  }
  let lines = textLines(StatementTextDecoder.decode(data).text)
  return (StatementImporter.parsePDFText(lines), lines.count)
}

func report(_ reading: (outcome: StatementOutcome, lines: Int), prefix: String = "") {
  let parsed: StatementParseResult?
  let profile: String
  switch reading.outcome {
  case .parsed(let result): parsed = result; profile = result.profileID
  case .unknownFormat: parsed = nil; profile = "unknown"
  case .unreadable: parsed = nil; profile = "unreadable"
  }
  func metric(_ key: String, _ value: String) { print("\(prefix)\(key): \(value)") }
  let operations = parsed?.operations ?? []
  let incoming = operations.filter { !$0.amount.isNegative }
  let outgoing = operations.filter { $0.amount.isNegative }
  metric("profile", profile)
  metric("lines_read", String(reading.lines))
  metric("operations_parsed", String(operations.count))
  metric("pending", String(operations.filter { $0.status == .pending }.count))
  metric("skipped_lines", String(parsed?.unparsed.count ?? 0))
  let skipped = Dictionary(grouping: parsed?.unparsed ?? [], by: \.reason)
  for reason in skipped.keys.sorted(by: { $0.rawValue < $1.rawValue }) {
    metric("skipped.\(reason.rawValue)", String(skipped[reason]?.count ?? 0))
  }
  metric("incoming", String(incoming.count))
  metric("outgoing", String(outgoing.count))
  metric(
    "incoming_total",
    CSVValue.string(amount: AmountE4.sum(incoming.map { $0.accountAmount ?? $0.amount })))
  metric(
    "outgoing_total",
    CSVValue.string(
      amount: AmountE4.sum(outgoing.map { ($0.accountAmount ?? $0.amount).magnitude })))
  if let check = parsed?.checks.first(where: { $0.kind == .footerTotals }) {
    metric("control_sum", check.passed ? "passed" : "failed")
  }
}

struct TwinKey: Hashable {
  var minute: Int
  var amount: AmountE4

  init?(_ operation: ImportedOperation) {
    guard let minute = operation.moment.absoluteMinutes else { return nil }
    self.minute = minute
    self.amount = operation.amount
  }
}

let arguments = Array(CommandLine.arguments.dropFirst())
guard arguments.count == 1 || (arguments.count == 3 && arguments[1] == "--compare") else {
  FileHandle.standardError.write(
    Data("usage: ohmymoney-eval-statement <file> [--compare <other file>]\n".utf8))
  exit(2)
}
do {
  let first = try read(arguments[0])
  let second = arguments.count == 3 ? try read(arguments[2]) : nil
  report(first)
  if let second {
    report(second, prefix: "compare.")
    if case .parsed(let lhs) = first.outcome, case .parsed(let rhs) = second.outcome {
      var available: [TwinKey: [ImportedOperation]] = [:]
      for operation in rhs.operations {
        if let key = TwinKey(operation) { available[key, default: []].append(operation) }
      }
      var twins = 0
      var same = (description: 0, kind: 0, status: 0, postedOn: 0, document: 0, card: 0)
      for operation in lhs.operations {
        guard let key = TwinKey(operation), var candidates = available[key], !candidates.isEmpty
        else { continue }
        // Prefer the twin with the same description, so equal amounts in one minute pair up.
        let index =
          candidates.firstIndex { $0.description == operation.description } ?? 0
        let twin = candidates.remove(at: index)
        available[key] = candidates
        twins += 1
        if twin.description == operation.description { same.description += 1 }
        if twin.kind == operation.kind { same.kind += 1 }
        if twin.status == operation.status { same.status += 1 }
        if twin.postedOn == operation.postedOn { same.postedOn += 1 }
        if twin.documentID == operation.documentID { same.document += 1 }
        if twin.cardTail == operation.cardTail { same.card += 1 }
      }
      print("twins: \(twins)")
      print("without_twin: \(lhs.operations.count - twins)")
      print("twins.same_description: \(same.description)")
      print("twins.same_kind: \(same.kind)")
      print("twins.same_status: \(same.status)")
      print("twins.same_posted_on: \(same.postedOn)")
      print("twins.same_document: \(same.document)")
      print("twins.same_card: \(same.card)")
    }
  }
} catch {
  FileHandle.standardError.write(Data("could not read statement\n".utf8))
  exit(1)
}
