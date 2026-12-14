import AppCore
import AppDatabase
import Foundation
import Observation

/// Coordinates iCloud exchanges while the live database and its change journal stay local.
@MainActor
@Observable
final class SyncCoordinator {
  private(set) var status: SyncStatus
  private(set) var conflicts: [SyncConflict] = []
  /// Edits kept with a row another device deleted: «Сохранённые правки», each can be brought back.
  private(set) var keptEdits: [SyncKeptEdit] = []
  /// The last completed exchange supplies the status details.
  private(set) var lastOutcome: SyncOutcome?
  /// Snapshot loading is tracked separately from ordinary exchanges.
  private(set) var bootstrap: SyncBootstrapState = .idle

  let exchange: SyncExchange?
  private(set) var recoverySheetKey: SyncKey?

  let cloudKit: CloudKitSyncSettings?
  let keyStore: any SyncKeyStoring
  private let notifier: any SyncNotifying
  let defaults: UserDefaults
  private let snapshotCodec: any PayloadCodec
  private var remoteFolder: TransportExchangeFolder?
  private var folderRevision = 0
  private var isRunning = false
  private var isStopped = false
  private var debounce: Task<Void, Never>?
  @ObservationIgnored private var foregroundObserver: (any NSObjectProtocol)?
  /// How long a burst of changes is left to settle before one exchange.
  var debounceDelay: Duration = .seconds(3)
  /// The language of the interface, for the words of a notification; the wiring sets it.
  var language: AppLanguage?

  init(
    exchange: SyncExchange?,
    notifier: any SyncNotifying = SystemSyncNotifier(), defaults: UserDefaults = .standard,
    snapshotCodec: any PayloadCodec = IdentityCodec(),
    remoteFolder: TransportExchangeFolder? = nil,
    cloudKit: CloudKitSyncSettings? = nil,
    keyStore: any SyncKeyStoring = KeychainSyncKeyStore()
  ) {
    self.exchange = exchange
    self.cloudKit = cloudKit
    self.keyStore = keyStore
    self.notifier = notifier
    self.defaults = defaults
    self.snapshotCodec = snapshotCodec
    self.remoteFolder = remoteFolder
    self.status = .notConfigured
  }

  /// A transport change leaves immutable history and the local outbox intact.
  func setWiredRemoteFolder(_ folder: TransportExchangeFolder?, thenSync: Bool = true) {
    guard remoteFolder !== folder else { return }
    remoteFolder = folder
    folderChanged(thenSync: thenSync)
  }

  func setCloudKitEnabled(_ enabled: Bool) {
    guard let cloudKit, cloudKit.isVisible else { return }
    cloudKit.setEnabled(enabled)
    if !enabled {
      recoverySheetKey = nil
      setWiredRemoteFolder(nil, thenSync: false)
    }
    // A running exchange finishes its captured folder, then takes up the new setting.
    folderRevision += 1
    Task { await syncNow() }
  }

  func refreshCloudKitAccount() async {
    guard let cloudKit else { return }
    let folder = await cloudKit.refreshFolder()
    setWiredRemoteFolder(folder, thenSync: false)
    if let reason = cloudKit.unavailableReason, !isRunning {
      status = .cloudKitFailed(reason)
    }
  }

  private func folderChanged(thenSync: Bool) {
    folderRevision += 1
    debounce?.cancel()
    if !isRunning {
      status = .notConfigured
      refresh()
    }
    if thenSync { Task { await syncNow() } }
  }

  /// Whether this database exchanges at all.
  var isAvailable: Bool { exchange != nil }
  var hasTransport: Bool { remoteFolder != nil }
  /// A recovery-key change must wait until all files of the current exchange are finished.
  var isUsingPayloadKey: Bool {
    if case .loading = bootstrap { return true }
    return isRunning
  }

  // MARK: Triggers

  /// Debouncing committed writes avoids running an exchange for every edit in a burst.
  func changed() {
    guard let exchange, !isStopped else { return }
    refresh()
    // History stays local even while iCloud is disabled or unavailable.
    Task.detached(priority: .utility) {
      do {
        try exchange.captureHistory()
      } catch {
        AppLog.warning(
          "sync.historyNotKept", .db, "a change was not taken into the journal",
          [LogPair("error", .error(error))])
      }
    }
    guard hasTransport else { return }
    debounce?.cancel()
    let delay = debounceDelay
    debounce = Task { [weak self] in
      try? await Task.sleep(for: delay)
      guard !Task.isCancelled else { return }
      await self?.syncNow()
    }
  }

