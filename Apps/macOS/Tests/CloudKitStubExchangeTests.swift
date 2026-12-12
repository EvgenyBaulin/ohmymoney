import AppCore
import AppDatabase
import XCTest

@testable import OhMyMoney

/// A stand-in for the CloudKit zone that can fail a request, lose an acknowledgement or list the
/// records in any order, as the service may.
private final class UnsteadyCloudTransport: ExchangeFileTransport, @unchecked Sendable {
  private let inner = CloudFileTestTransport()
  private let lock = NSLock()
  private var failWrites = 0
  private var loseAcknowledgements = 0
  private var generator: UInt64

  init(seed: UInt64 = 1) { generator = seed }

  /// The next `count` writes fail before anything is stored.
  func failNextWrites(_ count: Int) { lock.withLock { failWrites = count } }
  /// The next `count` writes are stored, and then reported as failed.
  func loseNextAcknowledgements(_ count: Int) { lock.withLock { loseAcknowledgements = count } }

  private func nextRandom() -> UInt64 {
    lock.withLock {
      generator &+= 0x9E37_79B9_7F4A_7C15
      var z = generator
      z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
      z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
      return z ^ (z >> 31)
    }
  }

  func files() throws -> [ExchangeFileInfo] {
    var listed = try inner.files()
    // Any order: the zone promises none.
    for index in listed.indices.reversed() where index > 0 {
      listed.swapAt(index, Int(nextRandom() % UInt64(index + 1)))
    }
    return listed
  }

  func readFile(named name: String) throws -> Data { try inner.readFile(named: name) }

  func writeFile(named name: String, data: Data, replacing: Bool) throws {
    let fail = lock.withLock { () -> Bool in
      guard failWrites > 0 else { return false }
      failWrites -= 1
      return true
    }
    if fail { throw ExchangeTransportError.unavailable }
    try inner.writeFile(named: name, data: data, replacing: replacing)
    let lose = lock.withLock { () -> Bool in
      guard loseAcknowledgements > 0 else { return false }
      loseAcknowledgements -= 1
      return true
    }
    if lose { throw ExchangeTransportError.unavailable }
  }

  var storedNames: [String] { (try? inner.files().map(\.name).sorted()) ?? [] }
  func stored(_ name: String) throws -> Data { try inner.readFile(named: name) }
}

/// The exchange through the CloudKit transport stand-in, with the app's own sealing (CryptoKit
/// and the recovery key), in both directions: retries, order, a device that starts from
/// nothing and a database made again. Runs on Mac without an account or a network.
final class CloudKitStubExchangeTests: XCTestCase {
  private let key = SyncKey(bytes: Array((0..<32).map { UInt8(($0 * 11 + 5) % 256) }))!

  private struct Device {
    var stack: DatabaseStack
    var exchange: SyncExchange
    let id: String
  }

  private func device(_ id: String, stack: DatabaseStack? = nil) throws -> Device {
    let stack = try stack ?? DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    let store = InMemorySyncKeyStore(key)
    let exchange = try SyncExchange(
      writer: stack.writer, deviceId: id, deviceName: "Synthetic \(id)",
      journalCodec: RecoveryPayloadCodec(store: store, purpose: .journal),
      snapshotCodec: RecoveryPayloadCodec(store: store, purpose: .snapshot))
    try exchange.setRecording(true)
    return Device(stack: stack, exchange: exchange, id: id)
  }

  @discardableResult
  private func save(_ note: String, amount whole: Int64, on device: Device) throws -> UUID {
    var draft = TransactionDraft(
      occurredAt: Date(timeIntervalSince1970: 1_789_000_000), amount: AmountE4(whole: whole),
      note: note)
    draft.normalizeSinglePart()
    return try TransactionRepository(writer: device.stack.writer)
      .save(try draft.materialize(timeZone: TimeZone(secondsFromGMT: 0)!)).id
  }

  /// The live operations by id, read through the CSV export (the app tests do not link GRDB).
  private func notes(_ device: Device) throws -> [String: String] {
    let file = try XCTUnwrap(
      try ExportRepository(writer: device.stack.writer).tables()
        .first { $0.fileName == "transactions.csv" })
    var out: [String: String] = [:]
    for row in try CSVReader.dictionaries(from: file.data) where (row["deleted_at"] ?? "").isEmpty {
      out[row["id"] ?? ""] = row["note"] ?? ""
    }
    return out
  }

  /// The books of a device: every row of every table that travels, as the export writes it,
  /// keyed by its id. Not the files byte for byte: their rows come in the order each database
  /// stored them, which differs between devices that received the same rows in another order.
  private func books(_ device: Device) throws -> [String: [String: [String: String]]] {
    var result: [String: [String: [String: String]]] = [:]
    for file in try ExportRepository(writer: device.stack.writer).tables() {
      let table = String(file.fileName.dropLast(4))
      guard let pk = SyncTables.followed[table] else { continue }
      var rows: [String: [String: String]] = [:]
      for row in try CSVReader.dictionaries(from: file.data) { rows[row[pk] ?? ""] = row }
      result[table] = rows
    }
    return result
  }

