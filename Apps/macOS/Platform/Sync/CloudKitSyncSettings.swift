import AppDatabase
import CloudKit
import Foundation
import Observation

/// Account availability is checked without exposing SDK errors or server text to settings.
@MainActor
protocol CloudKitAccountChecking {
  func isAvailable(containerIdentifier: String) async throws -> Bool
}

struct SystemCloudKitAccountChecker: CloudKitAccountChecking {
  func isAvailable(containerIdentifier: String) async throws -> Bool {
    #if OHMYMONEY_CLOUDKIT
      do {
        switch try await CKContainer(identifier: containerIdentifier).accountStatus() {
        case .available: return true
        case .noAccount: throw CloudKitFailure(reason: .notSignedIn)
        case .restricted: throw CloudKitFailure(reason: .notPermitted)
        case .couldNotDetermine, .temporarilyUnavailable: throw CloudKitFailure(reason: .other)
        @unknown default: throw CloudKitFailure(reason: .other)
        }
      } catch {
        throw CloudKitFailure.sanitized(error)
      }
    #else
      return false
    #endif
  }
}

/// Sync stays off until this device explicitly opts in.
@MainActor
@Observable
final class CloudKitSyncSettings {
  let isVisible: Bool
  private(set) var isEnabled: Bool
  private(set) var unavailableReason: CloudKitFailure.Reason?
  var unavailableReasonKey: String? { unavailableReason?.messageKey }

  func report(_ reason: CloudKitFailure.Reason) { unavailableReason = reason }
  private let defaults: UserDefaults
  private let accountChecker: any CloudKitAccountChecking
  private let makeFolder: () -> TransportExchangeFolder?
  private var folder: TransportExchangeFolder?
  private var folderIdentifier: String?
  private(set) var preferenceRevision = 0
  private var accountCheck: Task<Result<Bool, CloudKitFailure>, Never>?
  private var checkingIdentifier: String?
  private var accountCheckRevision = 0

  init(
    defaults: UserDefaults, isCompiledIn: Bool = CloudKitSync.isCompiledIn,
    accountChecker: any CloudKitAccountChecking = SystemCloudKitAccountChecker(),
    makeFolder: (() -> TransportExchangeFolder?)? = nil
  ) {
    self.defaults = defaults
    self.isVisible = isCompiledIn
    self.isEnabled = CloudKitSync.isEnabled(defaults: defaults)
    self.accountChecker = accountChecker
    self.makeFolder = makeFolder ?? { CloudKitSync.makeFolder(defaults: defaults) }
  }

  func setEnabled(_ enabled: Bool) {
    guard isVisible else { return }
    preferenceRevision += 1
    isEnabled = enabled
    defaults.set(enabled, forKey: CloudKitSync.enabledKey)
    if !enabled {
      folder = nil
      unavailableReason = nil
    }
  }

  /// A fresh check precedes every CloudKit exchange, including retries after account changes.
  /// Concurrent callers share one account check. An answer arriving after an opt-in change
  /// cannot re-enable the old folder.
  func refreshFolder() async -> TransportExchangeFolder? {
    guard isVisible, isEnabled else { return nil }
    let checking = preferenceRevision
    guard let identifier = CloudKitSync.containerIdentifier(defaults: defaults) else {
      unavailableReason = .other
      folder = nil
      return nil
    }
    let task: Task<Result<Bool, CloudKitFailure>, Never>
    let checkRevision: Int
    if let accountCheck, checkingIdentifier == identifier {
      task = accountCheck
      checkRevision = accountCheckRevision
    } else {
      let checker = accountChecker
      task = Task {
        do { return .success(try await checker.isAvailable(containerIdentifier: identifier)) } catch
        { return .failure(CloudKitFailure.sanitized(error)) }
      }
      accountCheck = task
      checkingIdentifier = identifier
      accountCheckRevision += 1
      checkRevision = accountCheckRevision
    }
    let result = await task.value
    if accountCheckRevision == checkRevision {
      accountCheck = nil
      checkingIdentifier = nil
    }
    guard checking == preferenceRevision,
      identifier == CloudKitSync.containerIdentifier(defaults: defaults)
    else { return folder }
    let available: Bool
    switch result {
    case .success(let value):
      available = value
      unavailableReason = value ? nil : .notSignedIn
    case .failure(let failure):
      available = false
      unavailableReason = failure.reason
    }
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