  /// The app came to the front: look at what waits and run an exchange.
  func startObservingForeground(center: NotificationCenter = .default) {
    guard exchange != nil, foregroundObserver == nil else { return }
    foregroundObserver = center.addObserver(
      forName: SyncWiring.foregroundNotification, object: nil, queue: .main
    ) { [weak self] _ in
      Task { @MainActor [weak self] in
        self?.refresh()
        await self?.syncNow()
      }
    }
  }

  /// The launch: what waits, and one exchange.
  func start() {
    refresh()
    startObservingForeground()
    Task { await syncNow() }
  }

  /// Before the database closes: no new exchange begins, and one in flight is waited for.
  func stop() async {
    isStopped = true
    debounce?.cancel()
    debounce = nil
    if let observer = foregroundObserver {
      NotificationCenter.default.removeObserver(observer)
      foregroundObserver = nil
    }
    while isRunning {
      // Closing the database must wait even when the task that requested shutdown is cancelled.
      await Task.detached { try? await Task.sleep(for: .milliseconds(50)) }.value
    }
  }

  // MARK: Running

  /// Local pending counts remain available without contacting iCloud.
  func refresh() {
    guard let exchange else { return }
    conflicts = (try? exchange.conflicts()) ?? conflicts
    keptEdits = (try? exchange.keptEdits()) ?? keptEdits
    guard hasTransport else {
      status = cloudKit?.unavailableReason.map(SyncStatus.cloudKitFailed) ?? .notConfigured
      return
    }
    if status.offersRetry || status == .needsRecoveryKey { return }
    if let pending = try? exchange.pendingCount(), pending > 0, !isRunning {
      status = .waiting(changes: pending)
    }
  }

  /// One exchange runs at a time so outbox retirement and incoming changes stay ordered.
  func syncNow() async {
    guard let exchange, !isRunning, !isStopped else { return }
    isRunning = true
    var revision = folderRevision
    let preferenceRevision = cloudKit?.preferenceRevision
    defer {
      isRunning = false
      if revision != folderRevision || preferenceRevision != cloudKit?.preferenceRevision {
        status = .notConfigured
        refresh()
        if !isStopped { Task { await syncNow() } }
      }
    }
    if cloudKit?.isEnabled == true { await refreshCloudKitAccount() }
    revision = folderRevision
    guard !isStopped else { return }
    guard hasTransport else {
      status = cloudKit?.unavailableReason.map(SyncStatus.cloudKitFailed) ?? .notConfigured
      return
    }
    status = .running
    guard let folder = remoteFolder else { return }
    if cloudKit?.isEnabled == true {
      do {
        guard try await prepareSyncKey(in: folder) else { return }
      } catch {
        transportFailed(error)
        return
      }
    }
    let before = conflicts.count
    // The launch put another database in place: the exchange drops what it remembered of the
    // old one and sends every row of the new one before anything else.
    let replaced = defaults.bool(forKey: SyncWiring.replacedKey)
    let fromSnapshot = replaced && defaults.bool(forKey: SyncWiring.bootstrapKey)
    let result: Result<SyncOutcome, any Error> = await Task.detached {
      Result {
        if replaced {
          let rows = try exchange.databaseWasReplaced(bootstrappedFromSnapshot: fromSnapshot)
          AppLog.info(
            "sync.replaced", .db, "the database was replaced; the exchange starts over",
            [LogPair("seeded", .count(rows)), LogPair("snapshot", .count(fromSnapshot ? 1 : 0))])
        }
        try exchange.prepareRemoteFolder(folder)
        var outcome = try exchange.exchange(with: folder)
        // The copy of the whole database is a courtesy to a device that joins later: when it
        // can not be written the exchange itself has still gone through.
        do {
          let needsSnapshot =
            try !folder.snapshots().contains {
              $0.name == SyncSnapshotName.fileName(deviceId: exchange.deviceId)
            }
          outcome.snapshotWritten = try exchange.snapshotIfDue(to: folder, force: needsSnapshot)
        } catch let failure as CloudKitFailure {
          throw failure
        } catch {
          AppLog.warning(
            "sync.snapshotFailed", .db, "the snapshot was not written; nothing was lost",
            [LogPair("error", .error(error))])
        }
        return outcome
      }
    }.value
    switch result {
    case .success(let outcome):
      if replaced {
        defaults.removeObject(forKey: SyncWiring.replacedKey)
        defaults.removeObject(forKey: SyncWiring.bootstrapKey)
      }
      AppLog.info(
        "sync.done", .db, "the exchange went through",
        outcome.logPairs.map { LogPair($0.0, .count($0.1)) })
      if outcome.settledAsSame > 0 {
        AppLog.info(
          "sync.settledAsSame", .db,
          "conflicts that differed only in bookkeeping were settled without asking",
          [LogPair("count", .count(outcome.settledAsSame))])
      }
      if outcome.filesPlainRefused > 0 {
        // Counts only: which device's name a planted file carried is no business of the log.
        AppLog.warning(
          "sync.plainRefused", .db,
          "plain journal files of devices that already seal theirs were refused",
          [LogPair("count", .count(outcome.filesPlainRefused))])
      }
      lastOutcome = outcome
      conflicts = (try? exchange.conflicts()) ?? conflicts
      keptEdits = (try? exchange.keptEdits()) ?? keptEdits
      if outcome.filesDamaged > 0 || outcome.filesFromNewerVersion > 0 {
        fail(.filesNotReadable)
      } else {
        status = .synced(at: Date())
      }
      if conflicts.count > before { announceConflicts() }
    case .failure(let error):
      transportFailed(error)
    }
  }

