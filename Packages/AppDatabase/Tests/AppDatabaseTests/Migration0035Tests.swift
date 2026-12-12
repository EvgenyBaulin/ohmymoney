import AppCore
import CoreCSV
import CoreKit
import Foundation
import GRDB
import Testing

@testable import AppDatabase

// Synthetic data only.

/// The scope of the points of a shop or an app (`0035_points_scope`) only adds two columns to
/// the accounts: a database of the previous schema keeps every value, and every account starts
/// without a scope — its points earned and spent anywhere, as before. The scope travels through
/// the record, the CSV and the exchange; the anonymized copy keeps it (ids, not names); a merged
/// place takes it along and a place it names is not deleted; the check of the database names a
/// scope that points at no row.
///
/// The previous schema is whatever comes before this file, so the test reads the same whether or
/// not another migration lands after it.
@Suite("Schema 35 comes in without touching a value")
struct Migration0035Tests {
  static let name = "0035_points_scope"
  static let card = "35353535-3535-4535-8535-353535353535"
  static let club = "36363636-3636-4636-8636-363636363636"
  static let shop = "37373737-3737-4737-8737-373737373737"
  static let twin = "38383838-3838-4838-8838-383838383838"
  static let cafes = "39393939-3939-4939-8939-393939393939"
  static let coffee = "3A3A3A3A-3A3A-4A3A-8A3A-3A3A3A3A3A3A"

  private static var older: FilteredSchemaSource {
    let before = TestSupport.migrationNames.filter { $0 < name }
    return FilteredSchemaSource(upTo: before.last ?? "")
  }

  private static func temporaryURL() -> URL {
    FileManager.default.temporaryDirectory
      .appendingPathComponent("migration-0035-\(UUID().uuidString).sqlite")
  }

  private static func remove(_ url: URL) {
    for suffix in ["", "-wal", "-shm"] {
      try? FileManager.default.removeItem(atPath: url.path + suffix)
    }
  }

  /// A card paying its cashback as points to a club account, a shop and its twin, a category and
  /// its subcategory, as schema 34 wrote them.
  private static let seed = """
    INSERT INTO places (id, name) VALUES ('\(shop)', 'Coffee House'), ('\(twin)', 'Coffee house');
    INSERT INTO categories (id, kind, name) VALUES ('\(cafes)', 'expense', 'Cafes');
    INSERT INTO categories (id, parent_id, kind, name)
      VALUES ('\(coffee)', '\(cafes)', 'expense', 'Coffee');
    INSERT INTO payment_methods (id, name, kind, is_default, archived)
      VALUES ('\(club)', 'Coffee club', 'other', 0, 0);
    INSERT INTO payment_methods (id, name, kind, is_default, archived, cashback_points_account_id)
      VALUES ('\(card)', 'Card', 'card', 1, 0, '\(club)');
    """

  private static let filled = """
    UPDATE payment_methods SET points_scope_place_id = '\(shop)',
      points_scope_category_id = '\(cafes)' WHERE id = '\(club)';
    """

  private static let columns = ["points_scope_place_id", "points_scope_category_id"]

  private static func stack() throws -> DatabaseStack {
    let stack = try TestSupport.makeStack()
    try stack.writer.write { db in
      try db.execute(sql: Self.seed)
      try db.execute(sql: Self.filled)
    }
    return stack
  }

  private static func scope(_ stack: DatabaseStack) throws -> PointsScope? {
    try stack.writer.read { db in try PaymentMethod.fetchOne(db, key: Self.club)?.pointsScope }
  }

  @Test func aNewDatabaseHasTheColumnsWithoutChecks() throws {
    let stack = try TestSupport.makeStack()
    #expect(try stack.appliedMigrations().contains(Self.name))
    #expect(try stack.appliedMigrations().count >= 35)
    try stack.writer.read { (db: Database) throws in
      for column in Self.columns {
        let found = try #require(try db.columns(in: "payment_methods").first { $0.name == column })
        #expect(found.type.uppercased() == "TEXT", "\(column)")
        #expect(!found.isNotNull, "\(column) can stay empty")
        #expect(found.defaultValueSQL == nil, "\(column) has no default")
        let sql =
          try String.fetchOne(
            db, sql: "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = ?",
            arguments: ["payment_methods"]) ?? ""
        #expect(!sql.contains("\(column) TEXT CHECK"), "an added column carries no CHECK")
        #expect(!sql.contains("\(column) TEXT REFERENCES"), "a plain id, no foreign key")
      }
      let keys = try Row.fetchAll(db, sql: "PRAGMA foreign_key_list(payment_methods)")
      #expect(!keys.contains { Self.columns.contains($0["from"] as String) })
    }
  }

