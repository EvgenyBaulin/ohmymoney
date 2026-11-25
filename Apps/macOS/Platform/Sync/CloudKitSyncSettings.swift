import AppDatabase
import CloudKit
import Foundation
import Observation

/// Account availability is checked without exposing SDK errors or server text to settings.
@MainActor
protocol CloudKitAccountChecking {
  func isAvailable(containerIdentifier: String) async -> Bool
}

struct SystemCloudKitAccountChecker: CloudKitAccountChecking {
  func isAvailable(containerIdentifier: String) async -> Bool {
    #if OHMYMONEY_CLOUDKIT
      return (try? await CKContainer(identifier: containerIdentifier).accountStatus()) == .available
    #else
      return false
    #endif
  }
}

/// Device-local opt-in and account state, shared by the Mac and phone settings.
@MainActor
@Observable
final class CloudKitSyncSettings {
  let isVisible: Bool
  private(set) var isEnabled: Bool
  private(set) var unavailableReasonKey: String?
  private let defaults: UserDefaults
  private let accountChecker: any CloudKitAccountChecking
  private let makeFolder: () -> TransportExchangeFolder?
  private var folder: TransportExchangeFolder?
  private var folderIdentifier: String?
  private(set) var preferenceRevision = 0
  private var accountCheck: Task<Bool, Never>?
  private var checkingIdentifier: String?
  private var accountCheckRevision = 0

  init(
    defaults: UserDefaults, isCompiledIn: Bool = CloudKitSync.isCompiledIn,
    accountChecker: any CloudKitAccountChecking = SystemCloudKitAccountChecker(),
    makeFolder: (() -> TransportExchangeFolder?)? = nil
  ) {
    self.defaults = defaults
    self.isVisible = isCompiledIn
    self.isEnabled = defaults.bool(forKey: CloudKitSync.enabledKey)
    self.accountChecker = accountChecker
    self.makeFolder = makeFolder ?? { CloudKitSync.makeFolder(defaults: defaults) }
  }

  func setEnabled(_ enabled: Bool) {
    guard isVisible else { return }
    preferenceRevision += 1
    isEnabled = enabled
    defaults.set(enabled, forKey: CloudKitSync.enabledKey)
    if !enabled { folder = nil }
  }

  /// A fresh check precedes every CloudKit exchange, including retries after account changes.
  /// Concurrent callers share one account check. An answer arriving after an opt-in change
  /// cannot re-enable the old folder.
  func refreshFolder() async -> TransportExchangeFolder? {
    guard isVisible else { return nil }
    let checking = preferenceRevision
    guard let identifier = CloudKitSync.containerIdentifier(defaults: defaults) else {
      unavailableReasonKey = "sync.cloudKit.unavailable"
      folder = nil
      return nil
    }
    let task: Task<Bool, Never>
    let checkRevision: Int
    if let accountCheck, checkingIdentifier == identifier {
      task = accountCheck
      checkRevision = accountCheckRevision
    } else {
      let checker = accountChecker
      task = Task { await checker.isAvailable(containerIdentifier: identifier) }
      accountCheck = task
      checkingIdentifier = identifier
      accountCheckRevision += 1
      checkRevision = accountCheckRevision
    }
    let available = await task.value
    if accountCheckRevision == checkRevision {
      accountCheck = nil
      checkingIdentifier = nil
    }
    guard checking == preferenceRevision,
      identifier == CloudKitSync.containerIdentifier(defaults: defaults)
    else { return folder }
    unavailableReasonKey = available ? nil : "sync.cloudKit.unavailable"
    guard isEnabled, available else {
      folder = nil
      return nil
    }
    if folder == nil || folderIdentifier != identifier {
      folder = makeFolder()
      folderIdentifier = identifier
    }
    return folder
  }
}
