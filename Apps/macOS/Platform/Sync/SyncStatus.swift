import AppCore
import AppDatabase
import Foundation

/// Where the exchange with the other devices stands, in the words of the status row.
enum SyncStatus: Equatable {
  /// Sync is disabled or unavailable in this build.
  case notConfigured
  case running
  case needsRecoveryKey
  case keyUnavailable
  /// The last exchange went through, at this moment.
  case synced(at: Date)
  /// Changes of this device that are not in a file yet.
  case waiting(changes: Int)
  case failed(SyncFailure)
  case cloudKitFailed(CloudKitFailure.Reason)

  /// The key of the line under the title, `Sync` catalog. Counts go through the plural key.
  var titleKey: String {
    switch self {
    case .notConfigured: "sync.status.notConfigured"
    case .running: "sync.status.running"
    case .needsRecoveryKey: "sync.key.required"
    case .keyUnavailable: "sync.key.unavailable"
    case .synced: "sync.status.synced"
    case .waiting: "sync.status.waiting.title"
    case .failed, .cloudKitFailed: "sync.status.failed"
    }
  }

  /// Only a failure offers «Повторить».
  var offersRetry: Bool {
    switch self {
    case .failed, .cloudKitFailed, .keyUnavailable: true
    default: false
    }
  }
}

extension SyncFailure {
  /// What went wrong, in a sentence the owner can act on (`Sync` catalog).
  var messageKey: String {
    switch self {
    case .folderMissing: "sync.cloudKit.error.other"
    case .folderNotReadable: "sync.cloudKit.error.other"
    case .folderNotWritable: "sync.cloudKit.error.other"
    case .filesNotReadable: "sync.error.filesNotReadable"
    case .database: "sync.error.database"
    }
  }
}