  /// The two books row for row; a difference names the table, the row and the column.
  private func assertSameBooks(
    _ a: Device, _ b: Device, _ label: String = "", file: StaticString = #filePath,
    line: UInt = #line
  ) throws {
    let left = try books(a)
    let right = try books(b)
    for table in Set(left.keys).union(right.keys).sorted() {
      let l = left[table] ?? [:]
      let r = right[table] ?? [:]
      for id in Set(l.keys).union(r.keys).sorted() {
        guard let lr = l[id], let rr = r[id] else {
          XCTFail(
            "\(label) \(table)/\(id) only on \(l[id] == nil ? b.id : a.id)", file: file, line: line)
          continue
        }
        for column in Set(lr.keys).union(rr.keys).sorted() where lr[column] != rr[column] {
          XCTFail(
            "\(label) \(table)/\(id).\(column): \(a.id) \(lr[column] ?? "nil"), "
              + "\(b.id) \(rr[column] ?? "nil")", file: file, line: line)
        }
      }
    }
  }

  private func setNote(_ id: UUID, _ note: String, on device: Device) throws {
    _ = try TransactionRepository(writer: device.stack.writer).modify(
      ids: [id], at: Date(timeIntervalSince1970: 1_789_003_600)
    ) { entry in
      var changed = entry
      changed.transaction.note = note
      return changed
    }
  }

  @discardableResult
  private func sync(_ device: Device, _ folder: TransportExchangeFolder) throws -> SyncOutcome {
    try device.exchange.exchange(with: folder)
  }

  /// Both directions, sealed with the app's cipher: each side's rows reach the other, nothing
  /// of them is readable in the zone, and once both have heard each other every new file is
  /// bound to its name.
  func testRowsGoBothWaysThroughTheStubSealedAndBoundToTheirNames() throws {
    let transport = UnsteadyCloudTransport(seed: 7)
    let folder = TransportExchangeFolder(transport: transport)
    let mac = try device("mac")
    let phone = try device("phone")
    try save("synthetic mac note", amount: 120, on: mac)
    try sync(mac, folder)
    try save("synthetic phone note", amount: 45, on: phone)
    try sync(phone, folder)
    try sync(mac, folder)
    try save("synthetic second mac note", amount: 7, on: mac)
    try save("synthetic second phone note", amount: 8, on: phone)
    try sync(mac, folder)
    try sync(phone, folder)
    try sync(mac, folder)
    XCTAssertEqual(try notes(mac), try notes(phone))
    XCTAssertEqual(try notes(mac).count, 4)
    try assertSameBooks(mac, phone)
    var envelopes: [String: [Int]] = [:]
    for name in transport.storedNames {
      let data = try transport.stored(name)
      XCTAssertTrue(SealedPayloadCodec.isSealed(data), name)
      XCTAssertNil(data.range(of: Data("synthetic".utf8)), name)
      if let parsed = SyncFormat.parse(fileName: name) {
        envelopes[parsed.deviceId, default: []].append(SealedPayloadCodec.envelope(of: data) ?? 0)
      }
    }
    XCTAssertEqual(envelopes["mac"]?.first, 1)
    XCTAssertEqual(envelopes["mac"]?.last, 2)
    XCTAssertEqual(envelopes["phone"]?.last, 2)
  }

  /// A request that fails, and one whose acknowledgement is lost after the zone stored the
  /// file: the exchange reports it, the change waits in the outbox, the next exchange sends it,
  /// and nothing is lost or doubled.
  func testAFailedOrUnacknowledgedWriteIsRetriedWithoutLossOrDoubles() throws {
    let transport = UnsteadyCloudTransport(seed: 11)
    let folder = TransportExchangeFolder(transport: transport)
    let mac = try device("mac")
    let phone = try device("phone")
    try save("synthetic first", amount: 10, on: mac)
    transport.failNextWrites(1)
    XCTAssertThrowsError(try sync(mac, folder))
    XCTAssertTrue(transport.storedNames.isEmpty)
    XCTAssertGreaterThan(try mac.exchange.pendingCount(), 0)
    try sync(mac, folder)
    XCTAssertEqual(try mac.exchange.pendingCount(), 0)

    try save("synthetic second", amount: 20, on: mac)
    transport.loseNextAcknowledgements(1)
    XCTAssertThrowsError(try sync(mac, folder))
    try sync(mac, folder)
    try sync(phone, folder)
    try sync(mac, folder)
    XCTAssertEqual(Set(try notes(phone).values), ["synthetic first", "synthetic second"])
    try assertSameBooks(mac, phone)
    XCTAssertTrue(try mac.exchange.conflicts().isEmpty)
    XCTAssertTrue(try phone.exchange.conflicts().isEmpty)
    // Again and again: nothing more to take.
    XCTAssertEqual(try sync(phone, folder).recordsApplied, 0)
  }

