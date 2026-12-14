import AppCore
import Foundation
import GRDB

/// What one batch of journal versions did to this database, including recovered own versions.
public struct ApplyTally: Sendable, Equatable {
  /// Rows written or deleted because a journal version was missing locally.
  public var applied = 0
  /// Rows left alone because a version of mine was made apart from theirs (the conflict list).
  public var conflicts = 0
  /// Rows put off to the next exchange: an edit of mine was not in a file yet, or the row broke
  /// a rule of this database.
  public var deferred = 0
  /// Rows of a table this build does not know.
  public var unknownTable = 0
}

/// Applies journal versions to the live database, including own versions lost in a replacement.
///
/// One transaction for the batch, foreign keys checked at its end, so a part may arrive before
/// its operation. A batch that leaves a key pointing nowhere fails as a whole and is offered
/// again; a row that breaks any other rule is put off alone. Nothing it writes is journaled
/// again: the lines the triggers wrote for these writes are removed in the same transaction.
final class DatabaseRecordApplier: RecordApplier, @unchecked Sendable {
  private let writer: any DatabaseWriter
  private let ownDeviceId: String
  private let lock = NSLock()
  private var tally = ApplyTally()

  init(writer: any DatabaseWriter, ownDeviceId: String) {
    self.writer = writer
    self.ownDeviceId = ownDeviceId
  }

  /// What the batches since the last call did.
  func takeTally() -> ApplyTally {
    lock.withLock {
      defer { tally = ApplyTally() }
      return tally
    }
  }

  func apply(_ records: [ResolvedRecord]) throws {
    guard !records.isEmpty else { return }
    let batch = try writer.write { db -> ApplyTally in
      try db.execute(sql: "PRAGMA defer_foreign_keys = ON")
      let marker = try SyncBook.maxOutboxSeq(db)
      var batch = ApplyTally()
      var identities = try SystemRowIdentity.load(db)
      try identities.learn(db, from: records)
      var cascades = SyncCascades()
      for record in Self.cardsFirst(records) {
        try SyncBook.undefer(db, record.key)
        // A system row two devices made apart is one row with two ids: the other device's
        // version is applied to the local row, and its references are pointed at it.
        let target = identities.localKey(for: record.key)
        // A row deleted against an edit made apart keeps that edit, deleted (`storedFields`).
        let fields = try identities.rewritten(db, table: record.key.table, record.storedFields)
        if target != record.key {
          try SyncBook.undefer(db, target)
          if record.isDeleted {
            // A system row is never deleted.
            continue
          }
        }
        guard SyncTables.followed[record.key.table] != nil else {
          batch.unknownTable += 1
          continue
        }
        switch record.disposition(ownDeviceId: ownDeviceId) {
        case .keepLocal:
          // A device ID survives database replacement, so only local heads prove a version is held.
          if let head = try SyncBook.head(db, target) {
            if head > record.winner.stamp { continue }
            if head == record.winner.stamp {
              let current = try SyncRows.current(db, table: target.table, key: target.uuid)
              // Same-second edits share a stamp, so only matching fields prove the winner is held.
              if current == (fields.isEmpty ? nil : fields) { continue }
            }
          }
        case .conflict:
          batch.conflicts += 1
          continue
        case .applyWinner:
          break
        }
        // An unpublished local edit must survive both foreign versions and older own versions.
        if try SyncBook.hasPendingChange(db, target, upTo: marker) {
          try SyncBook.defer_(db, record.key)
          batch.deferred += 1
          continue
        }
        // Deleting a row for good takes its dependents along (ON DELETE CASCADE). One of them
        // with an edit of mine not yet in a file waits for it: the exchange writes the edit
        // out first, and the delete comes after — the edit is then a version every device
        // keeps, not a change wiped before anyone saw it (answer to question 138).
        if fields.isEmpty,
          try cascades.takesPendingChange(db, from: target, upTo: marker)
        {
          try SyncBook.defer_(db, record.key)
          batch.deferred += 1
          continue
        }
        do {
          try db.inSavepoint {
            try SyncRows.write(
              db, table: target.table, key: target.uuid, fields: fields)
            return .commit
          }
          try SyncBook.setHead(db, target, record.winner.stamp)
          // The journal of changes keeps the other device's version, named later by the
          // exchange (`ChangeJournal.nameDevices`).
          let current = try SyncRows.current(db, table: target.table, key: target.uuid)
          if let op = ChangeHistory.op(current: current, last: try ChangeJournal.last(db, target)) {
            try ChangeJournal.append(
              db, key: target, op: op, at: record.winner.stamp.updatedAt,
              deviceId: record.winner.stamp.deviceId, deviceName: "", fields: current ?? [:])
          }
          batch.applied += 1
        } catch let error as GRDB.DatabaseError where error.resultCode == .SQLITE_CONSTRAINT {
          try SyncBook.defer_(db, record.key)
          batch.deferred += 1
        }
      }
      try db.execute(sql: "DELETE FROM sync_outbox WHERE seq > ?", arguments: [marker])
      // What this batch's deletes took along is no change of this device.
      try SyncCascadeMarks.forgetSettled(db)
      return batch
    }
    lock.withLock {
      tally.applied += batch.applied
      tally.conflicts += batch.conflicts
      tally.deferred += batch.deferred
      tally.unknownTable += batch.unknownTable
    }
  }

  /// The batch with the cards written or changed first, the rest in the order it came. The
  /// schema holds an account's main card to a card of that account (`SyncRows.write` sets it
  /// right after the account), so an account that arrives with its main card — a new device
  /// taking the books, a new account, a card turned into a credit card of its own — needs the
  /// card in place first; the card, pointing at an account not written yet, waits for the end
  /// of the batch like any other key. A deleted card keeps its place: operations that still
  /// name it let go of it later in the batch, and the schema refuses deleting a card they name.
  static func cardsFirst(_ records: [ResolvedRecord]) -> [ResolvedRecord] {
    let isCard = { (record: ResolvedRecord) in
      record.key.table == "cards" && !record.isDeleted
    }
    return records.filter(isCard) + records.filter { !isCard($0) }
  }
}
