import AppCore
import CoreCSV
import CoreKit
import Foundation
import GRDB
import Testing

@testable import AppDatabase

// Synthetic data only.

/// Schema 36 (`0036_challenges_and_import_status_changes`) gives the challenges a table of their
/// own — moved there from the one setting they were kept in, without a loss — and remembers the
/// statuses of the bank an import changed (`ImportStatusChangesTests`). A database of the previous
/// schema keeps every other value; the challenges travel to the other device, go last into the
/// CSV, lose their words in the anonymized copy and their days outside the span in a copy of a
/// period.
///
/// The previous schema is whatever comes before this file, so the test reads the same whether or
/// not another migration lands after it.
@Suite("Schema 36: challenges in a table of their own")
struct Migration0036Tests {
  static let name = "0036_challenges_and_import_status_changes"

  private static var older: FilteredSchemaSource {
    let before = TestSupport.migrationNames.filter { $0 < name }
    return FilteredSchemaSource(upTo: before.last ?? "")
  }

  private static func temporaryURL() -> URL {
    FileManager.default.temporaryDirectory
      .appendingPathComponent("migration-0036-\(UUID().uuidString).sqlite")
  }

  private static func remove(_ url: URL) {
    for suffix in ["", "-wal", "-shm"] {
      try? FileManager.default.removeItem(atPath: url.path + suffix)
    }
  }

  static let cafes = UUID(uuidString: "36363636-0000-4000-8000-000000000001")!
  static let music = UUID(uuidString: "36363636-0000-4000-8000-000000000002")!

  /// Two challenges as the app of schema 35 kept them: a limit with its lists and a baseline, and
  /// one given up — written by the same encoder the app used.
  static var book: ChallengeBook {
    var stopped = Challenge(
      id: UUID(uuidString: "36363636-0000-4000-8000-0000000000B2")!, title: "Без доставки",
      kind: .avoid, start: DateOnly(year: 2026, month: 10, day: 1),
      end: DateOnly(year: 2026, month: 10, day: 7), keywords: ["доставка", "курьер/такси"],
      stoppedOn: DateOnly(year: 2026, month: 10, day: 3))
    stopped.kindText = "avoid"
    return ChallengeBook(items: [
      Challenge(
        id: UUID(uuidString: "36363636-0000-4000-8000-0000000000B1")!, title: "Кафе, \"не больше\"",
        kind: .cap, start: DateOnly(year: 2026, month: 11, day: 1),
        end: DateOnly(year: 2026, month: 11, day: 30), categoryIds: [cafes],
        limit: AmountE4(whole: 5_000), baseline: AmountE4(raw: 82_005_000),
        knownSubscriptionIds: [music], createdOn: DateOnly(year: 2026, month: 10, day: 30)),
      stopped,
    ])
  }

  private static func oldDatabase(
    challenges text: String?, recording: Bool = false, at url: URL
  ) throws -> [String: TableContents] {
    let old = try DatabaseStack(url: url, schema: Self.older)
    defer { try? old.close() }
    try old.writer.write { db in
      try db.execute(
        sql: "INSERT INTO settings (key, value) VALUES ('app.currency', 'RUB')")
      if let text {
        try db.execute(
          sql: "INSERT INTO settings (key, value) VALUES (?, ?)",
          arguments: [ChallengeBook.storageKey, text])
      }
      if recording {
        try db.execute(
          sql: "INSERT OR REPLACE INTO sync_meta (key, value) VALUES ('recording', '1')")
      }
    }
    return try old.writer.read { db in try TestSupport.contents(db) }
  }

  // MARK: - The schema

