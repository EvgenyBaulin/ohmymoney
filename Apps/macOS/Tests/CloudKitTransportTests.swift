import AppCore
import AppDatabase
import CloudKit
import XCTest

@testable import OhMyMoney

final class CloudFileTestTransport: ExchangeFileTransport, @unchecked Sendable {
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
  var errorCode: CKError.Code?
  private(set) var identifiers: [String] = []

  func isAvailable(containerIdentifier: String) async throws -> Bool {
    identifiers.append(containerIdentifier)
    if let errorCode { throw CKError(errorCode) }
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

  func testCloudKitDefaultsOffAndUnsupportedBuildsNeverConstructATransport() throws {
    let suite = "cloudkit-disabled-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    XCTAssertFalse(CloudKitSync.isEnabled(defaults: defaults))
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

  func testNeverSetIsOffWithoutCheckingAnAccount() async throws {
    let suite = "cloudkit-never-set-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let checker = CloudAccountTestChecker()
    let settings = CloudKitSyncSettings(
      defaults: defaults, isCompiledIn: true, accountChecker: checker,
      makeFolder: {
        XCTFail("sync is off until explicitly enabled"); return nil
      })
    XCTAssertFalse(settings.isEnabled)
    XCTAssertFalse(CloudKitSync.isEnabled(defaults: defaults))
    let folder = await settings.refreshFolder()
    XCTAssertNil(folder)
    XCTAssertTrue(checker.identifiers.isEmpty)
    XCTAssertNil(defaults.object(forKey: CloudKitSync.enabledKey))
  }

  func testStoredTrueStaysOn() async throws {
    let suite = "cloudkit-opt-in-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    defaults.set(true, forKey: CloudKitSync.enabledKey)
    let checker = CloudAccountTestChecker()
    let expected = TransportExchangeFolder(transport: CloudFileTestTransport())
    let settings = CloudKitSyncSettings(
      defaults: defaults, isCompiledIn: true, accountChecker: checker, makeFolder: { expected })
    XCTAssertTrue(settings.isEnabled)
    XCTAssertTrue(CloudKitSync.isEnabled(defaults: defaults))
    let folder = await settings.refreshFolder()
    XCTAssertTrue(folder === expected)
    XCTAssertEqual(checker.identifiers, [CloudKitSync.defaultContainerIdentifier])
    XCTAssertTrue(defaults.bool(forKey: CloudKitSync.enabledKey))
  }

  func testStoredFalseStaysFalseWithoutCheckingTheAccount() async throws {
    let suite = "cloudkit-opt-out-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    defaults.set(false, forKey: CloudKitSync.enabledKey)
    let checker = CloudAccountTestChecker()
    let settings = CloudKitSyncSettings(
      defaults: defaults, isCompiledIn: true, accountChecker: checker,
      makeFolder: {
        XCTFail("an opt-out must not create a transport"); return nil
      })
    XCTAssertFalse(settings.isEnabled)
    XCTAssertFalse(CloudKitSync.isEnabled(defaults: defaults))
    let folder = await settings.refreshFolder()
    XCTAssertNil(folder)
    XCTAssertTrue(checker.identifiers.isEmpty)
    XCTAssertNil(CloudKitSync.makeFolder(defaults: defaults))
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
      exchange: exchange, defaults: defaults, cloudKit: settings,
      keyStore: InMemorySyncKeyStore(key))
    settings.setEnabled(true)
    await coordinator.syncNow()
    XCTAssertTrue(settings.isVisible)
    XCTAssertTrue(settings.isEnabled, "the device keeps the owner's opt-in for a later retry")
    XCTAssertEqual(settings.unavailableReasonKey, "sync.cloudKit.error.notSignedIn")
    XCTAssertFalse(coordinator.hasTransport)
    XCTAssertEqual(coordinator.status, .cloudKitFailed(.notSignedIn))
    XCTAssertNil(coordinator.lastOutcome)
    XCTAssertEqual(made, 0)
    XCTAssertEqual(checker.identifiers, [CloudKitSync.defaultContainerIdentifier])

    checker.available = true
    await coordinator.syncNow()
    XCTAssertNil(settings.unavailableReasonKey)
    XCTAssertTrue(coordinator.hasTransport)
    XCTAssertNotNil(coordinator.lastOutcome)
    XCTAssertEqual(made, 1)

    checker.available = false
    await coordinator.syncNow()
    XCTAssertFalse(coordinator.hasTransport, "account loss removes the previously wired transport")
    XCTAssertEqual(coordinator.status, .cloudKitFailed(.notSignedIn))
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
      exchange: exchange, defaults: defaults)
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
    XCTAssertFalse(coordinator.hasTransport)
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

  func testToggleStartsExchangeWithoutRelaunchAndOffRemovesTheTransport() async throws {
    let suite = "cloudkit-toggle-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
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
      exchange: exchange, defaults: defaults, cloudKit: settings,
      keyStore: InMemorySyncKeyStore(key))
    try saveEntry("synthetic cloud", in: stack)
    coordinator.setCloudKitEnabled(true)
    await fulfillment(of: [written], timeout: 5)
    let deadline = Date().addingTimeInterval(5)
    while coordinator.isUsingPayloadKey, Date() < deadline {
      try await Task.sleep(for: .milliseconds(10))
    }
    XCTAssertFalse(coordinator.isUsingPayloadKey)
    XCTAssertTrue(defaults.bool(forKey: CloudKitSync.enabledKey))
    XCTAssertTrue(coordinator.hasTransport)
    coordinator.setCloudKitEnabled(false)
    XCTAssertFalse(settings.isEnabled)
    XCTAssertFalse(defaults.bool(forKey: CloudKitSync.enabledKey))
    XCTAssertFalse(coordinator.hasTransport)
    try saveEntry("synthetic pending", in: stack)
    await coordinator.syncNow()
    XCTAssertEqual(coordinator.status, .notConfigured)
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
      defaults: defaults,
      remoteFolder: TransportExchangeFolder(transport: transport))
    let running = Task { await coordinator.syncNow() }
    await fulfillment(of: [entered], timeout: 5)
    coordinator.setWiredRemoteFolder(nil, thenSync: false)
    XCTAssertFalse(coordinator.hasTransport)
    transport.resume()
    await running.value
    XCTAssertNotNil(coordinator.lastOutcome)
    XCTAssertEqual(coordinator.status, .notConfigured)
    await coordinator.stop()
  }

  func testCloudKitSettingsTextsExistInEnglishAndRussian() {
    for code in ["en", "ru"] {
      let bundle = Bundle.main.path(forResource: code, ofType: "lproj").flatMap(Bundle.init(path:))
      for key in [
        "sync.cloudKit.enabled", "sync.cloudKit.note", "sync.key.required",
        "sync.key.unavailable", "sync.key.recoveryHint",
      ]
        + CloudKitFailure.Reason.allCases.map(\.messageKey)
      {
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
        exchange: exchange,
        defaults: defaults, snapshotCodec: codec(.snapshot), remoteFolder: folder)
    }
    let sender = try coordinator(mac, id: "mac")
    let receiver = try coordinator(phone, id: "phone")
    var draft = TransactionDraft(
      occurredAt: Date(timeIntervalSince1970: 1_789_000_000),
      amount: AmountE4(whole: 1), note: "synthetic encrypted note")
    draft.normalizeSinglePart()
    let saved = try TransactionRepository(writer: mac.writer).save(try draft.materialize())
    XCTAssertTrue(sender.hasTransport)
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

private final class ListedCloudRecord: CKRecord, @unchecked Sendable {
  override var modificationDate: Date? { Date(timeIntervalSince1970: 1_700_000_000) }
}

private struct FailingCloudTransport: ExchangeFileTransport {
  enum Phase: Sendable, Equatable { case listing, journal, snapshot }
  let phase: Phase
  let reason: CloudKitFailure.Reason

  func files() throws -> [ExchangeFileInfo] {
    if phase == .listing { throw CloudKitFailure(reason: reason) }
    return []
  }
  func readFile(named name: String) throws -> Data { throw ExchangeTransportError.missing }
  func writeFile(named name: String, data: Data, replacing: Bool) throws {
    if phase == .journal || (phase == .snapshot && replacing) {
      throw CloudKitFailure(reason: reason)
    }
  }
}

extension CloudKitTransportTests {
  private var zoneID: CKRecordZone.ID {
    CKRecordZone.ID(zoneName: CloudKitExchangeSchema.zoneName, ownerName: CKCurrentUserDefaultName)
  }

  private func listedRecord(_ name: String) throws -> CKRecord {
    let record = ListedCloudRecord(
      recordType: CloudKitExchangeSchema.recordType,
      recordID: CKRecord.ID(recordName: name, zoneID: zoneID))
    record[CloudKitExchangeSchema.versionKey] = NSNumber(value: CloudKitExchangeSchema.version)
    record[CloudKitExchangeSchema.kindKey] = try CloudKitExchangeSchema.kind(for: name) as NSString
    return record
  }

  func testZoneListingStartsAtTheBeginningFetchesAllPagesAndAppliesDeletions() throws {
    let first = try listedRecord(SyncFormat.fileName(deviceId: "mac", sequence: 0))
    let next = try listedRecord(SyncFormat.fileName(deviceId: "mac", sequence: 1))
    let snapshot = try listedRecord(SyncSnapshotName.fileName(deviceId: "mac"))
    let files = try CloudKitZoneListing.files(in: zoneID) { operation in
      XCTAssertEqual(operation.recordZoneIDs, [zoneID])
      let configuration = operation.configurationsByRecordZoneID?[zoneID]
      XCTAssertNil(configuration?.previousServerChangeToken)
      XCTAssertEqual(
        configuration?.desiredKeys,
        [
          CloudKitExchangeSchema.versionKey, CloudKitExchangeSchema.kindKey,
        ])
      XCTAssertTrue(operation.fetchAllChanges)
      operation.recordWasChangedBlock?(first.recordID, .success(first))
      // The SDK drives subsequent pages while fetchAllChanges remains enabled.
      operation.recordWasChangedBlock?(next.recordID, .success(next))
      operation.recordWasChangedBlock?(snapshot.recordID, .success(snapshot))
      operation.recordWasChangedBlock?(next.recordID, .success(next))
      operation.recordWithIDWasDeletedBlock?(first.recordID, CloudKitExchangeSchema.recordType)
      operation.fetchRecordZoneChangesResultBlock?(.success(()))
    }
    XCTAssertEqual(
      files.map(\.name), [next.recordID.recordName, snapshot.recordID.recordName].sorted())
    XCTAssertEqual(files.count, 2)
    XCTAssertTrue(files.allSatisfy { $0.modified == Date(timeIntervalSince1970: 1_700_000_000) })
  }

  func testZoneListingRejectsEveryMalformedRecordInsteadOfReturningAPartialList() throws {
    let valid = try listedRecord(SyncFormat.fileName(deviceId: "mac", sequence: 0))
    let badVersion = try listedRecord(SyncFormat.fileName(deviceId: "mac", sequence: 1))
    badVersion[CloudKitExchangeSchema.versionKey] = NSNumber(value: 99)
    let badKind = try listedRecord(SyncFormat.fileName(deviceId: "mac", sequence: 2))
    badKind[CloudKitExchangeSchema.kindKey] = "snapshot" as NSString
    let noDate = CKRecord(recordType: CloudKitExchangeSchema.recordType, recordID: valid.recordID)
    noDate[CloudKitExchangeSchema.versionKey] = NSNumber(value: CloudKitExchangeSchema.version)
    noDate[CloudKitExchangeSchema.kindKey] = "journal" as NSString
    let foreignType = ListedCloudRecord(recordType: "Foreign", recordID: valid.recordID)
    let foreignZone = ListedCloudRecord(
      recordType: CloudKitExchangeSchema.recordType,
      recordID: CKRecord.ID(
        recordName: valid.recordID.recordName,
        zoneID: CKRecordZone.ID(zoneName: "Foreign", ownerName: CKCurrentUserDefaultName)))
    for invalid in [badVersion, badKind, noDate, foreignType, foreignZone] {
      XCTAssertThrowsError(
        try CloudKitZoneListing.files(in: zoneID) { operation in
          operation.recordWasChangedBlock?(valid.recordID, .success(valid))
          operation.recordWasChangedBlock?(invalid.recordID, .success(invalid))
          operation.fetchRecordZoneChangesResultBlock?(.success(()))
        }
      ) {
        XCTAssertEqual($0 as? ExchangeTransportError, .malformed)
      }
    }
  }

  func testZoneAndRecordFailuresNeverReturnAPartialListing() throws {
    let record = try listedRecord(SyncFormat.fileName(deviceId: "mac", sequence: 0))
    for perRecord in [false, true] {
      XCTAssertThrowsError(
        try CloudKitZoneListing.files(in: zoneID) { operation in
          operation.recordWasChangedBlock?(record.recordID, .success(record))
          if perRecord {
            operation.recordWasChangedBlock?(record.recordID, .failure(CKError(.quotaExceeded)))
          } else {
            operation.recordZoneFetchResultBlock?(zoneID, .failure(CKError(.quotaExceeded)))
          }
          operation.fetchRecordZoneChangesResultBlock?(.failure(CKError(.partialFailure)))
        }
      ) {
        XCTAssertEqual(CloudKitFailure.sanitized($0).reason, .quota)
      }
    }
  }

  func testCloudKitErrorsHaveFixedReasonsWithoutServerText() {
    let cases: [(CKError.Code, CloudKitFailure.Reason)] = [
      (.notAuthenticated, .notSignedIn), (.quotaExceeded, .quota),
      (.networkFailure, .network), (.networkUnavailable, .network),
      (.permissionFailure, .notPermitted), (.missingEntitlement, .notPermitted),
      (.internalError, .other),
    ]
    for (code, reason) in cases {
      let error = CKError(code, userInfo: [NSLocalizedDescriptionKey: "synthetic private data"])
      let failure = CloudKitFailure.sanitized(error)
      XCTAssertEqual(failure, CloudKitFailure(reason: reason))
      XCTAssertFalse(String(describing: failure).contains("synthetic private data"))
    }
  }

  func testPartialCloudKitFailureKeepsTheUnderlyingReason() {
    let error = CKError(
      .partialFailure,
      userInfo: [
        CKPartialErrorsByItemIDKey: ["synthetic-private-name": CKError(.quotaExceeded)]
      ])
    XCTAssertEqual(CloudKitFailure.sanitized(error), CloudKitFailure(reason: .quota))
  }

  func testAccountCheckErrorsShowTheirCloudKitReasonAndCanBeRetried() async throws {
    let suite = "cloudkit-account-errors-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let checker = CloudAccountTestChecker()
    let settings = CloudKitSyncSettings(
      defaults: defaults, isCompiledIn: true, accountChecker: checker,
      makeFolder: { TransportExchangeFolder(transport: CloudFileTestTransport()) })
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let coordinator = SyncCoordinator(
      exchange: try SyncExchange(writer: stack.writer, deviceId: "mac", deviceName: "Synthetic"),
      defaults: defaults, cloudKit: settings, keyStore: InMemorySyncKeyStore(key))
    settings.setEnabled(true)
    for (code, reason) in [
      (CKError.Code.networkFailure, CloudKitFailure.Reason.network),
      (.permissionFailure, .notPermitted),
    ] {
      checker.errorCode = code
      await coordinator.lookForSnapshot()
      XCTAssertEqual(coordinator.status, .cloudKitFailed(reason))
      await coordinator.syncNow()
      XCTAssertEqual(coordinator.status, .cloudKitFailed(reason))
      XCTAssertEqual(settings.unavailableReason, reason)
      XCTAssertFalse(coordinator.hasTransport)
    }
    checker.errorCode = nil
    await coordinator.retry()
    XCTAssertTrue(coordinator.hasTransport)
    XCTAssertNil(settings.unavailableReason)
    guard case .synced = coordinator.status else { return XCTFail("retry did not finish") }
  }

  func testCloudKitFailureReasonSurvivesPreparationJournalAndSnapshotFailures() async throws {
    for phase in [FailingCloudTransport.Phase.listing, .journal, .snapshot] {
      let suite = "cloudkit-reasons-\(UUID().uuidString)"
      let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
      defer { defaults.removePersistentDomain(forName: suite) }
      let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
      defer { try? stack.close() }
      let exchange = try SyncExchange(
        writer: stack.writer, deviceId: "mac", deviceName: "Synthetic",
        journalCodec: codec(.journal), snapshotCodec: codec(.snapshot))
      try exchange.setRecording(true)
      try saveEntry("synthetic", in: stack)
      let folder = TransportExchangeFolder(
        transport: FailingCloudTransport(phase: phase, reason: .quota))
      let coordinator = SyncCoordinator(
        exchange: exchange, defaults: defaults, remoteFolder: folder)
      await coordinator.syncNow()
      XCTAssertEqual(coordinator.status, .cloudKitFailed(.quota))
      XCTAssertTrue(coordinator.status.offersRetry)
      if phase != .snapshot { XCTAssertGreaterThan(try exchange.pendingCount(), 0) }
    }
  }

  func testUnsupportedBuildHasNoSyncSettingsEvenWithALocalExchange() throws {
    let suite = "cloudkit-no-ui-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let settings = CloudKitSyncSettings(defaults: defaults, isCompiledIn: false)
    let coordinator = SyncCoordinator(
      exchange: try SyncExchange(writer: stack.writer, deviceId: "mac", deviceName: "Synthetic"),
      defaults: defaults, cloudKit: settings)
    XCTAssertFalse(SyncSettingsView.isVisible(coordinator))
    XCTAssertFalse(coordinator.hasTransport)
  }
}

private final class KeySetupTestStore: SyncKeyStoring, @unchecked Sendable {
  enum Failure: Error { case unavailable }
  private let lock = NSLock()
  private var key: SyncKey?
  private var writes = 0
  let failRead: Bool
  let failSave: Bool

  init(failRead: Bool = false, failSave: Bool = false) {
    self.failRead = failRead
    self.failSave = failSave
  }

  var saveCount: Int { lock.withLock { writes } }
  func load() -> SyncKey? { try? read() }
  func read() throws -> SyncKey? {
    try lock.withLock {
      if failRead { throw Failure.unavailable }
      return key
    }
  }
  func save(_ key: SyncKey) throws {
    try lock.withLock {
      writes += 1
      if failSave { throw Failure.unavailable }
      self.key = key
    }
  }
}

extension CloudKitTransportTests {
  private func keySetupCoordinator(
    stack: DatabaseStack, defaults: UserDefaults, store: any SyncKeyStoring,
    transport: any ExchangeFileTransport
  ) throws -> SyncCoordinator {
    let folder = TransportExchangeFolder(transport: transport)
    let settings = CloudKitSyncSettings(
      defaults: defaults, isCompiledIn: true, accountChecker: CloudAccountTestChecker(),
      makeFolder: { folder })
    let exchange = try SyncExchange(
      writer: stack.writer, deviceId: "mac", deviceName: "Synthetic",
      journalCodec: RecoveryPayloadCodec(store: store, purpose: .journal),
      snapshotCodec: RecoveryPayloadCodec(store: store, purpose: .snapshot))
    try exchange.setRecording(true)
    return SyncCoordinator(
      exchange: exchange, defaults: defaults,
      snapshotCodec: RecoveryPayloadCodec(store: store, purpose: .snapshot),
      cloudKit: settings, keyStore: store)
  }

  func testEnablingEmptyICloudCreatesOneKeyAndOffersTheRecoverySheet() async throws {
    let suite = "cloudkit-first-key-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let store = KeySetupTestStore()
    let transport = CloudFileTestTransport()
    let coordinator = try keySetupCoordinator(
      stack: stack, defaults: defaults, store: store, transport: transport)
    try saveEntry("synthetic first device", in: stack)
    await coordinator.syncNow()
    XCTAssertNil(store.load())
    XCTAssertNil(coordinator.recoverySheetKey)
    XCTAssertTrue(try transport.files().isEmpty)

    coordinator.setCloudKitEnabled(true)
    await coordinator.syncNow()
    let made = try XCTUnwrap(store.read())
    XCTAssertEqual(store.saveCount, 1)
    XCTAssertEqual(made.recoveryWords.count, 24)
    XCTAssertEqual(coordinator.recoverySheetKey, made)
    XCTAssertFalse(RecoverySheetMark.wasShown(made, in: defaults))
    guard case .synced = coordinator.status else { return XCTFail("first exchange did not finish") }
    XCTAssertFalse(try transport.files().isEmpty)
    let journal = try XCTUnwrap(
      try transport.files().first { SyncFormat.parse(fileName: $0.name) != nil })
    XCTAssertNoThrow(
      try JournalCoder.decode(
        transport.readFile(named: journal.name),
        codec: RecoveryPayloadCodec(store: store, purpose: .journal)))

    coordinator.completeRecoverySheet(made)
    XCTAssertTrue(RecoverySheetMark.wasShown(made, in: defaults))
    XCTAssertNil(coordinator.recoverySheetKey)
    coordinator.setCloudKitEnabled(false)
    coordinator.setCloudKitEnabled(true)
    await coordinator.syncNow()
    XCTAssertEqual(store.saveCount, 1)
    XCTAssertEqual(try store.read(), made)
    XCTAssertNil(coordinator.recoverySheetKey)
    await coordinator.stop()
  }

  func testExistingICloudJournalRequiresRecoveryWithoutCreatingOrWritingAKey() async throws {
    let suite = "cloudkit-join-key-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let store = KeySetupTestStore()
    let transport = CloudFileTestTransport()
    let journal = JournalFile(deviceId: "first", deviceName: "Synthetic", sequence: 0, entries: [])
    let sealed = try JournalCoder.encode(journal, codec: codec(.journal))
    try transport.writeFile(named: journal.name, data: sealed, replacing: false)
    let before = try transport.files().map(\.name)
    let coordinator = try keySetupCoordinator(
      stack: stack, defaults: defaults, store: store, transport: transport)
    try saveEntry("synthetic waiting", in: stack)
    coordinator.setCloudKitEnabled(true)
    await coordinator.syncNow()
    XCTAssertEqual(coordinator.status, .needsRecoveryKey)
    XCTAssertNil(coordinator.lastOutcome)
    XCTAssertNil(coordinator.recoverySheetKey)
    XCTAssertNil(store.load())
    XCTAssertEqual(store.saveCount, 0)
    XCTAssertEqual(try transport.files().map(\.name), before)
    XCTAssertGreaterThan(try XCTUnwrap(coordinator.exchange).pendingCount(), 0)
    coordinator.refresh()
    XCTAssertEqual(coordinator.status, .needsRecoveryKey)
    await coordinator.lookForSnapshot()
    XCTAssertEqual(coordinator.bootstrap, .idle)

    try store.recover(from: key.recoveryWords.joined(separator: " "))
    await coordinator.retry()
    XCTAssertEqual(try store.read(), key)
    XCTAssertEqual(store.saveCount, 1)
    XCTAssertNil(coordinator.recoverySheetKey)
    XCTAssertEqual(try transport.readFile(named: journal.name), sealed)
    guard case .synced = coordinator.status else {
      return XCTFail("recovered key did not resume sync")
    }
    await coordinator.stop()
  }

  func testAnExistingSnapshotAlsoProtectsTheFirstDevicesKey() async throws {
    let suite = "cloudkit-snapshot-key-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let store = KeySetupTestStore()
    let transport = CloudFileTestTransport()
    try transport.writeFile(
      named: SyncSnapshotName.fileName(deviceId: "first"),
      data: codec(.snapshot).encode(Data("SQLite format 3\0synthetic".utf8)), replacing: true)
    let coordinator = try keySetupCoordinator(
      stack: stack, defaults: defaults, store: store, transport: transport)
    coordinator.setCloudKitEnabled(true)
    await coordinator.syncNow()
    XCTAssertEqual(coordinator.status, .needsRecoveryKey)
    XCTAssertEqual(store.saveCount, 0)
    XCTAssertNil(coordinator.recoverySheetKey)
    await coordinator.stop()
  }

  func testAListingFailureDoesNotCreateAKeyOrMisreportMissingRecoveryWords() async throws {
    let suite = "cloudkit-unreadable-key-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let store = KeySetupTestStore()
    let coordinator = try keySetupCoordinator(
      stack: stack, defaults: defaults, store: store,
      transport: FailingCloudTransport(phase: .listing, reason: .network))
    coordinator.setCloudKitEnabled(true)
    await coordinator.syncNow()
    XCTAssertEqual(coordinator.status, .cloudKitFailed(.network))
    XCTAssertEqual(store.saveCount, 0)
    XCTAssertNil(store.load())
    XCTAssertNil(coordinator.recoverySheetKey)
    await coordinator.stop()
  }

  func testKeychainFailuresAreShownAndNeverReplaceAnUnreadableKey() async throws {
    for failRead in [true, false] {
      let suite = "cloudkit-keychain-\(UUID().uuidString)"
      let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
      defer { defaults.removePersistentDomain(forName: suite) }
      let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
      defer { try? stack.close() }
      let store = KeySetupTestStore(failRead: failRead, failSave: !failRead)
      let transport = CloudFileTestTransport()
      let coordinator = try keySetupCoordinator(
        stack: stack, defaults: defaults, store: store, transport: transport)
      coordinator.setCloudKitEnabled(true)
      await coordinator.syncNow()
      XCTAssertEqual(coordinator.status, .keyUnavailable)
      XCTAssertEqual(store.saveCount, failRead ? 0 : 1)
      XCTAssertTrue(try transport.files().isEmpty)
      XCTAssertNil(coordinator.recoverySheetKey)
      await coordinator.stop()
    }
  }

  func testDisablingDuringTheStorageCheckDoesNotCreateAKeyOrPresentASheet() async throws {
    let suite = "cloudkit-disable-key-check-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let store = KeySetupTestStore()
    let entered = expectation(description: "empty storage check started")
    let transport = PausedCloudTestTransport(entered: entered)
    let coordinator = try keySetupCoordinator(
      stack: stack, defaults: defaults, store: store, transport: transport)
    coordinator.setCloudKitEnabled(true)
    await fulfillment(of: [entered], timeout: 5)
    coordinator.setCloudKitEnabled(false)
    transport.resume()
    await coordinator.stop()
    XCTAssertFalse(defaults.bool(forKey: CloudKitSync.enabledKey))
    XCTAssertEqual(store.saveCount, 0)
    XCTAssertNil(store.load())
    XCTAssertNil(coordinator.recoverySheetKey)
    XCTAssertFalse(coordinator.hasTransport)
  }

  func testBootstrapAndRecoveryPromptsNameICloudInBothLanguages() throws {
    let catalog = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent().appendingPathComponent("Resources/Strings/Sync.xcstrings")
    let data = try XCTUnwrap(
      JSONSerialization.jsonObject(with: Data(contentsOf: catalog)) as? [String: Any])
    let strings = try XCTUnwrap(data["strings"] as? [String: [String: Any]])
    for language in ["ru", "en"] {
      for key in [
        "sync.bootstrap.title", "sync.bootstrap.load", "sync.bootstrap.loading",
        "sync.bootstrap.explain", "sync.bootstrap.notConfigured",
      ] {
        let localizations = try XCTUnwrap(
          strings[key]?["localizations"] as? [String: [String: Any]])
        let unit = try XCTUnwrap(localizations[language]?["stringUnit"] as? [String: Any])
        let text = try XCTUnwrap(unit["value"] as? String)
        XCTAssertTrue(text.contains("iCloud"), "\(key) in \(language)")
        XCTAssertFalse(text.lowercased().contains("folder"))
        XCTAssertFalse(text.lowercased().contains("папк"))
      }
      let localizations = try XCTUnwrap(
        strings["sync.key.recoveryHint"]?["localizations"] as? [String: [String: Any]])
      let unit = try XCTUnwrap(localizations[language]?["stringUnit"] as? [String: Any])
      let text = try XCTUnwrap(unit["value"] as? String)
      XCTAssertTrue(text.contains("24"))
      XCTAssertTrue(text.contains(language == "ru" ? "первого устройства" : "first device"))
    }
  }
}
