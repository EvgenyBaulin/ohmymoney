import CoreAnalytics
import CoreKit
import CorePlanning
import Foundation

// Output can be pasted into a journal: only percentages, counts and fixed method tokens.
// Errors deliberately omit paths and CSV contents, which may contain private information.
guard CommandLine.arguments.count == 2 else {
  FileHandle.standardError.write(Data("usage: ohmymoney-eval-forecast <CSV export folder>\n".utf8))
  exit(2)
}

do {
  let folder = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
  var files: [String: Data] = [:]
  for table in ForecastExportReader.requiredTables {
    files[table.fileName] = try Data(contentsOf: folder.appendingPathComponent(table.fileName))
  }
  for table in ForecastExportReader.optionalTables {
    let url = folder.appendingPathComponent(table.fileName)
    if FileManager.default.fileExists(atPath: url.path) {
      files[table.fileName] = try Data(contentsOf: url)
    }
  }
  let calendar = CalendarContext.system
  let export = try ForecastExportReader(files: files, calendar: calendar)
  let now = calendar.day(of: Date())
  // An old export has no observations after its last live day. Nor can operations entered
  // for the future make an unfinished month look complete.
  let last = export.ledger.rows.map(\.day).filter { $0 <= now }.max() ?? now
  let report = export.report(today: last)
  print("operations=\(export.ledger.dataset.entries.filter { !$0.transaction.isDeleted }.count)")
  print(report.text)
} catch {
  FileHandle.standardError.write(Data("could not evaluate the CSV export\n".utf8))
  exit(1)
}
