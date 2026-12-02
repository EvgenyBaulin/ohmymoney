import AppCore
import CloudKit

/// Only a fixed reason crosses the CloudKit boundary; server text can contain private data.
struct CloudKitFailure: ExchangeTransportFailure, Equatable {
  enum Reason: String, CaseIterable, Sendable {
    case notSignedIn
    case quota
    case network
    case notPermitted
    case other

    var messageKey: String { "sync.cloudKit.error.\(rawValue)" }
  }

  let reason: Reason

  static func sanitized(_ error: any Error) -> CloudKitFailure {
    if let failure = error as? CloudKitFailure { return failure }
    guard let error = error as? CKError else { return CloudKitFailure(reason: .other) }
    AppLog.warning(
      "sync.cloudKit.failed", .db, "iCloud exchange failed",
      [LogPair("code", .count(error.code.rawValue))])
    return CloudKitFailure(reason: reason(for: error))
  }

  private static func reason(for error: CKError, depth: Int = 0) -> Reason {
    switch error.code {
    case .notAuthenticated: return .notSignedIn
    case .quotaExceeded: return .quota
    case .networkFailure, .networkUnavailable, .serviceUnavailable, .requestRateLimited:
      return .network
    case .permissionFailure, .managedAccountRestricted, .missingEntitlement:
      return .notPermitted
    case .partialFailure where depth < 3:
      let reasons = (error.partialErrorsByItemID ?? [:]).values.compactMap { error -> Reason? in
        guard let error = error as? CKError else { return nil }
        return reason(for: error, depth: depth + 1)
      }
      return Reason.allCases.first { $0 != .other && reasons.contains($0) } ?? .other
    default: return .other
    }
  }
}
