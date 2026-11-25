import AppCore
import AppDatabase
import Foundation
import Observation

/// The exchange with the other devices, as the screens see it: a status, the list of
/// conflicts, the folder, and the actions «Повторить», «Оставить мою», «Взять другую».
///
/// The exchange itself is `SyncExchange` (the package); this class chooses when it runs, opens
/// the folder the owner picked, keeps the result for the status row and writes the journal
/// (identifiers and counts only, 0054). A data set (`exchange == nil`) never exchanges: it
/// has no folder, writes no journal and shows nothing.
@MainActor
@Observable
final class SyncCoordinator {
  /// The key of the folder's bookmark, kept on this device and never carried by the archive.
  static let folderKey = "sync.folder"

  private(set) var status: SyncStatus
  private(set) var conflicts: [SyncConflict] = []
  /// The chosen folder as the screens name it; `nil` while none is chosen.
  private(set) var folderName: String?
  /// What the last exchange did, for the status row (rows sent from the existing books, a
  /// fresh copy of the whole database in the folder).
  private(set) var lastOutcome: SyncOutcome?
  /// Where «Загрузить данные из папки» stands.
  private(set) var bootstrap: SyncBootstrapState = .idle

  let exchange: SyncExchange?
  let cloudKit: CloudKitSyncSettings?
  private let bookmarks: BookmarkStore
  private let protectedFolders: @Sendable () -> [URL]
  private let notifier: any SyncNotifying
  private let defaults: UserDefaults
  private let snapshotCodec: any PayloadCodec
  private var remoteFolder: TransportExchangeFolder?
  private var wiredRemoteFolder: TransportExchangeFolder?
  private var folderRevision = 0
  /// A chosen cloud drive, as opposed to the CloudKit folder the wiring made.
  private(set) var usesDrive = false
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
    bookmarks: BookmarkStore = BookmarkStore(key: SyncCoordinator.folderKey),
    protectedFolders: @escaping @Sendable () -> [URL] = { [] },
    notifier: any SyncNotifying = SystemSyncNotifier(), defaults: UserDefaults = .standard,
    snapshotCodec: any PayloadCodec = IdentityCodec(),
    remoteFolder: TransportExchangeFolder? = nil,
    cloudKit: CloudKitSyncSettings? = nil
  ) {
    self.exchange = exchange
    self.cloudKit = cloudKit
    self.bookmarks = bookmarks
    self.protectedFolders = protectedFolders
    self.notifier = notifier
    self.defaults = defaults
    self.snapshotCodec = snapshotCodec
    self.remoteFolder = remoteFolder
    self.wiredRemoteFolder = remoteFolder
    self.status = .notConfigured
    refreshFolderName()
  }

  /// Replaces the optional wired transport without changing the outbox or immutable history.
  /// A connected drive keeps priority; disconnecting it uses the latest wired transport.
  func setWiredRemoteFolder(_ folder: TransportExchangeFolder?, thenSync: Bool = true) {
    guard wiredRemoteFolder !== folder else { return }
    wiredRemoteFolder = folder
    guard !usesDrive else { return }
    remoteFolder = folder
    folderChanged(thenSync: thenSync)
  }

  func setCloudKitEnabled(_ enabled: Bool) {
    guard let cloudKit, cloudKit.isVisible else { return }
    cloudKit.setEnabled(enabled)
    if !enabled { setWiredRemoteFolder(nil, thenSync: false) }
    // A running exchange finishes its captured folder, then takes up the new setting.
    folderRevision += 1
    Task { await syncNow() }
  }

  func refreshCloudKitAccount() async {
    guard let cloudKit else { return }
    let folder = await cloudKit.refreshFolder()
    setWiredRemoteFolder(folder, thenSync: false)
  }

  private func folderChanged(thenSync: Bool) {
    folderRevision += 1
    debounce?.cancel()
    folderName = nil
    refreshFolderName()
    if !isRunning {
      status = .notConfigured
      refresh()
    }
    if thenSync { Task { await syncNow() } }
  }

  /// Whether this database exchanges at all.
  var isAvailable: Bool { exchange != nil }
  var hasFolder: Bool { remoteFolder != nil || bookmarks.isStored }
  /// A recovery-key change must wait until all files of the current exchange are finished.
  var isUsingPayloadKey: Bool {
    if case .loading = bootstrap { return true }
    return isRunning
  }

  // MARK: Folder

  enum Choice: Equatable {
    case accepted
    /// The folder is, holds or lies in the database or its copies.
    case refused
  }

  /// The owner confirmed a folder. The database and the folders of its copies are refused: only
  /// journal files go to the exchange folder.
  @discardableResult
  /// `thenSync` starts the first exchange at once; a caller that wants to offer the snapshot of the
  /// folder first (the empty device) or a test that must not race it passes `false`.
  func choose(folder url: URL, thenSync: Bool = true) -> Choice {
    guard SyncFolderPolicy.allows(url, protecting: protectedFolders()) else {
      AppLog.warning("sync.folderRefused", .db, "the folder holds or lies in the books")
      return .refused
    }
    do {
      try bookmarks.save(url)
    } catch {
      AppLog.warning(
        "sync.folderNotSaved", .db, "the bookmark was not written",
        [LogPair("error", .error(error))])
      status = .failed(.folderMissing)
      return .accepted
    }
    refreshFolderName(url)
    exchange.map { try? $0.setRecording(true) }
    if thenSync { Task { await syncNow() } }
    return .accepted
  }

  /// Exchanges through a cloud drive instead of a folder; `nil` goes back to what the wiring
  /// made (the CloudKit folder, if any) or to the chosen folder. Nothing already sent or
  /// waiting is lost.
  func useDrive(_ drive: CloudDrive?, folder: TransportExchangeFolder? = nil, thenSync: Bool = true)
  {
    CloudDriveSelection.select(folder == nil ? nil : drive, in: defaults)
    if let folder {
      remoteFolder = folder
      usesDrive = true
      exchange.map { try? $0.setRecording(true) }
    } else {
      remoteFolder = wiredRemoteFolder
      usesDrive = false
    }
    folderChanged(thenSync: thenSync)
  }

  /// «Не обмениваться»: the folder is forgotten. Nothing in it is deleted, and nothing that
  /// waits to go out is lost: it goes when a folder is chosen again.
  func forgetFolder() {
    bookmarks.clear()
    if usesDrive { useDrive(nil) }
    folderName = nil
    status = .notConfigured
  }

  private func refreshFolderName(_ known: URL? = nil) {
    guard bookmarks.isStored else {
      folderName = nil
      return
    }
    if let known {
      folderName = SyncFolderSuggestion.displayName(of: known)
    } else if folderName == nil {
      folderName = ""  // chosen, name not known until the bookmark opens
    }
  }

  // MARK: Triggers

  /// The data changed (any committed write, the exchange's own included): the status shows what
  /// waits, and one exchange runs once the changes have stopped coming. Without a folder there
  /// is nothing to run.
  func changed() {
    guard let exchange, !isStopped else { return }
    refresh()
    // The journal of changes is kept with or without a folder: the change goes in now, off the
    // main thread, before any exchange empties the outbox.
    Task.detached(priority: .utility) {
      do {
        try exchange.captureHistory()
      } catch {
        AppLog.warning(
          "sync.historyNotKept", .db, "a change was not taken into the journal",
          [LogPair("error", .error(error))])
      }
    }
    guard hasFolder else { return }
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

  /// Looks at what is waiting without touching the folder.
  func refresh() {
    guard let exchange else { return }
    conflicts = (try? exchange.conflicts()) ?? conflicts
    guard hasFolder else {
      status = .notConfigured
      return
    }
    if case .failed = status { return }
    if let pending = try? exchange.pendingCount(), pending > 0, !isRunning {
      status = .waiting(changes: pending)
    }
  }

  /// One exchange: out, in, conflicts. Does nothing while one runs or when no folder is chosen.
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
    if !usesDrive, cloudKit?.isEnabled == true { await refreshCloudKitAccount() }
    revision = folderRevision
    guard !isStopped else { return }
    guard hasFolder else {
      status = .notConfigured
      return
    }
    status = .running
    guard let access = openFolder() else {
      fail(.folderMissing)
      return
    }
    defer { closeFolder(access) }
    if let url = access.url { refreshFolderName(url) }
    let folder = access.folder
    let remote = remoteFolder
    // An existing folder supplies the original immutable history when storage changes.
    let sourceURL = remote != nil && bookmarks.isStored ? bookmarks.resolve() : nil
    defer { if let sourceURL { bookmarks.release(sourceURL) } }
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
        if let remote {
          try exchange.prepareRemoteFolder(
            remote, copyingFrom: sourceURL.map { DirectoryJournalFolder(url: $0) })
        }
        var outcome = try exchange.exchange(with: folder)
        // The copy of the whole database is a courtesy to a device that joins later: when it
        // can not be written the exchange itself has still gone through.
        do {
          let needsSnapshot =
            try remote != nil
            && !folder.snapshots().contains {
              $0.name == SyncSnapshotName.fileName(deviceId: exchange.deviceId)
            }
          outcome.snapshotWritten = try exchange.snapshotIfDue(to: folder, force: needsSnapshot)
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
      lastOutcome = outcome
      conflicts = (try? exchange.conflicts()) ?? conflicts
      if outcome.filesDamaged > 0 || outcome.filesFromNewerVersion > 0 {
        fail(.filesNotReadable)
      } else {
        status = .synced(at: Date())
      }
      if conflicts.count > before { announceConflicts() }
    case .failure(let error):
      fail((error as? SyncFailure) ?? .database, error: error)
    }
  }

  private func fail(_ failure: SyncFailure, error: (any Error)? = nil) {
    var pairs = [LogPair("reason", .token(failure.token))]
    if let error { pairs.append(LogPair("error", .error(error))) }
    AppLog.warning("sync.failed", .db, "the exchange stopped; nothing was lost", pairs)
    status = .failed(failure)
  }

  /// «Повторить».
  func retry() async {
    if case .failed = status { status = .notConfigured }
    await syncNow()
  }

  // MARK: Joining with the folder's snapshot

  /// Why a device did not take the snapshot of the folder.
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

  /// A device with empty books takes the newest snapshot in the folder as its database. The
  /// snapshot is fetched, checked as a restore checks a copy, the current state is copied first
  /// (`BackupRestoreFlow`), and the file is staged for the next launch. Nothing is replaced
  /// here; the screen that offers it decides when to ask for the restart.
  func bootstrapFromSnapshot(
    backups: BackupService, schema: any SchemaSource = BundleSchemaSource(),
    target: URL = AppPaths.pendingReplacementURL
  ) async -> BootstrapResult {
    if !usesDrive, cloudKit?.isEnabled == true { await refreshCloudKitAccount() }
    guard let exchange, hasFolder else { return .notConfigured }
    guard !exchange.holdsOwnerData else {
      AppLog.warning("sync.bootstrapRefused", .db, "the database holds books; no snapshot is taken")
      return .notEmpty
    }
    guard let access = openFolder() else { return .failed }
    defer { closeFolder(access) }
    let fetched = URL(fileURLWithPath: target.path + ".snapshot")
    defer { try? FileManager.default.removeItem(at: fetched) }
    do {
      let folder = access.folder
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
    AppLog.info("sync.bootstrapStaged", .db, "the snapshot of the folder is staged")
    return .staged
  }

  /// Looks in the folder for a snapshot this device could take as its books. Offered only while
  /// the books hold nothing of the owner's and a folder is chosen; otherwise the state is idle.
  func lookForSnapshot() async {
    if case .loading = bootstrap { return }
    if case .staged = bootstrap { return }
    if !usesDrive, cloudKit?.isEnabled == true { await refreshCloudKitAccount() }
    guard let exchange, hasFolder, !exchange.holdsOwnerData else {
      bootstrap = .idle
      return
    }
    guard let access = openFolder() else {
      bootstrap = .idle
      return
    }
    defer { closeFolder(access) }
    let folder = access.folder
    let found: SyncSnapshotInfo? = await Task.detached {
      try? SyncSnapshots.newest(in: folder)
    }.value
    if let found {
      bootstrap = .offered(
        SyncSnapshotOffer(
          madeAt: found.modified, deviceId: SyncSnapshotName.parse(found.name) ?? ""))
    } else {
      bootstrap = .result(.noSnapshot)
    }
  }

  /// «Загрузить данные из папки»: stages the snapshot (`bootstrapFromSnapshot`) and keeps the
  /// answer for the screen.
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

  private struct FolderAccess {
    let folder: any JournalFolder & SnapshotFolder
    let url: URL?
  }

  private func openFolder() -> FolderAccess? {
    if let remoteFolder { return FolderAccess(folder: remoteFolder, url: nil) }
    guard let url = bookmarks.resolve() else { return nil }
    return FolderAccess(folder: DirectoryJournalFolder(url: url), url: url)
  }

  private func closeFolder(_ access: FolderAccess) {
    if let url = access.url { bookmarks.release(url) }
  }

  func keepMine(_ conflict: SyncConflict) async {
    await settle(conflict) { try $0.keepMine(conflict.key) }
  }

  func takeTheirs(_ conflict: SyncConflict) async {
    await settle(conflict) { try $0.takeTheirs(conflict.key) }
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
