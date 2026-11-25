import AppCore
import AppDatabase
import CloudKit
import XCTest

@testable import OhMyMoney

private final class CloudFileTestTransport: ExchangeFileTransport, @unchecked Sendable {
  private let lock = NSLock()
  private var stored: [String: Data] = [:]
  private let snapshotWritten: XCTestExpectation?

  init(snapshotWritten: XCTestExpectation? = nil) {
    self.snapshotWritten = snapshotWritten
  }

  func files() throws -> [ExchangeFileInfo] {
    lock.withLock {
      stored.keys.sorted().reversed().map { ExchangeFileInfo(name: $0, modified: Date()) }
    }
  }

  func readFile(named name: String) throws -> Data {
    try lock.withLock {
      guard let data = stored[name] else { throw ExchangeTransportError.missing }
      return data
    }
  }

  func writeFile(named name: String, data: Data, replacing: Bool) throws {
    try lock.withLock {
      if let old = stored[name], !replacing, old != data {
        throw ExchangeTransportError.fileChanged
      }
      stored[name] = data
    }
    if SyncSnapshotName.parse(name) != nil { snapshotWritten?.fulfill() }
  }
}

private final class PausedCloudTestTransport: ExchangeFileTransport, @unchecked Sendable {
  let entered: XCTestExpectation
  private let lock = NSLock()
  private let released = DispatchSemaphore(value: 0)
  private var didPause = false

  init(entered: XCTestExpectation) { self.entered = entered }

  func resume() { released.signal() }

  func files() throws -> [ExchangeFileInfo] {
    let pause = lock.withLock {
      if didPause { return false }
      didPause = true
      return true
    }
    if pause {
      entered.fulfill()
      guard released.wait(timeout: .now() + .seconds(10)) == .success else {
        throw ExchangeTransportError.unavailable
      }
    }
    return []
  }

  func readFile(named name: String) throws -> Data { throw ExchangeTransportError.missing }
  func writeFile(named name: String, data: Data, replacing: Bool) throws {}
}

@MainActor
private final class CloudAccountTestChecker: CloudKitAccountChecking {
  var available = true
  private(set) var identifiers: [String] = []

  func isAvailable(containerIdentifier: String) async -> Bool {
    identifiers.append(containerIdentifier)
    return available
  }
}

@MainActor
private final class PausedCloudAccountChecker: CloudKitAccountChecking {
  let entered: XCTestExpectation
  private var continuation: CheckedContinuation<Bool, Never>?

  init(entered: XCTestExpectation) { self.entered = entered }

  func isAvailable(containerIdentifier: String) async -> Bool {
    await withCheckedContinuation {
      continuation = $0
      entered.fulfill()
    }
  }

  func resume() {
    continuation?.resume(returning: true)
    continuation = nil
  }
}

/// Runs on Mac, iPhone and iPad without a container, entitlements, an account or network.
@MainActor
final class CloudKitTransportTests: XCTestCase {
  private let key = SyncKey(bytes: Array(0..<32))!

  private func codec(_ purpose: SyncKey.Purpose) -> RecoveryPayloadCodec {
    RecoveryPayloadCodec(store: InMemorySyncKeyStore(key), purpose: purpose)
  }

  private func saveEntry(_ note: String, in stack: DatabaseStack) throws {
    var draft = TransactionDraft(
      occurredAt: Date(timeIntervalSince1970: 1_700_000_000),
      amount: AmountE4(whole: 1), note: note)
    draft.normalizeSinglePart()
    try TransactionRepository(writer: stack.writer).save(try draft.materialize(timeZone: .current))
  }

  func testCloudKitIsOffByDefaultAndOnlyCompiledBuildsHaveADefaultContainer() throws {
    let suite = "cloudkit-disabled-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    XCTAssertNil(CloudKitSync.makeFolder(defaults: defaults))
    #if !OHMYMONEY_CLOUDKIT
      defaults.set(true, forKey: CloudKitSync.enabledKey)
      defaults.set("iCloud.synthetic.unprovisioned", forKey: CloudKitSync.containerKey)
      XCTAssertFalse(CloudKitSync.isCompiledIn)
      XCTAssertNil(CloudKitSync.makeFolder(defaults: defaults))
    #else
      XCTAssertTrue(CloudKitSync.isCompiledIn)
      defaults.set(true, forKey: CloudKitSync.enabledKey)
      XCTAssertEqual(
        CloudKitSync.containerIdentifier(defaults: defaults),
        "iCloud.io.github.EvgenyBaulin.ohmymoney")
    #endif
    defaults.set("iCloud.synthetic.override", forKey: CloudKitSync.containerKey)
    XCTAssertEqual(
      CloudKitSync.containerIdentifier(defaults: defaults), "iCloud.synthetic.override")
    defaults.set("invalid", forKey: CloudKitSync.containerKey)
    XCTAssertNil(CloudKitSync.containerIdentifier(defaults: defaults))
  }

