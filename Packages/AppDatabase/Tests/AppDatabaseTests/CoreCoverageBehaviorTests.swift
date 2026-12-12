import AppCore
import CoreCSV
import CoreKit
import Foundation
import GRDB
import Testing

@testable import AppDatabase

@Suite("Attachment mirror keeps every file")
struct AttachmentMirrorBehaviorTests {
  @Test func pushCopiesEachDigestOnceAndPullHonorsTheRequestedSet() throws {
    let root = FileManager.default.temporaryDirectory
      .appendingPathComponent("attachment-mirror-\(UUID().uuidString)", isDirectory: true)
    let localRoot = root.appendingPathComponent("local", isDirectory: true)
    let chosen = root.appendingPathComponent("chosen", isDirectory: true)
    let restoredRoot = root.appendingPathComponent("restored", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: root) }
    let local = AttachmentFileStore(root: localRoot)
    let mirror = AttachmentMirror(chosenFolder: chosen)
    let firstData = Data("first attachment".utf8)
    let secondData = Data([0, 1, 2, 255])
    let first = try local.put(firstData)
    let second = try local.put(secondData)

    let pushed = mirror.push(from: local)
    #expect(pushed.copied == 2 && pushed.alreadyThere == 0 && pushed.failed == 0)
    #expect(pushed.copiedBytes == Int64(firstData.count + secondData.count))
    #expect(try AttachmentFileStore(root: mirror.folder).data(forHash: first.hash) == firstData)
    #expect(try AttachmentFileStore(root: mirror.folder).data(forHash: second.hash) == secondData)

    let repeated = mirror.push(from: local)
    #expect(repeated.copied == 0 && repeated.alreadyThere == 2 && repeated.failed == 0)
    #expect(repeated.copiedBytes == 0)

    let restored = AttachmentFileStore(root: restoredRoot)
    let selected = mirror.pull(into: restored, only: [second.hash])
    #expect(selected.copied == 1 && selected.failed == 0 && selected.copiedBytes == 4)
    #expect(restored.storedHashes() == [second.hash])
    let remaining = mirror.pull(into: restored)
    #expect(remaining.copied == 1 && remaining.failed == 0)
    #expect(restored.storedHashes() == [first.hash, second.hash])
    #expect(try restored.data(forHash: first.hash) == firstData)
    #expect(try restored.data(forHash: second.hash) == secondData)
  }

  @Test func partialDestinationIsReplacedWithoutTouchingOtherFiles() throws {
    let root = FileManager.default.temporaryDirectory
      .appendingPathComponent("attachment-mirror-partial-\(UUID().uuidString)", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: root) }
    let local = AttachmentFileStore(root: root.appendingPathComponent("local"))
    let data = Data("complete file".utf8)
    let stored = try local.put(data)
    let mirror = AttachmentMirror(chosenFolder: root.appendingPathComponent("chosen"))
    let mirroredStore = AttachmentFileStore(root: mirror.folder)
    let target = try #require(mirroredStore.url(forHash: stored.hash))
    try FileManager.default.createDirectory(
      at: target.deletingLastPathComponent(), withIntermediateDirectories: true)
    try Data("short".utf8).write(to: target)

    let outcome = mirror.push(from: local)
    #expect(outcome.copied == 1 && outcome.alreadyThere == 0 && outcome.failed == 0)
    #expect(try mirroredStore.data(forHash: stored.hash) == data)
  }

  @Test func pullingCorruptNamedContentReportsFailureAndKeepsTheLocalStoreEmpty() throws {
    let root = FileManager.default.temporaryDirectory
      .appendingPathComponent("attachment-mirror-corrupt-\(UUID().uuidString)", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: root) }
    let chosen = root.appendingPathComponent("chosen")
    let mirror = AttachmentMirror(chosenFolder: chosen)
    let hashSource = AttachmentFileStore(root: root.appendingPathComponent("hash-source"))
    let hash = try hashSource.put(Data("expected".utf8)).hash
    let source = AttachmentFileStore(root: mirror.folder)
    let url = try #require(source.url(forHash: hash))
    try FileManager.default.createDirectory(
      at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
    try Data("different".utf8).write(to: url)

    let local = AttachmentFileStore(root: root.appendingPathComponent("local"))
    let result = mirror.pull(into: local)
    #expect(result.copied == 0 && result.failed == 1 && result.copiedBytes == 0)
    #expect(local.storedHashes().isEmpty)
  }

  @Test func pushReportsAConflictingFolderWithoutChangingTheLocalFile() throws {
    let root = FileManager.default.temporaryDirectory
      .appendingPathComponent("attachment-mirror-blocked-\(UUID().uuidString)", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: root) }
    let local = AttachmentFileStore(root: root.appendingPathComponent("local"))
    let bytes = Data("owner's file".utf8)
    let stored = try local.put(bytes)
    let chosen = root.appendingPathComponent("chosen", isDirectory: true)
    try FileManager.default.createDirectory(at: chosen, withIntermediateDirectories: true)
    try Data("not a folder".utf8).write(to: chosen.appendingPathComponent("attachments"))

    let outcome = AttachmentMirror(chosenFolder: chosen).push(from: local)
    #expect(outcome.copied == 0 && outcome.alreadyThere == 0 && outcome.failed == 1)
    #expect(try local.data(forHash: stored.hash) == bytes)
  }

  @Test func aMissingMirrorFolderIsReportedInsteadOfReadAsAnEmptyMirror() throws {
    let root = FileManager.default.temporaryDirectory
      .appendingPathComponent("attachment-mirror-missing-\(UUID().uuidString)", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: root) }
    let mirror = AttachmentMirror(chosenFolder: root.appendingPathComponent("chosen"))
    let local = AttachmentFileStore(root: root.appendingPathComponent("local"))

    withKnownIssue(
      "A missing attachment mirror is enumerated as an empty folder and is not reported"
    ) {
      #expect(mirror.pull(into: local).failed == 1)
    }
  }
}