  /// Three devices, random edits, the zone listing in a different order every time: the books
  /// end the same on all of them.
  func testAnyOrderOfTheZoneListingEndsInTheSameBooks() throws {
    for seed: UInt64 in [3, 29, 2026] {
      let transport = UnsteadyCloudTransport(seed: seed)
      let folder = TransportExchangeFolder(transport: transport)
      let devices = try ["mac", "phone", "ipad"].map { try device($0) }
      var generator = seed
      func random(_ bound: UInt64) -> UInt64 {
        generator = generator &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
        return (generator >> 33) % bound
      }
      // Each device edits only its own rows, so no edit is made apart from another: the order
      // of the listing is all that varies.
      var ids: [(UUID, Int)] = []
      for round in 0..<8 {
        let author = Int(random(3))
        let id = try save(
          "synthetic \(seed)-\(round)", amount: Int64(random(9_999)) + 1, on: devices[author])
        ids.append((id, author))
        if random(2) == 0 {
          let (edited, owner) = ids[Int(random(UInt64(ids.count)))]
          try setNote(edited, "synthetic edit \(round)", on: devices[owner])
        }
        try sync(devices[Int(random(3))], folder)
      }
      for _ in 0..<2 {
        for device in devices { try sync(device, folder) }
      }
      for device in devices { XCTAssertTrue(try device.exchange.conflicts().isEmpty) }
      try assertSameBooks(devices[0], devices[1], "seed \(seed)")
      try assertSameBooks(devices[0], devices[2], "seed \(seed)")
    }
  }

  /// A device that joins with an empty database gets everything the others wrote, in both
  /// envelopes, and its first files say it reads the second.
  func testANewDeviceStartsFromNothingAndTakesEverything() throws {
    let transport = UnsteadyCloudTransport(seed: 5)
    let folder = TransportExchangeFolder(transport: transport)
    let mac = try device("mac")
    let phone = try device("phone")
    for round in 0..<3 {
      try save("synthetic mac \(round)", amount: Int64(round + 1), on: mac)
      try sync(mac, folder)
      try save("synthetic phone \(round)", amount: Int64(round + 10), on: phone)
      try sync(phone, folder)
    }
    try sync(mac, folder)
    let pad = try device("ipad")
    let outcome = try sync(pad, folder)
    XCTAssertEqual(outcome.filesDamaged, 0)
    XCTAssertEqual(outcome.filesPlainRefused, 0)
    XCTAssertEqual(try notes(pad), try notes(mac))
    XCTAssertEqual(try notes(pad).count, 6)
    try assertSameBooks(pad, mac)
  }

  /// The database of a device made again (a restore, a new install) with the same device id:
  /// it takes back its own earlier rows from the zone, and what was deleted or undone — by it or
  /// by the other device — stays so.
  func testARecreatedDatabaseGetsItsOwnRowsBackThroughTheStub() throws {
    let transport = UnsteadyCloudTransport(seed: 13)
    let folder = TransportExchangeFolder(transport: transport)
    let mac = try device("mac")
    let phone = try device("phone")
    let kept = try save("synthetic kept", amount: 100, on: mac)
    let deletedHere = try save("synthetic deleted on the mac", amount: 200, on: mac)
    let deletedThere = try save("synthetic deleted on the phone", amount: 300, on: mac)
    let theirs = try save("synthetic phone row", amount: 400, on: phone)
    try sync(mac, folder)
    try sync(phone, folder)
    _ = try TransactionRepository(writer: mac.stack.writer).softDelete(id: deletedHere, at: Date())
    _ = try TransactionRepository(writer: phone.stack.writer).softDelete(
      id: deletedThere, at: Date())
    try sync(mac, folder)
    try sync(phone, folder)
    try sync(mac, folder)

    // The Mac's database is made again from nothing; the device id stays.
    let fresh = try device("mac")
    try fresh.exchange.databaseWasReplaced()
    try sync(fresh, folder)
    try sync(fresh, folder)
    let live = try notes(fresh)
    XCTAssertEqual(live[kept.uuidString], "synthetic kept")
    XCTAssertEqual(live[theirs.uuidString], "synthetic phone row")
    XCTAssertNil(live[deletedHere.uuidString])
    XCTAssertNil(live[deletedThere.uuidString])
    XCTAssertEqual(try notes(fresh), try notes(phone))
    XCTAssertTrue(try fresh.exchange.conflicts().isEmpty)
    // And it goes on exchanging both ways.
    try save("synthetic after the restore", amount: 5, on: fresh)
    try sync(fresh, folder)
    try sync(phone, folder)
    XCTAssertEqual(try notes(fresh), try notes(phone))
  }
}
