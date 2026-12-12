import AppCore
import CoreKit
import Foundation
import GRDB

/// The challenges of the owner: a row each in `challenges`
/// (`Schema/0036_challenges_and_import_status_changes.sql`), so they travel between devices with
/// the journal of changes and go with the archive and the CSV. Before schema 36 they were one text
/// under a key of `settings` (`ChallengeBook.storageKey`), which stayed on the device; the
/// migration moved that text into rows.
public struct ChallengeRepository: Sendable {
  private let writer: any DatabaseWriter

  public init(writer: any DatabaseWriter) {
    self.writer = writer
  }

  public init(stack: DatabaseStack) {
    self.writer = stack.writer
  }

  /// The book, inside a read the caller already holds, oldest first (`sort`, then `id`). A row
  /// this build can not read is left out and stays in the table, untouched by any later save.
  static func book(_ db: Database) throws -> ChallengeBook {
    ChallengeBook(items: try stored(db).compactMap(\.challenge))
  }

  public func book() throws -> ChallengeBook {
    try writer.read { try Self.book($0) }
  }

  /// Makes the table hold `book`, in its order. Only the rows that changed are written and only
  /// the challenges gone from the book are deleted, so a screen that saves what it just read
  /// writes nothing and the journal of changes carries only what the owner changed. A row this
  /// build can not read is kept.
  public func save(_ book: ChallengeBook) throws {
    try writer.write { db in
      let current = try Self.stored(db)
      var held: [UUID: (Challenge, Int)] = [:]
      for row in current {
        if let challenge = row.challenge { held[challenge.id] = (challenge, row.sort) }
      }
      let wanted = Set(book.items.map(\.id))
      for (id, _) in held where !wanted.contains(id) {
        try db.execute(sql: "DELETE FROM challenges WHERE id = ?", arguments: [id.uuidString])
      }
      for (sort, challenge) in book.items.enumerated() {
        if let (before, place) = held[challenge.id], before == challenge, place == sort { continue }
        try Self.upsert(challenge, sort: sort, db: db)
      }
    }
  }

  /// Starts a challenge: last in the list.
  public func add(_ challenge: Challenge) throws {
    var book = try book()
    book.items.removeAll { $0.id == challenge.id }
    book.items.append(challenge)
    try save(book)
  }

  /// Changes a challenge; one that is not there is not added.
  public func update(_ challenge: Challenge) throws {
    var book = try book()
    guard let index = book.items.firstIndex(where: { $0.id == challenge.id }) else { return }
    book.items[index] = challenge
    try save(book)
  }

  /// Gives a challenge up on `day`: it stays in the list, finished.
  public func stop(_ id: UUID, on day: DateOnly) throws {
    var book = try book()
    guard let index = book.items.firstIndex(where: { $0.id == id }),
      book.items[index].stoppedOn == nil
    else { return }
    book.items[index].stoppedOn = day
    try save(book)
  }

  /// Removes a challenge from the list.
  public func remove(_ id: UUID) throws {
    var book = try book()
    book.items.removeAll { $0.id == id }
    try save(book)
  }

  // MARK: - Rows

  /// A row of `challenges` with its place, and the challenge it reads as — `nil` when this build
  /// can not read it (an id that is no UUID, a day that is no day, a list that is no list).
  struct StoredChallenge {
    var row: Row
    var sort: Int
    var challenge: Challenge?
  }

  static func stored(_ db: Database) throws -> [StoredChallenge] {
    try Row.fetchAll(db, sql: "SELECT * FROM challenges ORDER BY sort, id").map { row in
      StoredChallenge(
        row: row, sort: (try? RowMapping.optionalInteger(row, "sort")) ?? 0,
        challenge: challenge(row))
    }
  }

  /// The challenge a row holds, or `nil` when it does not read.
  static func challenge(_ row: Row) -> Challenge? {
    guard let id = RowMapping.optionalUUID(row, "id"),
      let kind: String = row["kind"],
      let start = RowMapping.day(row, "start_on"), let end = RowMapping.day(row, "end_on"),
      let created = RowMapping.day(row, "created_on"),
      let categories = ChallengeBook.strings(ofStoredList: row["category_ids"]),
      let keywords = ChallengeBook.strings(ofStoredList: row["keywords"]),
      let known = ChallengeBook.strings(ofStoredList: row["known_subscription_ids"])
    else { return nil }
    let limit: AmountE4?
    let baseline: AmountE4?
    do {
      limit = try RowMapping.optionalAmount(row, "limit_e4")
      baseline = try RowMapping.optionalAmount(row, "baseline_e4")
    } catch {
      return nil
    }
    let categoryIds = categories.compactMap(UUID.init(uuidString:))
    let subscriptionIds = known.compactMap(UUID.init(uuidString:))
    guard categoryIds.count == categories.count, subscriptionIds.count == known.count else {
      return nil
    }
    var challenge = Challenge(
      id: id, title: row["title"] ?? "", kind: .avoid, start: start, end: end,
      categoryIds: categoryIds, keywords: keywords, limit: limit, baseline: baseline,
      knownSubscriptionIds: subscriptionIds, stoppedOn: RowMapping.day(row, "stopped_on"),
      createdOn: created)
    // The kind as stored, a newer one too; and the end as stored, which the initializer would
    // move up to the start.
    challenge.kindText = kind
    challenge.end = end
    return challenge
  }

  static func upsert(_ challenge: Challenge, sort: Int, db: Database) throws {
    try db.execute(
      sql: """
        INSERT INTO challenges (
          id, title, kind, start_on, end_on, category_ids, keywords, limit_e4, baseline_e4,
          known_subscription_ids, stopped_on, created_on, sort)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(id) DO UPDATE SET
          title = excluded.title, kind = excluded.kind, start_on = excluded.start_on,
          end_on = excluded.end_on, category_ids = excluded.category_ids,
          keywords = excluded.keywords, limit_e4 = excluded.limit_e4,
          baseline_e4 = excluded.baseline_e4,
          known_subscription_ids = excluded.known_subscription_ids,
          stopped_on = excluded.stopped_on, created_on = excluded.created_on, sort = excluded.sort
        """,
      arguments: [
        challenge.id.uuidString, challenge.title, challenge.kindText, challenge.start.iso,
        challenge.end.iso, ChallengeBook.storedList(challenge.categoryIds.map(\.uuidString)),
        ChallengeBook.storedList(challenge.keywords), challenge.limit?.raw,
        challenge.baseline?.raw,
        ChallengeBook.storedList(challenge.knownSubscriptionIds.map(\.uuidString)),
        challenge.stoppedOn?.iso, challenge.createdOn.iso, sort,
      ])
  }
}