  private func transportFailed(_ error: any Error) {
    if let failure = error as? CloudKitFailure {
      cloudKit?.report(failure.reason)
      status = .cloudKitFailed(failure.reason)
    } else {
      fail((error as? SyncFailure) ?? .database, error: error)
    }
  }

  /// A missing key is created only after iCloud proves no other device's encrypted files exist.
  private func prepareSyncKey(in folder: TransportExchangeFolder) async throws -> Bool {
    do {
      if try keyStore.read() != nil { return true }
    } catch {
      keyUnavailable(error)
      return false
    }
    let preferenceRevision = cloudKit?.preferenceRevision
    let empty = try await Task.detached {
      // A remaining snapshot can still belong to another device's key.
      try folder.listNames().isEmpty && folder.snapshots().isEmpty
    }.value
    guard !isStopped, cloudKit?.isEnabled == true,
      preferenceRevision == cloudKit?.preferenceRevision, remoteFolder === folder
    else { return false }
    guard empty else {
      recoverySheetKey = nil
      status = .needsRecoveryKey
      return false
    }
    do {
      let made = try keyStore.keyCreatingIfNeeded()
      if made.created { offerRecoverySheet(made.key) }
      return true
    } catch {
      keyUnavailable(error)
      return false
    }
  }

  private func keyUnavailable(_ error: any Error) {
    status = .keyUnavailable
    AppLog.warning(
      "sync.keyUnavailable", .db, "the sync key could not be read or saved",
      [LogPair("error", .error(error))])
  }

  private func offerRecoverySheet(_ key: SyncKey) {
    if !RecoverySheetMark.wasShown(key, in: defaults) { recoverySheetKey = key }
  }

  func dismissRecoverySheet() { recoverySheetKey = nil }

  func completeRecoverySheet(_ key: SyncKey) {
    RecoverySheetMark.markShown(key, in: defaults)
    recoverySheetKey = nil
  }

  private func fail(_ failure: SyncFailure, error: (any Error)? = nil) {
    var pairs = [LogPair("reason", .token(failure.token))]
    if let error { pairs.append(LogPair("error", .error(error))) }
    AppLog.warning("sync.failed", .db, "the exchange stopped; nothing was lost", pairs)
    status = .failed(failure)
  }

  /// «Повторить».
  func retry() async {
    if status.offersRetry || status == .needsRecoveryKey { status = .notConfigured }
    await syncNow()
  }

  // MARK: Joining from an iCloud snapshot

  /// Results let both platforms explain why a snapshot could not be staged.
  enum BootstrapResult: Equatable {
    /// The snapshot is checked and staged; the next launch puts it in place and the exchange
    /// carries on from the journal files.
    case staged
    case notConfigured
    /// This database holds the owner's books: it is never replaced by a snapshot.
    case notEmpty
    case noSnapshot
    case damaged
    case newerVersion
    case failed
  }

  /// Empty devices stage a verified iCloud snapshot after saving a backup of their local state.
  func bootstrapFromSnapshot(
    backups: BackupService, schema: any SchemaSource = BundleSchemaSource(),
    target: URL = AppPaths.pendingReplacementURL
  ) async -> BootstrapResult {
    if cloudKit?.isEnabled == true { await refreshCloudKitAccount() }
    guard let exchange, hasTransport else { return .notConfigured }
    if cloudKit?.isEnabled == true, !snapshotKeyIsAvailable() { return .failed }
    guard !exchange.holdsOwnerData else {
      AppLog.warning("sync.bootstrapRefused", .db, "the database holds books; no snapshot is taken")
      return .notEmpty
    }
    guard let folder = remoteFolder else { return .failed }
    let fetched = URL(fileURLWithPath: target.path + ".snapshot")
    defer { try? FileManager.default.removeItem(at: fetched) }
    do {
      let found: SyncSnapshotInfo? = try await Task.detached {
        try SyncSnapshots.newest(in: folder)
      }
      .value
      guard let found else { return .noSnapshot }
      let codec = snapshotCodec
      try await Task.detached {
        try SyncSnapshots.fetchVerified(
          found, from: folder, to: fetched, schema: schema, codec: codec)
      }.value
      try await BackupRestoreFlow.stage(copy: fetched, backups: backups, target: target)
    } catch let failure as CloudKitFailure {
      cloudKit?.report(failure.reason)
      status = .cloudKitFailed(failure.reason)
      return .failed
    } catch let error as SyncSnapshotError {
      AppLog.warning(
        "sync.bootstrapFailed", .db, "the snapshot was not taken",
        [LogPair("reason", .token(error == .newerSchema ? "newer" : "damaged"))])
      return error == .newerSchema ? .newerVersion : (error == .none ? .noSnapshot : .damaged)
    } catch {
      AppLog.warning(
        "sync.bootstrapFailed", .db, "the snapshot was not taken",
        [LogPair("error", .error(error))])
      return .failed
    }
    defaults.set(true, forKey: SyncWiring.bootstrapKey)
    AppLog.info("sync.bootstrapStaged", .db, "the iCloud snapshot is staged")
    return .staged
  }