@Suite("Attachment file store edge cases")
struct AttachmentFileStoreBehaviorTests {
  @Test func duplicateContentIsNotReplacedAndByteCountsIgnoreUnrelatedFiles() throws {
    let root = FileManager.default.temporaryDirectory
      .appendingPathComponent("attachment-store-coverage-\(UUID().uuidString)", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: root) }
    let store = AttachmentFileStore(root: root)
    let bytes = Data("same bytes".utf8)
    let first = try store.put(bytes)
    let file = try #require(store.url(forHash: first.hash))
    let oldDate = Date(timeIntervalSince1970: 1_700_000_000)
    try FileManager.default.setAttributes([.modificationDate: oldDate], ofItemAtPath: file.path)
    try Data("unrelated".utf8).write(to: root.appendingPathComponent("notes.txt"))

    let duplicate = try store.put(bytes)
    #expect(duplicate.hash == first.hash && duplicate.byteSize == Int64(bytes.count))
    #expect(try store.data(forHash: first.hash) == bytes)
    #expect(store.storedHashes() == [first.hash])
    #expect(store.totalBytes() == Int64(bytes.count))
    #expect(store.placedAt(hash: first.hash) == oldDate)
  }

  @Test func invalidAndMissingDigestsHaveDifferentOutcomes() throws {
    let root = FileManager.default.temporaryDirectory
      .appendingPathComponent("attachment-store-missing-\(UUID().uuidString)", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: root) }
    let store = AttachmentFileStore(root: root)
    let digest = String(repeating: "a", count: 64)

    #expect(store.url(forHash: "../bad") == nil)
    #expect(!store.contains(hash: "../bad"))
    #expect(store.placedAt(hash: digest) == nil)
    #expect(throws: AttachmentFileStore.StoreError.notADigest) {
      try store.data(forHash: "../bad")
    }
    #expect(throws: AttachmentFileStore.StoreError.missing) {
      try store.data(forHash: digest)
    }
    #expect(throws: AttachmentFileStore.StoreError.notADigest) {
      try store.remove(hash: "../bad")
    }
    try store.remove(hash: digest)
    #expect(store.storedHashes().isEmpty && store.totalBytes() == 0)
  }

  @Test func incomingFilesCanBeClearedWithoutRemovingStoredContent() throws {
    let root = FileManager.default.temporaryDirectory
      .appendingPathComponent("attachment-store-incoming-\(UUID().uuidString)", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: root) }
    let store = AttachmentFileStore(root: root)
    let stored = try store.put(Data("kept".utf8))
    let incoming = root.appendingPathComponent(".incoming", isDirectory: true)
    try FileManager.default.createDirectory(at: incoming, withIntermediateDirectories: true)
    try Data("interrupted".utf8).write(to: incoming.appendingPathComponent("partial"))

    store.clearIncoming()

    #expect(!FileManager.default.fileExists(atPath: incoming.path))
    #expect(store.storedHashes() == [stored.hash])
    #expect(try store.data(forHash: stored.hash) == Data("kept".utf8))
  }
}