  func testToggleVisibilityFollowsTheBuildAndHiddenSettingsNeverCheckAnAccount() async throws {
    let suite = "cloudkit-visibility-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let checker = CloudAccountTestChecker()
    let shipping = CloudKitSyncSettings(defaults: defaults, accountChecker: checker)
    XCTAssertEqual(shipping.isVisible, CloudKitSync.isCompiledIn)
    XCTAssertFalse(shipping.isEnabled)
    XCTAssertNil(defaults.object(forKey: CloudKitSync.enabledKey))

    defaults.set(true, forKey: CloudKitSync.enabledKey)
    let hidden = CloudKitSyncSettings(
      defaults: defaults, isCompiledIn: false, accountChecker: checker,
      makeFolder: {
        XCTFail("a hidden switch must not construct a transport")
        return nil
      })
    let folder = await hidden.refreshFolder()
    XCTAssertNil(folder)
    XCTAssertNil(hidden.unavailableReasonKey)
    XCTAssertTrue(checker.identifiers.isEmpty)
  }

  func testUnavailableAccountKeepsTheSwitchVisibleAndDoesNotStartExchange() async throws {
    let suite = "cloudkit-account-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let checker = CloudAccountTestChecker()
    checker.available = false
    let transport = CloudFileTestTransport()
    var made = 0
    let settings = CloudKitSyncSettings(
      defaults: defaults, isCompiledIn: true, accountChecker: checker,
      makeFolder: {
        made += 1
        return TransportExchangeFolder(transport: transport)
      })
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let exchange = try SyncExchange(
      writer: stack.writer, deviceId: "mac", deviceName: "Synthetic",
      journalCodec: codec(.journal), snapshotCodec: codec(.snapshot))
    let coordinator = SyncCoordinator(
      exchange: exchange, bookmarks: BookmarkStore(key: suite),
      defaults: defaults, cloudKit: settings)
    settings.setEnabled(true)
    await coordinator.syncNow()
    XCTAssertTrue(settings.isVisible)
    XCTAssertTrue(settings.isEnabled, "the device keeps the owner's opt-in for a later retry")
    XCTAssertEqual(settings.unavailableReasonKey, "sync.cloudKit.unavailable")
    XCTAssertFalse(coordinator.hasFolder)
    XCTAssertEqual(coordinator.status, .notConfigured)
    XCTAssertNil(coordinator.lastOutcome)
    XCTAssertEqual(made, 0)
    XCTAssertEqual(checker.identifiers, [CloudKitSync.defaultContainerIdentifier])

    checker.available = true
    await coordinator.syncNow()
    XCTAssertNil(settings.unavailableReasonKey)
    XCTAssertTrue(coordinator.hasFolder)
    XCTAssertNotNil(coordinator.lastOutcome)
    XCTAssertEqual(made, 1)

    checker.available = false
    await coordinator.syncNow()
    XCTAssertFalse(coordinator.hasFolder, "account loss removes the previously wired transport")
    XCTAssertEqual(coordinator.status, .notConfigured)
  }

  func testSwitchingRemoteFolderPreservesSentFilesAndPendingChanges() async throws {
    let suite = "cloudkit-switch-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let exchange = try SyncExchange(
      writer: stack.writer, deviceId: "mac", deviceName: "Synthetic",
      journalCodec: codec(.journal), snapshotCodec: codec(.snapshot))
    try exchange.setRecording(true)
    let coordinator = SyncCoordinator(
      exchange: exchange, bookmarks: BookmarkStore(key: suite), defaults: defaults)
    let transport = CloudFileTestTransport()
    let folder = TransportExchangeFolder(transport: transport)
    coordinator.setWiredRemoteFolder(folder, thenSync: false)
    var draft = TransactionDraft(
      occurredAt: Date(timeIntervalSince1970: 1_700_000_000),
      amount: AmountE4(whole: 1), note: "synthetic sent")
    draft.normalizeSinglePart()
    try TransactionRepository(writer: stack.writer).save(
      try draft.materialize(timeZone: .current))
    await coordinator.syncNow()
    let sent = try folder.listNames()
    XCTAssertFalse(sent.isEmpty)
    let bytes = try sent.map { try folder.read(name: $0) }

