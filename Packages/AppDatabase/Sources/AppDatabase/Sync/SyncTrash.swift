import AppCore
import Foundation
import GRDB

/// The foreign keys of the followed tables, read from the schema once per batch: which rows a
/// delete takes along (ON DELETE CASCADE) and which rows a row needs (any foreign key).
struct SyncCascades {
  struct Link: Hashable {
    /// The table that holds the key, and its column.
    var child: String
    var column: String
    /// The table the key names, and the column it names there (its primary key when `nil`).
    var parent: String
    var parentColumn: String?
    var cascades: Bool
  }

  private var links: [Link]?

  mutating func all(_ db: Database) throws -> [Link] {
    if let links { return links }
    var found: [Link] = []
    for table in SyncTables.followed.keys.sorted() where try db.tableExists(table) {
      for row in try Row.fetchAll(db, sql: "PRAGMA foreign_key_list(\"\(table)\")") {
        let parent: String = row["table"]
        guard SyncTables.followed[parent] != nil else { continue }
        found.append(
          Link(
            child: table, column: row["from"], parent: parent, parentColumn: row["to"],
            cascades: (row["on_delete"] as String?)?.uppercased() == "CASCADE"))
      }
    }
    links = found
    return found
  }

  /// Whether deleting `key` for good takes along, however deep, a row with a change of this
  /// device not yet in a file.
  mutating func takesPendingChange(
    _ db: Database, from key: RecordKey, upTo marker: Int64
  ) throws -> Bool {
    let cascading = try all(db).filter(\.cascades)
    var queue = [key]
    var seen = Set<RecordKey>()
    while let next = queue.popLast() {
      guard seen.insert(next).inserted else { continue }
      for link in cascading where link.parent == next.table {
        guard let childKey = SyncTables.followed[link.child],
          let value = try Self.value(db, of: next, column: link.parentColumn)
        else { continue }
        let ids = try String.fetchAll(
          db,
          sql: "SELECT \"\(childKey)\" FROM \"\(link.child)\" WHERE \"\(link.column)\" = ?",
          arguments: [value])
        for id in ids {
          let child = RecordKey(table: link.child, uuid: id)
          if try SyncBook.hasPendingChange(db, child, upTo: marker) { return true }
          queue.append(child)
        }
      }
    }
    return false
  }

  /// The value of `column` (the primary key when `nil`) in the row of `key`.
  static func value(_ db: Database, of key: RecordKey, column: String?) throws -> DatabaseValue? {
    guard let pk = SyncTables.followed[key.table] else { return nil }
    guard let column, column != pk else { return key.uuid.databaseValue }
    return try DatabaseValue.fetchOne(
      db, sql: "SELECT \"\(column)\" FROM \"\(key.table)\" WHERE \"\(pk)\" = ?",
      arguments: [key.uuid])
  }
}

/// A row another device deleted while an edit of it, made apart, was on its way: the edit is
/// kept with the deleted row and can be brought back (answer to question 138, В).
public struct SyncKeptEdit: Sendable, Hashable {
  public var key: RecordKey
  /// The delete that stands, and who made it.
  public var deletedAt: SyncInstant
  public var deletedBy: String
  /// The edit it overruled, and who made it.
  public var editedAt: SyncInstant
  public var editedBy: String
  /// The row as the edit left it.
  public var fields: [String: SyncValue]
}

public enum SyncTrashError: Error, Sendable, Equatable {
  /// The row is not deleted against a kept edit (any more).
  case nothingKept
}

extension SyncExchange {
  /// Every deleted row that holds an edit made apart from its delete, in key order.
  public func keptEdits() throws -> [SyncKeptEdit] {
    try DatabaseSyncStateStore(writer: writer).load().allRecords().compactMap { record in
      guard record.isDeleted, let kept = record.keptEdits.first else { return nil }
      return SyncKeptEdit(
        key: record.key, deletedAt: record.winner.stamp.updatedAt,
        deletedBy: record.winner.stamp.deviceId, editedAt: kept.stamp.updatedAt,
        editedBy: kept.stamp.deviceId, fields: kept.fields)
    }
  }

  /// Brings back a row deleted against a kept edit, as the edit left it — with the rows it
  /// needs that went with the same delete (an asset for its valuation), and the rows that
  /// went along with those (its other valuations), each as it last stood. The rows come back
  /// as a change of this device, later than the delete, so every device takes them back.
  public func restoreKept(_ key: RecordKey) throws {
    let state = try DatabaseSyncStateStore(writer: writer).load()
    guard let record = state.resolve(key), record.isDeleted, let kept = record.keptEdits.first
    else { throw SyncTrashError.nothingKept }
    try writer.write { db in
      try db.execute(sql: "PRAGMA defer_foreign_keys = ON")
      var cascades = SyncCascades()
      var restored = Set<RecordKey>()
      try Self.bringBack(db, key, fields: kept.fields, state, &cascades, &restored)
    }
  }

  private static func bringBack(
    _ db: Database, _ key: RecordKey, fields: [String: SyncValue], _ state: SyncState,
    _ cascades: inout SyncCascades, _ restored: inout Set<RecordKey>
  ) throws {
    guard restored.insert(key).inserted, SyncTables.followed[key.table] != nil else { return }
    var live = fields
    if live["deleted_at"] != nil { live["deleted_at"] = .null }
    let links = try cascades.all(db)
    // The rows it names first, when they are gone or deleted.
    for link in links where link.child == key.table {
      guard case .string(let value)? = live[link.column] else { continue }
      let parentPk = SyncTables.followed[link.parent]
      guard link.parentColumn == nil || link.parentColumn == parentPk else { continue }
      let parent = RecordKey(table: link.parent, uuid: value)
      let current = try SyncRows.current(db, table: parent.table, key: parent.uuid)
      let gone = current == nil || (current?["deleted_at"].map { $0 != .null } ?? false)
      guard gone, let version = lastLive(parent, state) else { continue }
      try bringBack(db, parent, fields: version, state, &cascades, &restored)
    }
    try SyncRows.write(db, table: key.table, key: key.uuid, fields: live)
    // The rows the same delete took along with it, as they last stood.
    guard let deletion = state.resolve(key)?.winner, deletion.op == .deleted else { return }
    for link in links where link.parent == key.table && link.cascades {
      for other in state.allRecords()
      where other.key.table == link.child && other.isDeleted
        && other.winner.stamp == deletion.stamp
      {
        guard let version = other.keptEdits.first?.fields ?? lastLive(other.key, state),
          version[link.column] == .string(key.uuid)
        else { continue }
        try bringBack(db, other.key, fields: version, state, &cascades, &restored)
      }
    }
  }

  /// The fields of the latest version of a row that was not a delete.
  private static func lastLive(_ key: RecordKey, _ state: SyncState) -> [String: SyncValue]? {
    state.versions(of: key).last { $0.op != .deleted && !$0.fields.isEmpty }?.fields
  }
}