@Suite("Sync conflict fields describe owner choices")
struct SyncConflictFieldBehaviorTests {
  @Test func normalizationAndServiceColumnsIgnoreOnlyBookkeepingDifferences() throws {
    #expect(SyncConflict.isService("id"))
    #expect(SyncConflict.isService("sync_revision"))
    #expect(SyncConflict.isService("cashback_version"))
    #expect(!SyncConflict.isService("cashback_percent"))
    #expect(SyncConflict.normalized(nil) == nil)
    #expect(SyncConflict.normalized(.null) == nil)
    #expect(SyncConflict.normalized(.int(0)) == nil)
    #expect(SyncConflict.normalized(.bool(false)) == nil)
    #expect(SyncConflict.normalized(.string("")) == nil)
    #expect(SyncConflict.normalized(.bool(true)) == .int(1))
    #expect(SyncConflict.normalized(.string(" ")) == .string(" "))
    #expect(SyncConflict.differs("enabled", .bool(false), .int(0)) == false)
    #expect(SyncConflict.differs("enabled", .bool(true), .int(1)) == false)
    #expect(SyncConflict.differs("amount_e4", .int(-1), .int(0)))
    #expect(!SyncConflict.differs("updated_at", .string("a"), .string("b")))

    let instant = SyncInstant(date: Date(timeIntervalSince1970: 1_800_000_000))
    let conflict = SyncConflict(
      key: RecordKey(table: "transactions", uuid: "row"),
      mine: .init(
        fields: [
          "id": .string("local-id"), "updated_at": .string("later"),
          "sync_revision": .int(4), "note": .string("mine"), "enabled": .bool(false),
          "empty": .string(""),
        ],
        isDeleted: true, madeAt: instant),
      theirs: .init(
        fields: [
          "id": .string("remote-id"), "updated_at": .string("earlier"),
          "sync_revision": .int(8), "note": .string("theirs"), "enabled": .int(0),
          "empty": .null,
        ],
        isDeleted: false, madeAt: instant),
      differingFields: [])
    #expect(conflict.meaningfulDifferences == ["deleted", "note"])
    #expect(!conflict.isOnlyBookkeeping)

    var same = conflict
    same.mine.isDeleted = false
    same.mine.fields["note"] = .string("")
    same.theirs.fields["note"] = .null
    #expect(same.meaningfulDifferences.isEmpty)
    #expect(same.isOnlyBookkeeping)
  }

  @Test func namesResolveKnownRowsAndSkipUnknownIds() throws {
    let device = try TestDevice("names", recording: false)
    let repeated = "00000000-0000-0000-0000-000000000101"
    let place = "00000000-0000-0000-0000-000000000102"
    try device.sql(
      """
      INSERT INTO categories (id, kind, name) VALUES (?, 'expense', 'Category');
      INSERT INTO places (id, name) VALUES (?, 'Market');
      INSERT INTO people (id, name) VALUES (?, 'Alex');
      """,
      [repeated, place, repeated])
    #expect(device.exchange.names(of: []).isEmpty)
    #expect(
      device.exchange.names(of: [repeated, place, "unknown"])
        == [repeated: "Category", place: "Market"])
  }
}

