import AppCore
import AppDatabase
import Foundation
import Observation

@MainActor
@Observable
final class ScreenshotImportModel {
  enum Confirmation: Equatable { case duplicate, otherAccount }

  private(set) var confirmation: Confirmation?
  private(set) var failed = false
  private let environment: AppEnvironment
  private let store: TransactionsStore
  private var purchase: RecognizedPurchase?
  private var confirmedDuplicate = false
  private var confirmedOtherAccount = false

  init(environment: AppEnvironment, store: TransactionsStore) {
    self.environment = environment
    self.store = store
  }

  func create(_ item: RecognizedPurchase) -> UUID? {
    cancel()
    failed = false
    purchase = item
    return advance()
  }

  func confirm() -> UUID? {
    switch confirmation {
    case .duplicate: confirmedDuplicate = true
    case .otherAccount: confirmedOtherAccount = true
    case nil: return nil
    }
    confirmation = nil
    return advance()
  }

  func cancel() {
    purchase = nil
    confirmation = nil
    confirmedDuplicate = false
    confirmedOtherAccount = false
  }

  private func advance() -> UUID? {
    guard let purchase, let repository = environment.transactions else { return nil }
    do {
      // Reading again after each answer prevents a stale preview from hiding a new duplicate.
      let entries = try repository.entries(from: .distantPast, to: .distantFuture)
      let candidates = ScreenshotMatch.candidates(entries: entries, transfers: [])
      let proposal = ImportMatch.propose(
        purchase, among: candidates, calendar: environment.calendar)
      switch ImportMatch.resolve(
        .createNew(
          confirmedDuplicate: confirmedDuplicate, confirmedOtherAccount: confirmedOtherAccount),
        for: proposal)
      {
      case .failure(.duplicateNeedsConfirmation):
        confirmation = .duplicate
        return nil
      case .failure(.otherAccountNeedsConfirmation):
        confirmation = .otherAccount
        return nil
      case .failure, .success(.supplement), .success(.open): return nil
      case .success(.create): break
      }
      guard var draft = ImportMatch.draft(for: purchase, calendar: environment.calendar)
      else { return nil }
      environment.applyRate(to: &draft)
      var entry = try draft.materialize(
        now: environment.now(), timeZone: environment.calendar.timeZone,
        rublesConverter: environment.rublesConverter(for: draft))
      entry.transaction.source = "screenshot"
      let saved = store.writeStatement {
        guard store.save(entry) else { return false }
        guard purchase.file != nil else { return true }
        switch store.supplement(
          entry.id, with: purchase, kind: .other, calendar: environment.calendar)
        {
        case .supplemented, .nothingToAdd: return true
        case .gone, .refused, .failed: return false
        }
      }
      guard saved else { failed = true; return nil }
      cancel()
      return entry.id
    } catch {
      failed = true
      return nil
    }
  }
}