  @Test func aNewDatabaseHasBothTablesTheirTriggersAndNoChallenges() throws {
    let stack = try TestSupport.makeStack()
    #expect(try stack.appliedMigrations().contains(Self.name))
    try stack.writer.read { (db: Database) throws in
      let columns = try db.columns(in: "challenges").map(\.name)
      #expect(
        columns == [
          "id", "title", "kind", "start_on", "end_on", "category_ids", "keywords", "limit_e4",
          "baseline_e4", "known_subscription_ids", "stopped_on", "created_on", "sort",
        ])
      #expect(
        try db.columns(in: "import_status_changes").map(\.name) == [
          "id", "import_batch_id", "transaction_id", "status_before", "posted_on_before",
          "status_after", "posted_on_after", "changed_at", "undone_at",
        ])
      let sql =
        try String.fetchOne(
          db, sql: "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'challenges'")
        ?? ""
      #expect(!sql.contains("CHECK"), "a kind a newer build writes is kept")
      let triggers = try String.fetchAll(
        db,
        sql: """
          SELECT name FROM sqlite_master WHERE type = 'trigger'
            AND (tbl_name = 'challenges' OR tbl_name = 'import_status_changes') ORDER BY name
          """)
      #expect(
        triggers == [
          "sync_challenges_delete", "sync_challenges_insert", "sync_challenges_update",
          "sync_import_status_changes_delete", "sync_import_status_changes_insert",
          "sync_import_status_changes_update",
        ])
      #expect(try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM challenges") == 0)
    }
    #expect(SyncTables.followed["challenges"] == "id")
    #expect(SyncTables.followed["import_status_changes"] == "id")
    #expect(try ChallengeRepository(stack: stack).book().items.isEmpty)
  }

  // MARK: - The move out of the setting

  @Test func theChallengesOfTheSettingBecomeRowsAndEveryOtherValueStays() throws {
    let url = Self.temporaryURL()
    defer { Self.remove(url) }
    let before = try Self.oldDatabase(challenges: Self.book.storedText, at: url)
    #expect(
      try DatabaseStack.pendingMigrations(fileAt: url, schema: TestSupport.schemaSource)
        == TestSupport.migrationNames.filter { $0 >= Self.name })
    let stack = try DatabaseStack(url: url, schema: TestSupport.schemaSource)
    defer { try? stack.close() }
    #expect(try ChallengeRepository(stack: stack).book() == Self.book)
    try stack.writer.read { (db: Database) throws in
      let after = try TestSupport.contents(db, columns: before.mapValues(\.columns))
      for (table, old) in before where table != "settings" {
        #expect(after[table] == old, "\(table): every old value is the same byte for byte")
      }
      let keys = try String.fetchAll(db, sql: "SELECT key FROM settings ORDER BY key")
      #expect(keys.contains("app.currency"))
      #expect(!keys.contains(ChallengeBook.storageKey), "the setting went once every row was made")
      #expect(
        try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM sync_outbox") == 0,
        "a device that does not exchange writes nothing to send")
    }
    #expect(try DatabaseCheck.run(stack.writer).isHealthy)
  }

  @Test func aDeviceThatExchangesSendsTheMovedChallenges() throws {
    let url = Self.temporaryURL()
    defer { Self.remove(url) }
    _ = try Self.oldDatabase(challenges: Self.book.storedText, recording: true, at: url)
    let stack = try DatabaseStack(url: url, schema: TestSupport.schemaSource)
    defer { try? stack.close() }
    let queued = try stack.writer.read { db in
      try String.fetchAll(
        db, sql: "SELECT row_key FROM sync_outbox WHERE table_name = 'challenges' ORDER BY seq")
    }
    #expect(queued == Self.book.items.map(\.id.uuidString))
  }

  @Test(arguments: [
    "{oops",
    "{\"id\": \"not a list\"}",
    // One element the app could not read: it showed no challenges, so none appear.
    "[{\"id\": \"36363636-0000-4000-8000-0000000000B9\", \"title\": \"No days\"}]",
  ])
  func aTextTheAppCouldNotReadStaysInTheSettingAndMakesNoRow(_ text: String) throws {
    let url = Self.temporaryURL()
    defer { Self.remove(url) }
    _ = try Self.oldDatabase(challenges: text, at: url)
    let stack = try DatabaseStack(url: url, schema: TestSupport.schemaSource)
    defer { try? stack.close() }
    try stack.writer.read { (db: Database) throws in
      #expect(try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM challenges") == 0)
      #expect(
        try String.fetchOne(
          db, sql: "SELECT value FROM settings WHERE key = ?",
          arguments: [ChallengeBook.storageKey]) == text)
    }
    #expect(try ChallengeRepository(stack: stack).book().items.isEmpty)
  }

  @Test func anEmptyListLeavesNoSettingAndNoRow() throws {
    let url = Self.temporaryURL()
    defer { Self.remove(url) }
    _ = try Self.oldDatabase(challenges: "[]", at: url)
    let stack = try DatabaseStack(url: url, schema: TestSupport.schemaSource)
    defer { try? stack.close() }
    try stack.writer.read { (db: Database) throws in
      #expect(try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM challenges") == 0)
      #expect(
        try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM settings WHERE key = 'challenges.items'")
          == 0)
    }
  }

  /// The list the app showed could hold one id twice (a damaged or hand-edited text): both were
  /// on the screen, so both become rows. The first keeps the id; the next takes one made from it
  /// and its place — the same on every device that moves the same text — and the setting goes
  /// only once every element is a row.
  @Test func anIdMetTwiceLosesNoChallenge() throws {
    let url = Self.temporaryURL()
    defer { Self.remove(url) }
    var twin = Self.book.items[1]
    twin.id = Self.book.items[0].id
    let twice = ChallengeBook(items: Self.book.items + [twin])
    _ = try Self.oldDatabase(challenges: twice.storedText, at: url)
    let stack = try DatabaseStack(url: url, schema: TestSupport.schemaSource)
    defer { try? stack.close() }
    let moved = try ChallengeRepository(stack: stack).book().items
    #expect(moved.map(\.title) == twice.items.map(\.title))
    try #require(moved.count == 3)
    #expect(moved.prefix(2).map(\.id) == Self.book.items.map(\.id))
    #expect(Set(moved.map(\.id)).count == 3)
    #expect(moved[2].id.uuidString == "36363636-0000-4000-8000-000000000002")
    #expect(
      Array(moved[2...]).map {
        var c = $0; c.id = twin.id; return c
      } == [twin])
    try stack.writer.read { (db: Database) throws in
      #expect(
        try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM settings WHERE key = 'challenges.items'")
          == 0, "every element is a row")
    }
  }

  @Test func aDatabaseWithoutChallengesIsUnchanged() throws {
    let url = Self.temporaryURL()
    defer { Self.remove(url) }
    let before = try Self.oldDatabase(challenges: nil, at: url)
    let stack = try DatabaseStack(url: url, schema: TestSupport.schemaSource)
    defer { try? stack.close() }
    #expect(stack.applied.dataSteps.isEmpty)
    try stack.writer.read { (db: Database) throws in
      let after = try TestSupport.contents(db, columns: before.mapValues(\.columns))
      for (table, old) in before {
        #expect(after[table] == old, "\(table)")
      }
    }
  }

  // MARK: - The rows

  @Test func theRepositoryKeepsTheOrderAndWritesOnlyWhatChanged() throws {
    let device = try TestDevice("mac")
    let repository = ChallengeRepository(stack: device.stack)
    try repository.save(Self.book)
    #expect(try repository.book() == Self.book)
    try device.sql("DELETE FROM sync_outbox")
    // Saving what is kept writes nothing.
    try repository.save(Self.book)
    #expect(try Self.queued(device) == [])
    // One change: one row.
    var renamed = Self.book.items[1]
    renamed.title = "Renamed"
    try repository.update(renamed)
    #expect(try Self.queued(device) == [renamed.id.uuidString])
    try device.sql("DELETE FROM sync_outbox")
    try repository.remove(Self.book.items[0].id)
    // The removed row goes, and the one after it moves up a place.
    #expect(
      try Self.queued(device) == [Self.book.items[0].id.uuidString, renamed.id.uuidString])
    #expect(try repository.book().items == [renamed])
  }

  @Test func aRowThisBuildCanNotReadIsLeftOutAndKept() throws {
    let stack = try TestSupport.makeStack()
    let repository = ChallengeRepository(stack: stack)
    try repository.save(Self.book)
    try stack.writer.write { db in
      try db.execute(
        sql: """
          INSERT INTO challenges (id, kind, start_on, end_on, category_ids, created_on, sort)
          VALUES ('36363636-0000-4000-8000-0000000000B3', 'cap', 'someday', '2026-11-30',
                  '[]', '2026-11-01', 5)
          """)
    }
    #expect(try repository.book() == Self.book)
    try repository.remove(Self.book.items[0].id)
    let count = try stack.writer.read { db in
      try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM challenges")
    }
    #expect(count == 2, "the unreadable row stays")
    // It still goes out in the CSV, in the text of the database.
    let rows = try Self.csv(stack)
    #expect(rows.contains { $0["start_on"] == "someday" && $0["sort"] == "5" })
  }

  @Test func theChallengesTravelToTheOtherDevice() throws {
    let mac = try TestDevice("mac")
    let phone = try TestDevice("phone")
    let folder = InMemoryFolder()
    try ChallengeRepository(stack: mac.stack).save(Self.book)
    _ = try mac.exchange.exchange(with: folder)
    _ = try phone.exchange.exchange(with: folder)
    #expect(try ChallengeRepository(stack: phone.stack).book() == Self.book)
    try ChallengeRepository(stack: phone.stack).stop(
      Self.book.items[0].id, on: DateOnly(year: 2026, month: 11, day: 10))
    _ = try phone.exchange.exchange(with: folder)
    _ = try mac.exchange.exchange(with: folder)
    #expect(
      try ChallengeRepository(stack: mac.stack).book().items[0].stoppedOn
        == DateOnly(year: 2026, month: 11, day: 10))
    #expect(try mac.books() == phone.books())
  }

  // MARK: - CSV, copies, the check

  @Test func theChallengesAreTheLastFileOfTheCSV() throws {
    #expect(ExportTables.all.count == 61)
    #expect(ExportTables.all.last == ExportTables.challenges)
    let stack = try TestSupport.makeStack()
    try ChallengeRepository(stack: stack).save(Self.book)
    let rows = try Self.csv(stack)
    #expect(rows.map { $0["id"] } == Self.book.items.map(\.id.uuidString))
    #expect(rows[0]["limit"] == "5000" && rows[0]["baseline"] == "8200.5")
    #expect(rows[0]["category_ids"] == "[\"\(Self.cafes.uuidString)\"]")
    #expect(rows[1]["keywords"] == "[\"доставка\",\"курьер/такси\"]")
    #expect(rows[1]["stopped_on"] == "2026-10-03" && rows[1]["sort"] == "1")
    // Each cell is what the database holds.
    try stack.writer.read { (db: Database) throws in
      let stored = try Row.fetchAll(db, sql: "SELECT * FROM challenges ORDER BY sort")
      for (row, cells) in zip(stored, rows) {
        for column in ["category_ids", "keywords", "known_subscription_ids", "title", "kind"] {
          #expect(cells[column] == (row[column] as String? ?? ""), "\(column)")
        }
      }
    }
  }

  @Test func theAnonymizedCopyNumbersTheTitlesAndDropsTheWords() throws {
    let stack = try TestSupport.makeStack()
    try ChallengeRepository(stack: stack).save(Self.book)
    try stack.writer.write { db in
      try db.execute(
        sql: "INSERT INTO settings (key, value) VALUES (?, '[]')",
        arguments: [ChallengeBook.storageKey])
    }
    try SQLAnonymizer().anonymize(copy: ExportCopyDatabase(writer: stack.writer))
    let book = try ChallengeRepository(stack: stack).book()
    #expect(book.items.map(\.title) == ["Челлендж 1", "Челлендж 2"])
    #expect(book.items.map(\.keywords) == [[], []])
    #expect(book.items.map(\.limit) == Self.book.items.map(\.limit), "numbers stay")
    #expect(book.items.map(\.categoryIds) == Self.book.items.map(\.categoryIds))
    let left = try stack.writer.read { db in
      try Int.fetchOne(db, sql: "SELECT COUNT(*) FROM settings WHERE key = 'challenges.items'")
    }
    #expect(left == 0)
    // The copy of the data in memory does the same.
    var dataset = Dataset()
    dataset.challenges = Self.book
    let copy = Anonymizer.apply(to: dataset)
    #expect(copy.challenges.items.map(\.title) == ["Челлендж 1", "Челлендж 2"])
    #expect(copy.challenges.items.map(\.keywords) == [[], []])
    #expect(Anonymizer.sensitiveTexts(of: dataset).contains("курьер/такси"))
  }

  @Test func aCopyOfAPeriodKeepsOnlyTheChallengesWhollyInsideIt() throws {
    let stack = try TestSupport.makeStack()
    try ChallengeRepository(stack: stack).save(Self.book)
    let range = DayRange(
      DateOnly(year: 2026, month: 11, day: 1), DateOnly(year: 2026, month: 12, day: 31))
    try stack.writer.write { db in
      try ExportCopyMaker.cut(ExportCopyRequest(scope: .period(range), password: "pw"), db: db)
    }
    #expect(try ChallengeRepository(stack: stack).book().items == [Self.book.items[0]])
  }

  // MARK: - Helpers

  private static func queued(_ device: TestDevice) throws -> [String] {
    try device.stack.writer.read { db in
      try String.fetchAll(
        db, sql: "SELECT row_key FROM sync_outbox WHERE table_name = 'challenges' ORDER BY seq")
    }
  }

  private static func csv(_ stack: DatabaseStack) throws -> [[String: String]] {
    let tables = try ExportRepository(writer: stack.writer).tables()
    let file = try #require(tables.first { $0.fileName == "challenges.csv" })
    #expect(
      String(decoding: file.data, as: UTF8.self)
        .hasPrefix(ExportTables.challenges.columns.joined(separator: ",")))
    return try CSVReader.dictionaries(from: file.data)
  }
}