@Suite("Reconciliation reads are ordered and exact")
struct ReconciliationRepositoryBehaviorTests {
  @Test func datesAndBalancesFollowDayInstantAndInsertionOrder() throws {
    let stack = try TestSupport.makeStack()
    let repository = ReconciliationRepository(writer: stack.writer)
    try stack.writer.write { db in
      try db.execute(
        sql: """
          INSERT INTO payment_methods (id, name, kind) VALUES
            ('00000000-0000-0000-0000-000000000401', 'Account A', 'cash'),
            ('00000000-0000-0000-0000-000000000402', 'Account B', 'cash');
          INSERT INTO reconciliations (id, date, actual_total_rub_e4) VALUES
            ('00000000-0000-0000-0000-000000000411', '2026-01-31', 0),
            ('00000000-0000-0000-0000-000000000412', '2026-01-31', 0);
          INSERT INTO reconciliations (id, date, actual_total_rub_e4, reconciled_at) VALUES
            ('00000000-0000-0000-0000-000000000413', '2026-01-31', 0, '2026-01-31 09:00:00.000'),
            ('00000000-0000-0000-0000-000000000414', '2026-01-31', 0, '2026-01-31 23:59:59.000'),
            ('00000000-0000-0000-0000-000000000415', '2026-02-01', 0, NULL);
          INSERT INTO reconciliation_balances
            (id, reconciliation_id, payment_method_id, currency, actual_e4, expected_e4, difference_e4)
            VALUES
            ('00000000-0000-0000-0000-000000000421',
             '00000000-0000-0000-0000-000000000411',
             '00000000-0000-0000-0000-000000000401', 'USD', -12345, -67890, 55545),
            ('00000000-0000-0000-0000-000000000422',
             '00000000-0000-0000-0000-000000000411',
             '00000000-0000-0000-0000-000000000402', 'RUB', 0, 0, 0),
            ('00000000-0000-0000-0000-000000000423',
             '00000000-0000-0000-0000-000000000414',
             '00000000-0000-0000-0000-000000000401', 'USD', 12345678, 12340000, 5678);
          """)
    }

    #expect(
      try repository.all().map { $0.id.uuidString.lowercased() }
        == [
          "00000000-0000-0000-0000-000000000411",
          "00000000-0000-0000-0000-000000000412",
          "00000000-0000-0000-0000-000000000413",
          "00000000-0000-0000-0000-000000000414",
          "00000000-0000-0000-0000-000000000415",
        ])
    #expect(try repository.all().first?.reconciledAt == nil)
    #expect(try repository.latestDate() == DateOnly(year: 2026, month: 2, day: 1))

    let balances = try repository.balances()
    #expect(
      balances.map { $0.id.uuidString.lowercased() } == [
        "00000000-0000-0000-0000-000000000421",
        "00000000-0000-0000-0000-000000000422",
        "00000000-0000-0000-0000-000000000423",
      ])
    #expect(balances.map(\.actualE4.raw) == [-12_345, 0, 12_345_678])
    #expect(balances.map(\.expectedE4?.raw) == [-67_890, 0, 12_340_000])
    #expect(balances.map(\.differenceE4?.raw) == [55_545, 0, 5_678])
    #expect(balances.map(\.currency.code) == ["USD", "RUB", "USD"])
  }
}

@Suite("Schema sources read migrations deterministically")
struct SchemaSourceBehaviorTests {
  @Test func directorySourceSortsSQLFilesAndIgnoresOtherEntries() throws {
    let root = FileManager.default.temporaryDirectory
      .appendingPathComponent("schema-source-\(UUID().uuidString)", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: root) }
    try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
    try Data("SELECT 2;".utf8).write(to: root.appendingPathComponent("002_second.sql"))
    try Data("SELECT 1;".utf8).write(to: root.appendingPathComponent("001_first.SQL"))
    try Data("ignore".utf8).write(to: root.appendingPathComponent("notes.txt"))
    let nested = root.appendingPathComponent("nested", isDirectory: true)
    try FileManager.default.createDirectory(at: nested, withIntermediateDirectories: true)
    try Data("SELECT 9;".utf8).write(to: nested.appendingPathComponent("003_nested.sql"))