    coordinator.setWiredRemoteFolder(nil, thenSync: false)
    XCTAssertFalse(coordinator.hasFolder)
    XCTAssertEqual(coordinator.status, .notConfigured)
    draft.occurredAt = Date(timeIntervalSince1970: 1_700_000_001)
    draft.note = "synthetic waiting"
    try TransactionRepository(writer: stack.writer).save(
      try draft.materialize(timeZone: .current))
    try exchange.captureHistory()
    let pending = try exchange.pendingCount()
    XCTAssertGreaterThan(pending, 0)
    await coordinator.syncNow()
    XCTAssertEqual(try exchange.pendingCount(), pending)
    XCTAssertEqual(try folder.listNames(), sent)

    coordinator.setWiredRemoteFolder(folder, thenSync: false)
    await coordinator.syncNow()
    XCTAssertEqual(try exchange.pendingCount(), 0)
    XCTAssertGreaterThan(try folder.listNames().count, sent.count)
    XCTAssertEqual(try sent.map { try folder.read(name: $0) }, bytes)
  }

  func testChosenDriveWinsAndDisconnectUsesTheCurrentWiredFolder() async throws {
    let suite = "cloudkit-drive-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let exchange = try SyncExchange(
      writer: stack.writer, deviceId: "mac", deviceName: "Synthetic",
      journalCodec: codec(.journal), snapshotCodec: codec(.snapshot))
    let cloud = TransportExchangeFolder(transport: CloudFileTestTransport())
    let drive = TransportExchangeFolder(transport: CloudFileTestTransport())
    let coordinator = SyncCoordinator(
      exchange: exchange, bookmarks: BookmarkStore(key: suite), defaults: defaults)
    coordinator.useDrive(.dropbox, folder: drive, thenSync: false)
    try saveEntry("synthetic drive", in: stack)
    coordinator.setWiredRemoteFolder(cloud, thenSync: false)
    await coordinator.syncNow()
    XCTAssertTrue(coordinator.usesDrive)
    XCTAssertTrue(try cloud.snapshots().isEmpty)
    XCTAssertFalse(try drive.snapshots().isEmpty)
    coordinator.setWiredRemoteFolder(nil, thenSync: false)
    XCTAssertTrue(coordinator.hasFolder, "turning iCloud off leaves the drive connected")
    coordinator.useDrive(nil, thenSync: false)
    XCTAssertFalse(coordinator.hasFolder, "disconnect must not restore a stale iCloud folder")
    coordinator.setWiredRemoteFolder(cloud, thenSync: false)
    XCTAssertTrue(coordinator.hasFolder)
  }

  func testToggleStartsExchangeWithoutRelaunchAndOffRestoresTheChosenFolder() async throws {
    let suite = "cloudkit-toggle-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let path = FileManager.default.temporaryDirectory.appendingPathComponent(suite)
    try FileManager.default.createDirectory(at: path, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: path) }
    var bookmarks = BookmarkStore(key: suite)
    bookmarks.startAccess = { _ in true }
    defer { bookmarks.clear() }
    let written = expectation(description: "toggle starts remote exchange")
    let folder = TransportExchangeFolder(
      transport: CloudFileTestTransport(snapshotWritten: written))
    let settings = CloudKitSyncSettings(
      defaults: defaults, isCompiledIn: true, accountChecker: CloudAccountTestChecker(),
      makeFolder: { folder })
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let exchange = try SyncExchange(
      writer: stack.writer, deviceId: "mac", deviceName: "Synthetic",
      journalCodec: codec(.journal), snapshotCodec: codec(.snapshot))
    let coordinator = SyncCoordinator(
      exchange: exchange, bookmarks: bookmarks, defaults: defaults, cloudKit: settings)
    XCTAssertEqual(coordinator.choose(folder: path, thenSync: false), .accepted)
    try saveEntry("synthetic cloud", in: stack)
    coordinator.setCloudKitEnabled(true)
    await fulfillment(of: [written], timeout: 5)
    let deadline = Date().addingTimeInterval(5)
    while coordinator.isUsingPayloadKey, Date() < deadline {
      try await Task.sleep(for: .milliseconds(10))
    }
    XCTAssertFalse(coordinator.isUsingPayloadKey)
    XCTAssertTrue(defaults.bool(forKey: CloudKitSync.enabledKey))
    XCTAssertTrue(coordinator.hasFolder)
    coordinator.setCloudKitEnabled(false)
    XCTAssertFalse(settings.isEnabled)
    XCTAssertFalse(defaults.bool(forKey: CloudKitSync.enabledKey))
    XCTAssertTrue(coordinator.hasFolder, "the bookmark is still chosen when iCloud is off")
    XCTAssertNotNil(coordinator.folderName)
    try saveEntry("synthetic local", in: stack)
    await coordinator.syncNow()
    XCTAssertFalse(try DirectoryJournalFolder(url: path).listNames().isEmpty)
    await coordinator.stop()
  }

  func testDisablingWhileAccountCheckWaitsCannotWireTheLateResult() async throws {
    let suite = "cloudkit-late-account-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let entered = expectation(description: "account check started")
    let checker = PausedCloudAccountChecker(entered: entered)
    let settings = CloudKitSyncSettings(
      defaults: defaults, isCompiledIn: true, accountChecker: checker,
      makeFolder: {
        XCTFail("a late account answer must not start the transport")
        return nil
      })
    settings.setEnabled(true)
    let checking = Task { await settings.refreshFolder() }
    await fulfillment(of: [entered], timeout: 5)
    settings.setEnabled(false)
    checker.resume()
    let folder = await checking.value
    XCTAssertNil(folder)
    XCTAssertFalse(settings.isEnabled)
  }

  func testSwitchingOffDuringAnExchangeFinishesSafelyAndKeepsTheNewStatus() async throws {
    let suite = "cloudkit-inflight-switch-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let entered = expectation(description: "remote exchange started")
    let transport = PausedCloudTestTransport(entered: entered)
    let coordinator = SyncCoordinator(
      exchange: try SyncExchange(writer: stack.writer, deviceId: "mac", deviceName: "Synthetic"),
      bookmarks: BookmarkStore(key: suite), defaults: defaults,
      remoteFolder: TransportExchangeFolder(transport: transport))
    let running = Task { await coordinator.syncNow() }
    await fulfillment(of: [entered], timeout: 5)
    coordinator.setWiredRemoteFolder(nil, thenSync: false)
    XCTAssertFalse(coordinator.hasFolder)
    transport.resume()
    await running.value
    XCTAssertNotNil(coordinator.lastOutcome)
    XCTAssertEqual(coordinator.status, .notConfigured)
    await coordinator.stop()
  }

  func testCloudKitSettingsTextsExistInEnglishAndRussian() {
    for code in ["en", "ru"] {
      let bundle = Bundle.main.path(forResource: code, ofType: "lproj").flatMap(Bundle.init(path:))
      for key in ["sync.cloudKit.enabled", "sync.cloudKit.note", "sync.cloudKit.unavailable"] {
        let text = (bundle ?? .main).localizedString(forKey: key, value: "", table: "Sync")
        XCTAssertFalse(text.isEmpty)
        XCTAssertNotEqual(text, key, "\(key) in \(code)")
      }
    }
  }

  func testWireRecordContainsOnlyTheEnvelopeAndIdentifiers() throws {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: directory) }
    let file = directory.appendingPathComponent("payload")
    let plain = Data("{\"note\":\"synthetic private note\"}".utf8)
    let sealed = try codec(.journal).encode(plain)
    try sealed.write(to: file)
    let record = CKRecord(
      recordType: CloudKitExchangeSchema.recordType,
      recordID: CKRecord.ID(
        recordName: SyncFormat.fileName(deviceId: "mac", sequence: 0),
        zoneID: CKRecordZone.ID(
          zoneName: CloudKitExchangeSchema.zoneName, ownerName: CKCurrentUserDefaultName)))
    record[CloudKitExchangeSchema.versionKey] = NSNumber(value: CloudKitExchangeSchema.version)
    record[CloudKitExchangeSchema.kindKey] = "journal" as NSString
    record[CloudKitExchangeSchema.payloadKey] = CKAsset(fileURL: file)
    XCTAssertEqual(
      Set(record.allKeys()),
      Set([
        CloudKitExchangeSchema.versionKey, CloudKitExchangeSchema.kindKey,
        CloudKitExchangeSchema.payloadKey,
      ]))
    XCTAssertEqual(try CloudKitExchangeSchema.payload(of: record), sealed)
    XCTAssertEqual(try codec(.journal).decode(sealed), plain)
    XCTAssertNil(sealed.range(of: Data("synthetic private note".utf8)))
    XCTAssertThrowsError(try codec(.snapshot).decode(sealed))
    record[CloudKitExchangeSchema.versionKey] = NSNumber(value: 2)
    XCTAssertThrowsError(try CloudKitExchangeSchema.payload(of: record))
    record[CloudKitExchangeSchema.versionKey] = NSNumber(value: 1.5)
    XCTAssertThrowsError(try CloudKitExchangeSchema.payload(of: record))
    record[CloudKitExchangeSchema.versionKey] = NSNumber(value: 1)
    record[CloudKitExchangeSchema.kindKey] = "snapshot" as NSString
    XCTAssertThrowsError(try CloudKitExchangeSchema.payload(of: record))
    record[CloudKitExchangeSchema.kindKey] = "journal" as NSString
    try plain.write(to: file)
    XCTAssertThrowsError(try CloudKitExchangeSchema.payload(of: record))
    for name in ["finance.sqlite", "finance.sqlite-wal", "finance.sqlite-shm", "../payload"] {
      XCTAssertThrowsError(try CloudKitExchangeSchema.kind(for: name))
    }
  }

  func testCoordinatorUsesTheRemoteFolderWithRealEncryptionAndNoBookmark() async throws {
    let mac = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    let phone = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer {
      try? mac.close()
      try? phone.close()
    }
    let suite = "cloudkit-coordinator-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let transport = CloudFileTestTransport()
    let folder = TransportExchangeFolder(transport: transport)
    func coordinator(_ stack: DatabaseStack, id: String) throws -> SyncCoordinator {
      let exchange = try SyncExchange(
        writer: stack.writer, deviceId: id, deviceName: "Synthetic",
        journalCodec: codec(.journal), snapshotCodec: codec(.snapshot))
      try exchange.setRecording(true)
      return SyncCoordinator(
        exchange: exchange, bookmarks: BookmarkStore(key: "cloudkit-bookmark-\(suite)-\(id)"),
        defaults: defaults, snapshotCodec: codec(.snapshot), remoteFolder: folder)
    }
    let sender = try coordinator(mac, id: "mac")
    let receiver = try coordinator(phone, id: "phone")
    var draft = TransactionDraft(
      occurredAt: Date(timeIntervalSince1970: 1_789_000_000),
      amount: AmountE4(whole: 1), note: "synthetic encrypted note")
    draft.normalizeSinglePart()
    let saved = try TransactionRepository(writer: mac.writer).save(try draft.materialize())
    XCTAssertTrue(sender.hasFolder)
    XCTAssertNil(sender.folderName)
    await sender.syncNow()
    XCTAssertNotNil(sender.lastOutcome)
    XCTAssertTrue(sender.lastOutcome?.snapshotWritten == true)
    await receiver.syncNow()
    XCTAssertNotNil(receiver.lastOutcome)
    XCTAssertEqual(
      try TransactionRepository(writer: phone.writer).entry(id: saved.id)?.transaction.note,
      "synthetic encrypted note")
    await receiver.syncNow()
    XCTAssertEqual(receiver.lastOutcome?.recordsApplied, 0)
    for info in try transport.files() {
      let stored = try transport.readFile(named: info.name)
      XCTAssertTrue(SealedPayloadCodec.isSealed(stored))
      XCTAssertNil(stored.range(of: Data("synthetic encrypted note".utf8)))
    }
    let snapshot = try XCTUnwrap(SyncSnapshots.newest(in: folder))
    let verified = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
    defer { try? FileManager.default.removeItem(at: verified) }
    try SyncSnapshots.fetchVerified(
      snapshot, from: folder, to: verified, schema: BundleSchemaSource(bundle: .main),
      codec: codec(.snapshot))
    XCTAssertEqual(
      try DatabaseStack.check(fileAt: verified, schema: BundleSchemaSource(bundle: .main)), .sound)
  }

  func testCancelledShutdownStillWaitsForTheRemoteExchangeBeforeClosingTheDatabase() async throws {
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let suite = "cloudkit-shutdown-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let entered = expectation(description: "remote request started")
    let transport = PausedCloudTestTransport(entered: entered)
    let coordinator = SyncCoordinator(
      exchange: try SyncExchange(writer: stack.writer, deviceId: "mac", deviceName: "Synthetic"),
      defaults: defaults, remoteFolder: TransportExchangeFolder(transport: transport))
    let running = Task { await coordinator.syncNow() }
    await fulfillment(of: [entered], timeout: 5)
    let stopping = expectation(description: "shutdown started")
    var didStop = false
    let shutdown = Task {
      stopping.fulfill()
      await coordinator.stop()
      didStop = true
    }
    shutdown.cancel()
    await fulfillment(of: [stopping], timeout: 5)
    XCTAssertFalse(didStop, "the database must stay open while the remote call waits")
    transport.resume()
    await running.value
    await shutdown.value
    XCTAssertTrue(didStop)
    XCTAssertNotNil(coordinator.lastOutcome)
  }
}
