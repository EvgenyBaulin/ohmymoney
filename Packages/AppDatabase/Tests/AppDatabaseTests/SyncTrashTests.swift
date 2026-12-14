import AppCore
import Foundation
import GRDB
import Testing

@testable import AppDatabase

// Synthetic data only.

/// Answer to question 138 (В): a delete on one device against an edit not yet sent from another
/// goes through, the edit is not lost — it stays with the deleted row, and the row can be
/// brought back with it, on every device.
@Suite("A delete against an unsent edit keeps the edit in the trash")
struct SyncTrashTests {
  private func value(_ device: TestDevice, _ id: String) throws -> Int64? {
    try device.stack.writer.read {
      try Int64.fetchOne(
        $0, sql: "SELECT value_e4 FROM asset_valuations WHERE id = ?", arguments: [id])
    }
  }

  private func deletedAt(_ device: TestDevice, _ id: String) throws -> String? {
    try device.stack.writer.read {
      try String.fetchOne(
        $0, sql: "SELECT deleted_at FROM transactions WHERE id = ?", arguments: [id])
    }
  }

  @Test func aDeletedOperationKeepsTheOtherDevicesEditAndComesBackWithIt() throws {
    let mac = try TestDevice("mac")
    let phone = try TestDevice("phone")
    let folder = InMemoryFolder()
    try mac.insertOperation("t1", note: "coffee")
    try mac.stamp("2026-11-01T10:00:00Z")
    _ = try mac.exchange.exchange(with: folder)
    _ = try phone.exchange.exchange(with: folder)
    #expect(try phone.note("t1") == "coffee")

    // The phone edits, offline; the Mac deletes later and sends first.
    try phone.setNote("t1", "coffee with the receipt")
    try phone.stamp("2026-11-01T10:05:00Z")
    try mac.sql("UPDATE transactions SET deleted_at = '2026-11-01 10:09:00.000' WHERE id = 't1'")
    try mac.stamp("2026-11-01T10:09:00Z")
    _ = try mac.exchange.exchange(with: folder)
    _ = try phone.exchange.exchange(with: folder)
    _ = try mac.exchange.exchange(with: folder)

    for device in [mac, phone] {
      // The delete stands, nothing waits in the list, and the deleted row holds the edit.
      #expect(try deletedAt(device, "t1") != nil)
      #expect(try device.note("t1") == "coffee with the receipt")
      #expect(try device.exchange.conflicts().isEmpty)
      let kept = try device.exchange.keptEdits()
      #expect(kept.map(\.key) == [RecordKey(table: "transactions", uuid: "t1")])
      #expect(kept.first?.deletedBy == "mac")
      #expect(kept.first?.editedBy == "phone")
    }
    #expect(try mac.books() == phone.books())

    // Brought back on the Mac: live again, with the phone's edit, on both devices.
    try mac.exchange.restoreKept(RecordKey(table: "transactions", uuid: "t1"))
    _ = try mac.exchange.exchange(with: folder)
    _ = try phone.exchange.exchange(with: folder)
    for device in [mac, phone] {
      #expect(try deletedAt(device, "t1") == nil)
      #expect(try device.note("t1") == "coffee with the receipt")
      #expect(try device.exchange.keptEdits().isEmpty)
    }
    #expect(throws: SyncTrashError.nothingKept) {
      try mac.exchange.restoreKept(RecordKey(table: "transactions", uuid: "t1"))
    }
  }

  /// The case of the question: a valuation edited on the phone, the asset deleted on the Mac.
  /// The asset goes, with its valuations; the edited valuation is kept, and bringing it back
  /// brings back the asset and its other valuation too.
  @Test func aDeletedAssetKeepsTheEditedValuationAndComesBackWhole() throws {
    let mac = try TestDevice("mac")
    let phone = try TestDevice("phone")
    let folder = InMemoryFolder()
    try mac.sql(
      """
      INSERT INTO assets (id, name, kind) VALUES ('flat', 'Synthetic flat', 'realty');
      INSERT INTO asset_valuations (id, asset_id, day, value_e4)
      VALUES ('v1', 'flat', '2026-10-01', 100000000), ('v2', 'flat', '2026-09-01', 90000000);
      """)
    try mac.stamp("2026-11-01T10:00:00Z")
    _ = try mac.exchange.exchange(with: folder)
    _ = try phone.exchange.exchange(with: folder)
    #expect(try value(phone, "v1") == 100_000_000)

    try phone.sql("UPDATE asset_valuations SET value_e4 = 120000000 WHERE id = 'v1'")
    try phone.stamp("2026-11-01T10:05:00Z")
    try mac.sql("DELETE FROM assets WHERE id = 'flat'")
    try mac.stamp("2026-11-01T10:09:00Z")
    _ = try mac.exchange.exchange(with: folder)
    _ = try phone.exchange.exchange(with: folder)
    _ = try mac.exchange.exchange(with: folder)

    let v1 = RecordKey(table: "asset_valuations", uuid: "v1")
    for device in [mac, phone] {
      #expect(try device.count("assets") == 0)
      #expect(try device.count("asset_valuations") == 0)
      let kept = try device.exchange.keptEdits()
      #expect(kept.map(\.key) == [v1])
      #expect(kept.first?.fields["value_e4"] == .int(120_000_000))
    }
    // The journal of changes of the phone has the edit too.
    let lines = try phone.stack.writer.read {
      try String.fetchAll(
        $0,
        sql:
          "SELECT fields FROM sync_history WHERE table_name = 'asset_valuations' AND row_key = 'v1'"
      )
    }
    #expect(lines.contains { $0.contains("120000000") })

    try phone.exchange.restoreKept(v1)
    _ = try phone.exchange.exchange(with: folder)
    _ = try mac.exchange.exchange(with: folder)
    for device in [mac, phone] {
      #expect(try device.count("assets") == 1)
      #expect(try value(device, "v1") == 120_000_000)
      #expect(try value(device, "v2") == 90_000_000)
      #expect(try device.exchange.keptEdits().isEmpty)
    }
    #expect(try mac.books() == phone.books())
  }

  /// A valuation the owner deleted on its own, in the same second as the asset after it, did
  /// not go with the asset's delete: bringing the asset back (its edit was kept) brings back
  /// the valuation the delete took along, and not that one.
  @Test func aValuationDeletedOnItsOwnStaysGoneWhenTheAssetComesBack() throws {
    let mac = try TestDevice("mac")
    let phone = try TestDevice("phone")
    let folder = InMemoryFolder()
    try mac.sql(
      """
      INSERT INTO assets (id, name, kind) VALUES ('flat', 'Synthetic flat', 'realty');
      INSERT INTO asset_valuations (id, asset_id, day, value_e4)
      VALUES ('v1', 'flat', '2026-10-01', 100000000), ('v2', 'flat', '2026-09-01', 90000000);
      """)
    try mac.stamp("2026-11-01T10:00:00Z")
    _ = try mac.exchange.exchange(with: folder)
    _ = try phone.exchange.exchange(with: folder)

    try phone.sql("UPDATE assets SET name = 'Synthetic flat, renamed' WHERE id = 'flat'")
    try phone.stamp("2026-11-01T10:05:00Z")
    // One second on the Mac: the valuation on its own, then the asset (taking the other).
    try mac.sql("DELETE FROM asset_valuations WHERE id = 'v2'")
    try mac.sql("DELETE FROM assets WHERE id = 'flat'")
    try mac.stamp("2026-11-01T10:09:00Z")
    _ = try mac.exchange.exchange(with: folder)
    _ = try phone.exchange.exchange(with: folder)
    _ = try mac.exchange.exchange(with: folder)

    let flat = RecordKey(table: "assets", uuid: "flat")
    for device in [mac, phone] {
      #expect(try device.count("assets") == 0)
      #expect(try device.count("asset_valuations") == 0)
      #expect(try device.exchange.keptEdits().map(\.key) == [flat])
      // What the delete took along is noted only until it is in a file.
      let notes = try device.stack.writer.read {
        try Int.fetchOne($0, sql: "SELECT COUNT(*) FROM sync_meta WHERE key LIKE 'cascade:%'")
      }
      #expect(notes == 0)
    }

    try phone.exchange.restoreKept(flat)
    _ = try phone.exchange.exchange(with: folder)
    _ = try mac.exchange.exchange(with: folder)
    for device in [mac, phone] {
      #expect(try device.count("assets") == 1)
      #expect(try value(device, "v1") == 100_000_000, "the delete took it along")
      #expect(try value(device, "v2") == nil, "deleted on its own, it stays deleted")
      #expect(try device.exchange.keptEdits().isEmpty)
    }
    #expect(try mac.books() == phone.books())
  }

  /// Random edits on one device and deletes on the other, exchanged in a random order: the two
  /// devices always end with the same books, and every edit a delete overruled is kept.
  @Test(arguments: [3, 17, 138, 2026])
  func randomDeletesAgainstEditsEndInTheSameBooksAndKeepEveryEdit(seed: UInt64) throws {
    var rng = SplitMixGenerator(state: seed)
    let mac = try TestDevice("mac")
    let phone = try TestDevice("phone")
    let folder = InMemoryFolder()
    let ids = (0..<8).map { "op\($0)" }
    for id in ids { try mac.insertOperation(id, note: "start \(id)") }
    try mac.stamp("2026-11-01T10:00:00Z")
    _ = try mac.exchange.exchange(with: folder)
    _ = try phone.exchange.exchange(with: folder)
    var expectedKept = Set<String>()
    for id in ids {
      let edited = Bool.random(using: &rng)
      let deleted = Bool.random(using: &rng)
      if edited { try phone.setNote(id, "phone \(id)") }
      if deleted {
        try mac.sql(
          "UPDATE transactions SET deleted_at = '2026-11-01 10:09:00.000' WHERE id = ?", [id])
      }
      if edited && deleted { expectedKept.insert(id) }
    }
    try phone.stamp("2026-11-01T10:05:00Z")
    try mac.stamp("2026-11-01T10:09:00Z")
    let order = Bool.random(using: &rng) ? [phone, mac, phone, mac] : [mac, phone, mac, phone]
    for device in order { _ = try device.exchange.exchange(with: folder) }
    #expect(try mac.books() == phone.books())
    for device in [mac, phone] {
      #expect(Set(try device.exchange.keptEdits().map(\.key.uuid)) == expectedKept)
      for id in expectedKept {
        #expect(try deletedAt(device, id) != nil)
        #expect(try device.note(id) == "phone \(id)")
      }
    }
  }
}

private struct SplitMixGenerator: RandomNumberGenerator {
  var state: UInt64
  mutating func next() -> UInt64 {
    state &+= 0x9E37_79B9_7F4A_7C15
    var z = state
    z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
    z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
    return z ^ (z >> 31)
  }
}