    let migrations = try DirectorySchemaSource(directory: root).migrations()
    #expect(migrations.map(\.name) == ["001_first", "002_second"])
    #expect(migrations.map(\.sql) == ["SELECT 1;", "SELECT 2;"])
  }

  @Test func missingBundleSchemaHasItsOwnErrorAndUnreadableSQLIsNotSilentlySkipped() throws {
    #expect(throws: DatabaseError.schemaMissing) {
      try BundleSchemaSource(
        bundle: .main, subdirectory: "MissingSchema-\(UUID().uuidString)"
      ).migrations()
    }

    let root = FileManager.default.temporaryDirectory
      .appendingPathComponent("schema-source-invalid-\(UUID().uuidString)", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: root) }
    try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
    try Data([0xFF, 0xFE]).write(to: root.appendingPathComponent("001_bad.sql"))
    #expect(throws: (any Error).self) {
      try DirectorySchemaSource(directory: root).migrations()
    }
  }
}

@Suite("Place mark repository preserves local choices")
struct PlaceMarkRepositoryBehaviorTests {
  @Test func forgettingAPlaceKeepsTheMarkAndOtherAssociations() throws {
    let stack = try TestSupport.makeStack()
    let repository = PlaceMarkRepository(stack: stack)
    let placeId = UUID(uuidString: "00000000-0000-0000-0000-000000000201")
    let otherPlaceId = UUID(uuidString: "00000000-0000-0000-0000-000000000202")
    let categoryId = UUID(uuidString: "00000000-0000-0000-0000-000000000203")
    let forgottenId = try #require(UUID(uuidString: "00000000-0000-0000-0000-000000000211"))
    let retainedId = try #require(UUID(uuidString: "00000000-0000-0000-0000-000000000212"))
    let point = try #require(GeoPoint(latitudeE7: 55_755_812, longitudeE7: 37_617_346))
    let forgotten = PlaceMark(
      id: forgottenId,
      name: "Home", point: point, placeId: placeId, categoryId: categoryId)
    let retained = PlaceMark(
      id: retainedId,
      name: "Shop", point: point, placeId: otherPlaceId, categoryId: categoryId)
    try repository.save(forgotten)
    try repository.save(retained)

    try repository.forget(placeId: try #require(placeId))
    let rows = try repository.all()
    #expect(rows.first { $0.id == forgotten.id }?.placeId == nil)
    #expect(rows.first { $0.id == forgotten.id }?.categoryId == categoryId)
    #expect(rows.first { $0.id == retained.id } == retained)
    try repository.setEnabled(false, id: UUID())
    try repository.delete(id: UUID())
    #expect(try repository.all().count == 2)
  }
}

@Suite("Export copy preview counts the selected rows")
struct ExportCopyPreviewBehaviorTests {
  private static let hiddenAccount = "00000000-0000-0000-0000-000000000301"
  private static let visibleAccount = "00000000-0000-0000-0000-000000000302"
  private static let hiddenCard = "00000000-0000-0000-0000-000000000303"
  private static let secondVisibleAccount = "00000000-0000-0000-0000-000000000304"

