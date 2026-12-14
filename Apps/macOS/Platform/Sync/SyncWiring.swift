import AppCore
import AppDatabase
import Foundation
import GRDB

#if canImport(AppKit)
  import AppKit
#elseif canImport(UIKit)
  import UIKit
#endif

/// How the exchange is put into the app: who this device is, and which databases exchange at
/// all. Only the owner's real database does; a generated data set, a demo and a test database
/// get no coordinator, record nothing and write no journal.
enum SyncWiring {
  /// Kept in the settings of this device, never in the database or the archive: a restored
  /// copy on another device must not pose as the device it came from.
  static let deviceIdKey = "sync.deviceId"

  /// Set by the launch that put a staged database in place (a restore, an archive import, the
  /// iCloud snapshot): what the exchange remembers belongs to the database that is gone.
  /// The coordinator clears it once the exchange has dealt with it.
  static let replacedKey = "sync.databaseReplaced"

  /// Set when the staged database is an iCloud snapshot: its rows are in the journal
  /// files already, so they are not sent again.
  static let bootstrapKey = "sync.bootstrapPending"

  /// The identity of this device: made once, kept in `defaults`. Letters, digits and hyphens
  /// only, because it sits inside file names of the journal.
  static func deviceId(in defaults: UserDefaults) -> String {
    if let stored = defaults.string(forKey: deviceIdKey), SyncDevice.isValid(id: stored) {
      return stored
    }
    let made = UUID().uuidString.lowercased()
    defaults.set(made, forKey: deviceIdKey)
    return made
  }

  /// The name the other devices show for this one.
  static var deviceName: String {
    #if canImport(AppKit)
      Host.current().localizedName ?? "Mac"
    #else
      MainActor.assumeIsolated { UIDevice.current.name }
    #endif
  }

  /// The coordinator of a database, or `nil` when the database does not exchange. For the real
  /// database the recording of changes is switched on here; for any other nothing is touched.
  @MainActor
  static func makeCoordinator(
    writer: any DatabaseWriter, isRealDatabase: Bool, defaults: UserDefaults = .standard,
    deviceName: String = SyncWiring.deviceName,
    language: AppLanguage?,
    notifier: (any SyncNotifying)? = nil,
    keyStore: any SyncKeyStoring = KeychainSyncKeyStore.standard()
  ) -> SyncCoordinator? {
    guard isRealDatabase else { return nil }
    guard
      let exchange = try? SyncExchange(
        writer: writer, deviceId: deviceId(in: defaults), deviceName: deviceName,
        journalCodec: RecoveryPayloadCodec(store: keyStore, purpose: .journal),
        snapshotCodec: RecoveryPayloadCodec(store: keyStore, purpose: .snapshot))
    else {
      AppLog.warning("sync.notWired", .db, "the exchange could not be made for this database")
      return nil
    }
    do {
      try exchange.setRecording(true)
    } catch {
      AppLog.warning(
        "sync.recordingFailed", .db, "recording of changes was not switched on",
        [LogPair("error", .error(error))])
      return nil
    }
    let coordinator = SyncCoordinator(
      exchange: exchange,
      notifier: notifier ?? SystemSyncNotifier(), defaults: defaults,
      snapshotCodec: RecoveryPayloadCodec(store: keyStore, purpose: .snapshot),
      cloudKit: CloudKitSyncSettings(defaults: defaults), keyStore: keyStore)
    coordinator.language = language
    return coordinator
  }

  /// The name of the notification that says the app came to the front.
  static var foregroundNotification: Notification.Name {
    #if canImport(AppKit)
      NSApplication.didBecomeActiveNotification
    #else
      UIApplication.willEnterForegroundNotification
    #endif
  }
}

extension AppEnvironment {
  /// Only the owner's real database records changes for exchanges through iCloud.
  func wireSync(
    writer: any DatabaseWriter, isRealDatabase: Bool, defaults: UserDefaults = .standard,
    notifier: (any SyncNotifying)? = nil,
    keyStore: any SyncKeyStoring = KeychainSyncKeyStore.standard()
  ) {
    sync = nil
    guard isRealDatabase else { return }
    sync = SyncWiring.makeCoordinator(
      writer: writer, isRealDatabase: true, defaults: defaults,
      language: language, notifier: notifier, keyStore: keyStore)
  }
}
