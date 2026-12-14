import CoreKit
import Foundation

// Matching operation days avoids warning about separate backdated purchases.
public enum RecentDuplicate {
  /// How long ago an operation was written for a new one to repeat it, in seconds.
  public static let window: TimeInterval = 5 * 60

  public static func match(
    of draft: TransactionDraft, among recent: [TransactionEntry], now: Date,
    calendar: CalendarContext = .system
  ) -> TransactionEntry? {
    guard draft.kind == .expense || draft.kind == .income, !draft.amount.isZero else { return nil }
    let earliest = now.addingTimeInterval(-window)
    return recent.filter { entry in
      let written = entry.transaction
      return written.deletedAt == nil && isTheOwnersOwn(written) && written.kind == draft.kind
        && written.amountE4 == draft.amount && written.currency == draft.currency
        && written.createdAt >= earliest && written.createdAt <= now
        && calendar.day(of: written.occurredAt, recordedIn: written.timeZoneId)
          == calendar.day(of: draft.occurredAt)
    }.max { $0.transaction.createdAt < $1.transaction.createdAt }
  }

  /// Written by the owner: no external id, or the link of a planned payment marked as paid.
  private static func isTheOwnersOwn(_ transaction: Transaction) -> Bool {
    guard let externalId = transaction.externalId else { return true }
    if case .scheduled = OperationLink(externalId: externalId) { return true }
    return false
  }
}