  private static func seed(_ stack: DatabaseStack) throws -> [String] {
    let ids = [
      "00000000-0000-0000-0000-000000000311",
      "00000000-0000-0000-0000-000000000312",
      "00000000-0000-0000-0000-000000000313",
      "00000000-0000-0000-0000-000000000314",
      "00000000-0000-0000-0000-000000000315",
    ]
    try stack.writer.write { db in
      try db.execute(
        sql: """
          INSERT INTO payment_methods (id, name, kind, hidden) VALUES
            (?, 'Hidden', 'cash', 1), (?, 'Visible', 'cash', 0), (?, 'Second visible', 'cash', 0);
          INSERT INTO cards (id, payment_method_id, name) VALUES (?, ?, 'Hidden card');
          """,
        arguments: [
          Self.hiddenAccount, Self.visibleAccount, Self.secondVisibleAccount, Self.hiddenCard,
          Self.hiddenAccount,
        ])

      let dates = [
        "2026-11-30 12:00:00.000", "2026-11-30 12:00:00.000",
        "2026-11-30 21:30:00.000", "2026-11-29 12:00:00.000",
        "2026-11-30 12:00:00.000",
      ]
      let accounts = [
        Self.hiddenAccount, Self.hiddenAccount, Self.visibleAccount, Self.visibleAccount,
        Self.visibleAccount,
      ]
      let zones: [String?] = [nil, nil, "America/Los_Angeles", nil, nil]
      for index in ids.indices {
        try db.execute(
          sql: """
            INSERT INTO transactions
              (id, kind, occurred_at, amount_e4, amount_rub_e4, currency,
               payment_method_id, card_id, time_zone, created_at, updated_at)
            VALUES (?, 'expense', ?, 10000, 10000, 'RUB', ?, ?, ?, ?, ?)
            """,
          arguments: [
            ids[index], dates[index], accounts[index],
            index == 1 ? Self.hiddenCard : nil, zones[index], dates[index], dates[index],
          ])
        try db.execute(
          sql: """
            INSERT INTO transaction_parts (id, transaction_id, amount_e4, amount_rub_e4)
            VALUES (?, ?, 10000, 10000)
            """, arguments: ["\(ids[index])-part", ids[index]])
      }

      for (id, day, from, to, toCurrency) in [
        (
          "00000000-0000-0000-0000-000000000331", "2026-11-30 12:00:00.000", Self.hiddenAccount,
          Self.visibleAccount, "RUB"
        ),
        (
          "00000000-0000-0000-0000-000000000332", "2026-11-30 12:00:00.000", Self.visibleAccount,
          Self.secondVisibleAccount, "RUB"
        ),
        (
          "00000000-0000-0000-0000-000000000333", "2026-11-29 12:00:00.000", Self.visibleAccount,
          Self.hiddenAccount, "RUB"
        ),
      ] {
        try db.execute(
          sql: """
            INSERT INTO transfers
              (id, occurred_at, from_payment_method_id, from_currency, from_amount_e4,
               to_payment_method_id, to_currency, to_amount_e4, created_at, updated_at)
            VALUES (?, ?, ?, 'RUB', 1, ?, ?, 1, ?, ?)
            """, arguments: [id, day, from, to, toCurrency, day, day])
      }

      try db.execute(
        sql: """
          INSERT INTO scheduled_payments (id, name, kind, amount_e4, payment_method_id)
          VALUES ('hidden-plan', 'Hidden plan', 'bill', 700000000, ?)
          """, arguments: [Self.hiddenAccount])
      for (index, size) in [0, 50, 120, 30, 10, 9].enumerated() {
        let ownerKind = index == 5 ? "debt" : "transaction"
        let ownerId = index == 5 ? "00000000-0000-0000-0000-000000000399" : ids[index]
        try db.execute(
          sql: """
            INSERT INTO attachments
              (id, owner_kind, owner_id, content_hash, file_name, byte_size, added_at)
            VALUES (?, ?, ?, ?, 'file.bin', ?, '2026-11-30 12:00:00.000')
            """,
          arguments: [
            "00000000-0000-0000-0000-0000000003\(21 + index)", ownerKind, ownerId,
            String(repeating: "a", count: 64), size,
          ])
      }
    }
    return ids
  }

  @Test func scopeVisibilityAndAttachmentOptionsCountEveryCombination() throws {
    let stack = try TestSupport.makeStack()
    _ = try Self.seed(stack)
    let previewer = ExportCopyPreviewer(writer: stack.writer)
    let period = ExportCopyRequest.Scope.period(
      DayRange(DateOnly(year: 2026, month: 11, day: 30), DateOnly(year: 2026, month: 11, day: 30)))

    for (scope, isPeriod) in [(ExportCopyRequest.Scope.whole, false), (period, true)] {
      for includeHidden in [false, true] {
        for includeAttachments in [false, true] {
          for anonymize in [false, true] {
            for format in [ExportCopyRequest.Format.archive, .csvOnly] {
              let counts = try previewer.counts(
                for: ExportCopyRequest(
                  scope: scope, anonymize: anonymize, includeHidden: includeHidden,
                  includeAttachments: includeAttachments, password: "pw", format: format))
              let expectedOperations = isPeriod ? (includeHidden ? 4 : 2) : (includeHidden ? 5 : 3)
              let expectedTransfers = includeHidden ? (isPeriod ? 2 : 3) : 1
              let expectedAttachments =
                !includeAttachments
                ? 0
                : isPeriod ? (includeHidden ? 5 : 3) : (includeHidden ? 6 : 4)
              let expectedBytes: Int64 =
                !includeAttachments
                ? 0
                : isPeriod ? (includeHidden ? 189 : 139) : (includeHidden ? 219 : 169)
              #expect(counts.operations == expectedOperations)
              #expect(counts.operationsLeftOut == 5 - expectedOperations)
              #expect(counts.transfers == expectedTransfers)
              #expect(counts.transfersLeftOut == 3 - expectedTransfers)
              #expect(counts.accounts == (includeHidden ? 3 : 2))
              #expect(counts.hiddenAccounts == 1)
              #expect(counts.plansLeftOut == (includeHidden ? 0 : 1))
              #expect(counts.attachments == expectedAttachments)
              #expect(counts.attachmentBytes == expectedBytes)
            }
          }
        }
      }
    }
  }