  /// A snapshot can be offered only while iCloud is available and the local books are empty.
  func lookForSnapshot() async {
    if case .loading = bootstrap { return }
    if case .staged = bootstrap { return }
    if cloudKit?.isEnabled == true { await refreshCloudKitAccount() }
    guard let exchange, hasTransport, !exchange.holdsOwnerData else {
      bootstrap = .idle
      return
    }
    guard let folder = remoteFolder else {
      bootstrap = .idle
      return
    }
    if cloudKit?.isEnabled == true, !snapshotKeyIsAvailable() {
      bootstrap = .idle
      return
    }
    let found: SyncSnapshotInfo?
    do {
      found = try await Task.detached { try SyncSnapshots.newest(in: folder) }.value
    } catch let failure as CloudKitFailure {
      cloudKit?.report(failure.reason)
      status = .cloudKitFailed(failure.reason)
      bootstrap = .idle
      return
    } catch {
      bootstrap = .result(.failed)
      return
    }
    if let found {
      bootstrap = .offered(
        SyncSnapshotOffer(
          madeAt: found.modified, deviceId: SyncSnapshotName.parse(found.name) ?? ""))
    } else {
      bootstrap = .result(.noSnapshot)
    }
  }

  private func snapshotKeyIsAvailable() -> Bool {
    do {
      guard try keyStore.read() != nil else { return false }
      return true
    } catch {
      keyUnavailable(error)
      return false
    }
  }

  /// Both platforms share the staging result so they can prompt for the next launch.
  func loadSnapshot(
    backups: BackupService?, schema: any SchemaSource = BundleSchemaSource(),
    target: URL = AppPaths.pendingReplacementURL
  ) async {
    guard let backups else {
      bootstrap = .result(.failed)
      return
    }
    if case .loading = bootstrap { return }
    bootstrap = .loading
    let result = await bootstrapFromSnapshot(backups: backups, schema: schema, target: target)
    bootstrap = result == .staged ? .staged : .result(result)
  }

  // MARK: Choices

  func keepMine(_ conflict: SyncConflict) async {
    await settle(conflict) { try $0.keepMine(conflict.key) }
  }

  func takeTheirs(_ conflict: SyncConflict) async {
    await settle(conflict) { try $0.takeTheirs(conflict.key) }
  }

  /// «Вернуть» of a kept edit: the deleted row comes back as the edit left it, and the other
  /// devices take it back at the next exchange.
  func restoreKept(_ edit: SyncKeptEdit) async {
    guard let exchange else { return }
    do {
      try exchange.restoreKept(edit.key)
      AppLog.info("sync.keptRestored", .db, "a kept edit was brought back")
    } catch {
      AppLog.warning(
        "sync.keptRestoreFailed", .db, "a kept edit was not brought back",
        [LogPair("error", .error(error))])
    }
    keptEdits = (try? exchange.keptEdits()) ?? []
    await syncNow()
  }

  private func settle(
    _ conflict: SyncConflict, _ choose: (SyncExchange) throws -> Void
  ) async {
    guard let exchange else { return }
    do {
      try choose(exchange)
      AppLog.info("sync.chosen", .db, "a conflict was settled")
    } catch {
      AppLog.warning(
        "sync.chooseFailed", .db, "the choice was not written", [LogPair("error", .error(error))])
    }
    conflicts = (try? exchange.conflicts()) ?? []
    await syncNow()
  }

  private func announceConflicts() {
    let count = conflicts.count
    notifier.conflictsAppeared(
      count: count,
      title: language?("sync.notify.title", table: "Sync") ?? "OhMyMoney",
      body: language?.format("sync.conflicts.banner", table: "Sync", counts: count)
        ?? "\(count)")
  }
}