  @Test func aDatabaseOfThePreviousSchemaKeepsEveryValueAndHasNoScope() throws {
    let url = Self.temporaryURL()
    defer { Self.remove(url) }
    let before: [String: TableContents]
    do {
      let old = try DatabaseStack(url: url, schema: Self.older)
      try old.writer.write { db in try db.execute(sql: Self.seed) }
      before = try old.writer.read { db in try TestSupport.contents(db) }
      try old.close()
    }
    #expect(
      try DatabaseStack.pendingMigrations(fileAt: url, schema: TestSupport.schemaSource)
        == TestSupport.migrationNames.filter { $0 >= Self.name })
    let stack = try DatabaseStack(url: url, schema: TestSupport.schemaSource)
    defer { try? stack.close() }
    #expect(stack.applied.dataSteps.isEmpty)
    try stack.writer.read { (db: Database) throws in
      let after = try TestSupport.contents(db, columns: before.mapValues(\.columns))
      for (table, old) in before {
        #expect(after[table] == old, "\(table): every old value is the same byte for byte")
      }
      for column in Self.columns {
        let filled = try Int.fetchOne(
          db, sql: "SELECT COUNT(*) FROM payment_methods WHERE \(column) IS NOT NULL")
        #expect(filled == 0, "\(column)")
      }
      #expect(try PaymentMethod.fetchAll(db).allSatisfy { $0.pointsScope == nil })
    }
    #expect(try DatabaseCheck.run(stack.writer).isHealthy)
  }

  @Test func theScopeRoundTripsThroughTheRecord() throws {
    let stack = try Self.stack()
    let shop = try #require(UUID(uuidString: Self.shop))
    let cafes = try #require(UUID(uuidString: Self.cafes))
    #expect(try Self.scope(stack) == PointsScope(placeId: shop, categoryId: cafes))
    // Saved back, the record writes the same ids; a category alone, a place alone, none.
    for scope in [
      PointsScope(placeId: shop, categoryId: cafes), PointsScope(categoryId: cafes),
      PointsScope(placeId: shop), nil,
    ] {
      try stack.writer.write { db in
        var club = try #require(try PaymentMethod.fetchOne(db, key: Self.club))
        club.pointsScope = scope
        try club.update(db)
      }
      #expect(try Self.scope(stack) == scope)
    }
    // An id a hand edit left unreadable reads as no scope of that kind; the row stays.
    try stack.writer.write { db in
      try db.execute(
        sql: """
          UPDATE payment_methods SET points_scope_place_id = 'not an id',
            points_scope_category_id = '\(Self.cafes)' WHERE id = '\(Self.club)'
          """)
    }
    #expect(try Self.scope(stack) == PointsScope(categoryId: cafes))
    #expect(try DatabaseCheck.run(stack.writer).isHealthy == false)
  }

  @Test func theScopeGoesLastInTheCSVAndTheNumberOfFilesIsUnchanged() throws {
    // Schema 35 added no file; `challenges.csv` of schema 36 is the 61st.
    #expect(ExportTables.all.count >= 60)
    #expect(Array(ExportTables.paymentMethods.columns.suffix(2)) == Self.columns)
    let tables = try ExportRepository(writer: try Self.stack().writer).tables()
    let file = try #require(tables.first { $0.fileName == "payment_methods.csv" })
    #expect(
      String(decoding: file.data, as: UTF8.self)
        .hasPrefix(ExportTables.paymentMethods.columns.joined(separator: ",")))
    let rows = try CSVReader.dictionaries(from: file.data)
    let club = try #require(rows.first { $0["id"] == Self.club })
    #expect(club["points_scope_place_id"] == Self.shop)
    #expect(club["points_scope_category_id"] == Self.cafes)
    let card = try #require(rows.first { $0["id"] == Self.card })
    #expect(card["points_scope_place_id"] == "" && card["points_scope_category_id"] == "")
  }

  @Test func theScopeTravelsToTheOtherDeviceWithItsAccount() throws {
    let mac = try TestDevice("mac")
    let phone = try TestDevice("phone")
    let folder = InMemoryFolder()
    try mac.sql(Self.seed)
    _ = try mac.exchange.exchange(with: folder)
    _ = try phone.exchange.exchange(with: folder)
    try mac.sql(Self.filled)
    let queued = try mac.stack.writer.read { (db: Database) throws in
      try String.fetchAll(db, sql: "SELECT DISTINCT table_name FROM sync_outbox ORDER BY 1")
    }
    #expect(queued == ["payment_methods"])
    _ = try mac.exchange.exchange(with: folder)
    _ = try phone.exchange.exchange(with: folder)
    let scope = try phone.stack.writer.read { db in
      try PaymentMethod.fetchOne(db, key: Self.club)?.pointsScope
    }
    #expect(scope?.placeId?.uuidString == Self.shop)
    #expect(scope?.categoryId?.uuidString == Self.cafes)
    #expect(try mac.books() == phone.books())
    for column in Self.columns {
      #expect(!SyncConflict.isService(column), "the scope is the owner's setting")
    }
  }

  /// The ids stay in the anonymized copy, and still name the renamed place and category: the
  /// scope is a setting, not a name.
  @Test func theAnonymizedCopyKeepsTheScope() throws {
    let stack = try Self.stack()
    let before = try Self.scope(stack)
    try SQLAnonymizer().anonymize(copy: ExportCopyDatabase(writer: stack.writer))
    try stack.writer.read { (db: Database) throws in
      #expect(try PaymentMethod.fetchOne(db, key: Self.club)?.pointsScope == before)
      let place = try #require(try Place.fetchOne(db, key: Self.shop))
      #expect(place.name != "Coffee House", "the name of the place goes")
    }
    #expect(try DatabaseCheck.run(stack.writer).isHealthy)
  }

  /// A copy of a period keeps the accounts, places and categories whole, so the scope still
  /// names rows that are there.
  @Test func aCopyOfAPeriodKeepsTheScope() throws {
    let stack = try Self.stack()
    let before = try Self.scope(stack)
    let range = DayRange(
      DateOnly(year: 2026, month: 12, day: 1), DateOnly(year: 2026, month: 12, day: 31))
    try stack.writer.write { db in
      try ExportCopyMaker.cut(ExportCopyRequest(scope: .period(range), password: "pw"), db: db)
    }
    #expect(try Self.scope(stack) == before)
    #expect(try DatabaseCheck.run(stack.writer).isHealthy)
  }

  /// A merge of the twin place into the shop takes the scope along, and undoing the merge puts
  /// it back; a place a scope names is used and stays when asked to be deleted.
  @Test func theScopeFollowsAMergeAndKeepsItsPlace() throws {
    let stack = try Self.stack()
    let shop = try #require(UUID(uuidString: Self.shop))
    let twin = try #require(UUID(uuidString: Self.twin))
    let cafes = try #require(UUID(uuidString: Self.cafes))
    let references = ReferenceRepository(writer: stack.writer)

    let usage = try references.usage(of: shop, in: .places)
    #expect(usage.planning == 1 && usage.isUsed)
    let deletion = try references.delete([shop], from: .places)
    #expect(deletion.deleted.isEmpty && deletion.kept[shop] == usage)
    #expect(try Self.scope(stack)?.placeId == shop)

    let undo = try stack.writer.write { db in
      try ReferenceRepository.apply(.merge(book: .places, source: shop, target: twin), db: db)
    }
    #expect(try Self.scope(stack) == PointsScope(placeId: twin, categoryId: cafes))
    try stack.writer.write { db in try ReferenceRepository.revert(undo, db: db) }
    #expect(try Self.scope(stack) == PointsScope(placeId: shop, categoryId: cafes))

    try references.mergePlace(shop, into: twin)
    #expect(try Self.scope(stack) == PointsScope(placeId: twin, categoryId: cafes))
    #expect(try DatabaseCheck.run(stack.writer).isHealthy)
  }

  @Test func theCheckNamesAScopeThatPointsAtNoRow() throws {
    let stack = try Self.stack()
    #expect(try DatabaseCheck.run(stack.writer).isHealthy)
    try stack.writer.write { db in
      try db.execute(
        sql: """
          UPDATE payment_methods SET points_scope_category_id = '\(UUID().uuidString)'
          WHERE id = '\(Self.club)'
          """)
    }
    let report = try DatabaseCheck.run(stack.writer)
    let found = try #require(report.findings.first { $0.rule == .pointsScopeWithoutRow })
    #expect(found.count == 1 && found.ids == [Self.club] && !found.isRepairable)
  }
}