  @Test func emptyPeriodAndPresentationOptionsDoNotChangeTheCounts() throws {
    let stack = try TestSupport.makeStack()
    _ = try Self.seed(stack)
    let empty = DayRange(
      DateOnly(year: 2026, month: 12, day: 1), DateOnly(year: 2026, month: 11, day: 30))
    let counts = try ExportCopyPreviewer(writer: stack.writer).counts(
      for: ExportCopyRequest(
        scope: .period(empty), anonymize: true, includeHidden: true, includeAttachments: true,
        password: "pw", format: .csvOnly))
    #expect(counts.operations == 0 && counts.operationsLeftOut == 5)
    #expect(counts.transfers == 0 && counts.transfersLeftOut == 3)
    #expect(counts.attachments == 1 && counts.attachmentBytes == 9)
  }
}

@Suite("CSV export preserves exact amounts and dates")
struct ExportRepositoryBehaviorTests {
  @Test func exportedAmountsKeepFourDecimalPlacesAndCurrencies() throws {
    let stack = try TestSupport.makeStack()
    try stack.writer.write { db in
      try db.execute(
        sql: """
          INSERT INTO transactions
            (id, kind, occurred_at, amount_e4, amount_rub_e4, currency, created_at, updated_at)
          VALUES ('00000000-0000-0000-0000-000000000511', 'expense', '2026-11-30 23:59:59.000',
                  12345678, 12345678, 'USD', '2026-11-30 23:59:59.000',
                  '2026-11-30 23:59:59.000');
          INSERT INTO transaction_parts
            (id, transaction_id, amount_e4, amount_rub_e4)
          VALUES ('00000000-0000-0000-0000-000000000512',
                  '00000000-0000-0000-0000-000000000511', 12345678, 12345678);
          INSERT INTO categories (id, kind, name) VALUES
            ('00000000-0000-0000-0000-000000000501', 'expense', 'Negative'),
            ('00000000-0000-0000-0000-000000000502', 'expense', 'Zero');
          INSERT INTO budgets (id, scope, category_id, amount_e4, rollover) VALUES
            ('00000000-0000-0000-0000-000000000521', 'category',
             '00000000-0000-0000-0000-000000000501', -1, 0),
            ('00000000-0000-0000-0000-000000000522', 'category',
             '00000000-0000-0000-0000-000000000502', 0, 0);
          """)
    }
    let repository = ExportRepository(writer: stack.writer)
    let tables = try repository.tables()
    let transactionTable = try #require(tables.first { $0.name == "transactions" })
    let transactions = try CSVReader.dictionaries(from: transactionTable.data)
    let transaction = try #require(
      transactions.first { $0["id"] == "00000000-0000-0000-0000-000000000511" })
    #expect(transaction["amount"] == "1234.5678")
    #expect(transaction["currency"] == "USD")
    #expect(transaction["occurred_at"]?.contains("2026-11-30") == true)

    let budgetTable = try #require(tables.first { $0.name == "budgets" })
    let budgets = try CSVReader.dictionaries(from: budgetTable.data)
    #expect(
      budgets.first { $0["id"] == "00000000-0000-0000-0000-000000000521" }?["amount"]
        == "-0.0001")
    #expect(
      budgets.first { $0["id"] == "00000000-0000-0000-0000-000000000522" }?["amount"] == "0")
    #expect(try repository.rowCounts()["transactions"] == 1)
    #expect(try repository.rowCounts()["budgets"] == 2)
  }
}
