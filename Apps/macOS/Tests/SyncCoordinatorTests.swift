import AppCore
import AppDatabase
import XCTest

@testable import OhMyMoney

@MainActor
final class SyncCoordinatorTests: XCTestCase {
  private final class Notes: SyncNotifying {
    var counts: [Int] = []
    func conflictsAppeared(count: Int, title: String, body: String) { counts.append(count) }
  }

  private func coordinator(
    _ stack: DatabaseStack, id: String, defaults: UserDefaults,
    folder: TransportExchangeFolder? = nil, notes: Notes = Notes()
  ) throws -> SyncCoordinator {
    let key = try XCTUnwrap(SyncKey(bytes: Array(0..<32)))
    let store = InMemorySyncKeyStore(key)
    let exchange = try SyncExchange(
      writer: stack.writer, deviceId: id, deviceName: id,
      journalCodec: RecoveryPayloadCodec(store: store, purpose: .journal),
      snapshotCodec: RecoveryPayloadCodec(store: store, purpose: .snapshot))
    try exchange.setRecording(true)
    return SyncCoordinator(
      exchange: exchange, notifier: notes, defaults: defaults,
      snapshotCodec: RecoveryPayloadCodec(store: store, purpose: .snapshot), remoteFolder: folder)
  }

  private func entry(_ note: String) throws -> TransactionEntry {
    var draft = TransactionDraft(
      kind: .expense, occurredAt: Date(timeIntervalSince1970: 1_789_000_000),
      amount: AmountE4(whole: 250), note: note)
    draft.normalizeSinglePart()
    return try draft.materialize()
  }

  private func setNote(_ note: String, id: UUID, stack: DatabaseStack) throws {
    let repository = TransactionRepository(writer: stack.writer)
    var entry = try XCTUnwrap(try repository.entry(id: id))
    entry.transaction.note = note
    try repository.save(entry)
  }

  func testNoTransportKeepsChangesLocalAndReconnectSendsThem() async throws {
    let suite = "sync-local-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let sync = try coordinator(stack, id: "mac", defaults: defaults)
    try TransactionRepository(writer: stack.writer).save(try entry("synthetic"))
    await sync.syncNow()
    XCTAssertEqual(sync.status, .notConfigured)
    XCTAssertFalse(sync.hasTransport)
    XCTAssertGreaterThan(try XCTUnwrap(sync.exchange).pendingCount(), 0)
    let folder = TransportExchangeFolder(transport: CloudFileTestTransport())
    sync.setWiredRemoteFolder(folder, thenSync: false)
    await sync.syncNow()
    XCTAssertEqual(try sync.exchange?.pendingCount(), 0)
    XCTAssertFalse(try folder.listNames().isEmpty)
    XCTAssertEqual(sync.lastOutcome?.snapshotWritten, true)
    sync.setWiredRemoteFolder(nil, thenSync: false)
    XCTAssertEqual(sync.status, .notConfigured)
    XCTAssertFalse(sync.hasTransport)
  }

  func testConflictsAreAnnouncedAndTheChoiceReachesTheOtherDevice() async throws {
    let suite = "sync-conflicts-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let mac = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    let phone = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? mac.close(); try? phone.close() }
    let folder = TransportExchangeFolder(transport: CloudFileTestTransport())
    let notes = Notes()
    let sender = try coordinator(mac, id: "mac", defaults: defaults, folder: folder, notes: notes)
    let receiver = try coordinator(phone, id: "phone", defaults: defaults, folder: folder)
    let saved = try TransactionRepository(writer: mac.writer).save(try entry("synthetic"))
    await sender.syncNow()
    await receiver.syncNow()
    try setNote("synthetic mac", id: saved.id, stack: mac)
    try setNote("synthetic phone", id: saved.id, stack: phone)
    await receiver.syncNow()
    await sender.syncNow()
    let conflict = try XCTUnwrap(sender.conflicts.first)
    XCTAssertEqual(notes.counts, [1])
    await sender.keepMine(conflict)
    await receiver.syncNow()
    XCTAssertTrue(sender.conflicts.isEmpty)
    XCTAssertTrue(receiver.conflicts.isEmpty)
    XCTAssertEqual(
      try TransactionRepository(writer: phone.writer).entry(id: saved.id)?.transaction.note,
      "synthetic mac")
  }

  func testReplacementIsSeededAndItsMarksAreCleared() async throws {
    let suite = "sync-replaced-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let folder = TransportExchangeFolder(transport: CloudFileTestTransport())
    let sync = try coordinator(stack, id: "mac", defaults: defaults, folder: folder)
    await sync.syncNow()
    try TransactionRepository(writer: stack.writer).save(try entry("synthetic restored"))
    defaults.set(true, forKey: SyncWiring.replacedKey)
    await sync.syncNow()
    XCTAssertNil(defaults.object(forKey: SyncWiring.replacedKey))
    XCTAssertNil(defaults.object(forKey: SyncWiring.bootstrapKey))
    XCTAssertEqual(try sync.exchange?.pendingCount(), 0)
    XCTAssertGreaterThan(sync.lastOutcome?.entriesWritten ?? 0, 0)
  }

  func testADataSetNeverExchanges() async {
    let sync = SyncCoordinator(exchange: nil, notifier: Notes())
    await sync.syncNow()
    XCTAssertFalse(sync.isAvailable)
    XCTAssertEqual(sync.status, .notConfigured)
    XCTAssertTrue(sync.conflicts.isEmpty)
  }
}
