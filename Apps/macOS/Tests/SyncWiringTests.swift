import AppCore
import AppDatabase
import XCTest

@testable import OhMyMoney

@MainActor
final class SyncWiringTests: XCTestCase {
  func testOnlyTheRealDatabaseGetsACoordinatorAndRecordsChanges() throws {
    let suite = "sync-wiring-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let environment = AppEnvironment()
    environment.wireSync(
      writer: stack.writer, isRealDatabase: false, defaults: defaults,
      keyStore: InMemorySyncKeyStore())
    XCTAssertNil(environment.sync)
    let probe = try SyncExchange(writer: stack.writer, deviceId: "probe", deviceName: "Synthetic")
    XCTAssertFalse(probe.isRecording)
    XCTAssertNil(defaults.string(forKey: SyncWiring.deviceIdKey))
    environment.wireSync(
      writer: stack.writer, isRealDatabase: true, defaults: defaults,
      keyStore: InMemorySyncKeyStore())
    let sync = try XCTUnwrap(environment.sync)
    XCTAssertTrue(sync.isAvailable)
    XCTAssertEqual(sync.exchange?.isRecording, true)
    XCTAssertEqual(sync.cloudKit?.isVisible, CloudKitSync.isCompiledIn)
    XCTAssertEqual(SyncSettingsView.isVisible(sync), CloudKitSync.isCompiledIn)
    XCTAssertEqual(sync.cloudKit?.isEnabled, false)
    XCTAssertTrue(sync.language === environment.language)
    XCTAssertEqual(sync.exchange?.deviceId, SyncWiring.deviceId(in: defaults))
    let identity = SyncWiring.deviceId(in: defaults)
    XCTAssertEqual(identity, SyncWiring.deviceId(in: defaults))
    defaults.set("bad name/with slash", forKey: SyncWiring.deviceIdKey)
    XCTAssertTrue(SyncDevice.isValid(id: SyncWiring.deviceId(in: defaults)))
  }

  func testAnEncryptedFileWithoutTheRecoveryKeyNeverSaysSynced() async throws {
    let suite = "sync-no-key-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let sync = try XCTUnwrap(
      SyncWiring.makeCoordinator(
        writer: stack.writer, isRealDatabase: true, defaults: defaults,
        language: nil, keyStore: InMemorySyncKeyStore()))
    sync.cloudKit?.setEnabled(false)
    let foreignKey = try XCTUnwrap(SyncKey(bytes: Array(repeating: 42, count: 32)))
    let foreign = RecoveryPayloadCodec(store: InMemorySyncKeyStore(foreignKey), purpose: .journal)
    let journal = JournalFile(
      deviceId: "foreign", deviceName: "Synthetic", sequence: 0, entries: [])
    let transport = CloudFileTestTransport()
    try transport.writeFile(
      named: journal.name, data: JournalCoder.encode(journal, codec: foreign), replacing: false)
    sync.setWiredRemoteFolder(TransportExchangeFolder(transport: transport), thenSync: false)
    await sync.syncNow()
    XCTAssertEqual(sync.lastOutcome?.filesDamaged, 1)
    XCTAssertEqual(sync.status, .failed(.filesNotReadable))
    XCTAssertTrue(sync.status.offersRetry)
    await sync.stop()
  }

  func testABurstOfChangesExchangesAndStoppingEndsTheTriggers() async throws {
    let suite = "sync-debounce-\(UUID().uuidString)"
    let defaults = try XCTUnwrap(UserDefaults(suiteName: suite))
    defer { defaults.removePersistentDomain(forName: suite) }
    let stack = try DatabaseStack(inMemory: BundleSchemaSource(bundle: .main))
    defer { try? stack.close() }
    let key = try XCTUnwrap(SyncKey(bytes: Array(0..<32)))
    let sync = try XCTUnwrap(
      SyncWiring.makeCoordinator(
        writer: stack.writer, isRealDatabase: true, defaults: defaults,
        language: nil, keyStore: InMemorySyncKeyStore(key)))
    sync.cloudKit?.setEnabled(false)
    sync.debounceDelay = .milliseconds(50)
    sync.setWiredRemoteFolder(
      TransportExchangeFolder(transport: CloudFileTestTransport()), thenSync: false)
    for _ in 0..<5 { sync.changed() }
    let deadline = Date().addingTimeInterval(10)
    while Date() < deadline {
      if case .synced = sync.status { break }
      try await Task.sleep(for: .milliseconds(50))
    }
    guard case .synced = sync.status else { return XCTFail("exchange did not finish") }
    await sync.stop()
    let status = sync.status
    sync.changed()
    try await Task.sleep(for: .milliseconds(150))
    XCTAssertEqual(sync.status, status)
  }

  func testMacSettingsHaveICloudAndNoExchangeFolderControls() throws {
    let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
      .deletingLastPathComponent()
    let general = try String(
      contentsOf: root.appendingPathComponent(
        "Features/Settings/GeneralSettingsView.swift"), encoding: .utf8)
    let settings = try String(
      contentsOf: root.appendingPathComponent(
        "Features/Conflicts/SyncSettingsView.swift"), encoding: .utf8)
    XCTAssertTrue(general.contains("SyncSettingsView(coordinator: sync)"))
    XCTAssertTrue(settings.contains("sync.cloudKit.enabled"))
    let toggle = try XCTUnwrap(settings.range(of: "sync.cloudKit.enabled"))
    let key = try XCTUnwrap(settings.range(of: "SyncKeySection(coordinator: coordinator)"))
    let bootstrap = try XCTUnwrap(
      settings.range(of: "SyncBootstrapSection(coordinator: coordinator)"))
    XCTAssertLessThan(toggle.lowerBound, key.lowerBound)
    XCTAssertLessThan(key.lowerBound, bootstrap.lowerBound)
    for removed in [
      "SyncFolderSettingsView", "sync.folder.", ".fileImporter(", "CloudDrivesSection",
    ] {
      XCTAssertFalse((general + settings).contains(removed), removed)
    }
  }

  func testTheConflictsRowIsInMoreOnlyWhileSomethingWaits() {
    let none = MoreMenu.make(more: [], tripIsOn: false)
    XCTAssertFalse((none.sections + none.app).contains(.conflicts))
    let waiting = MoreMenu.make(more: [], tripIsOn: false, hasConflicts: true)
    XCTAssertTrue(waiting.sections.contains(.conflicts))
  }
}
