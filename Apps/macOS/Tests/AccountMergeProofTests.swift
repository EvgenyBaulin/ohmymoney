import AppCore
import AppDatabase
import XCTest

@testable import OhMyMoney

/// Answers every request with the answer a test set, and counts the requests.
private final class StubAuthenticator: LockAuthenticator, @unchecked Sendable {
  private let lock = NSLock()
  private let answer: LockAuthentication
  private var _requests = 0
  init(_ answer: LockAuthentication) { self.answer = answer }
  var requests: Int { lock.withLock { _requests } }
  func authenticate(reason: String) async -> LockAuthentication {
    lock.withLock {
      _requests += 1
      return answer
    }
  }
}

/// Merging a hidden account into a visible one shows its money, so it takes the proof of «Показать
/// скрытые»; the other way round, and hidden into hidden, ask nothing.
@MainActor
final class AccountMergeProofTests: XCTestCase {
  private var hidden: PaymentMethod {
    var account = PaymentMethod(name: "Vault")
    account.hidden = true
    return account
  }
  private let shown = PaymentMethod(name: "Open")

  func testOnlyHiddenIntoVisibleNeedsTheProofWhileCovered() {
    XCTAssertTrue(AccountMergeSheet.needsProof(source: hidden, target: shown, revealed: false))
    XCTAssertFalse(AccountMergeSheet.needsProof(source: hidden, target: shown, revealed: true))
    XCTAssertFalse(AccountMergeSheet.needsProof(source: shown, target: hidden, revealed: false))
    XCTAssertFalse(AccountMergeSheet.needsProof(source: shown, target: shown, revealed: false))
    XCTAssertFalse(AccountMergeSheet.needsProof(source: hidden, target: hidden, revealed: false))
    XCTAssertFalse(AccountMergeSheet.needsProof(source: hidden, target: nil, revealed: false))
  }

  func testARefusedProofMergesNothing() async {
    let authenticator = StubAuthenticator(.failed)
    let shield = PrivacyShield(authenticator: authenticator)
    shield.learn(accounts: [hidden, shown], cards: [])
    var merged = false
    let ran = await AccountMergeSheet.proceed(
      needsProof: true, prove: { await shield.reveal(reason: "test") }, perform: { merged = true })
    XCTAssertFalse(ran)
    XCTAssertFalse(merged)
    XCTAssertEqual(authenticator.requests, 1)
    XCTAssertFalse(shield.isRevealed)
  }

  func testAnAcceptedProofRevealsAndMerges() async {
    let authenticator = StubAuthenticator(.passed)
    let shield = PrivacyShield(authenticator: authenticator)
    shield.learn(accounts: [hidden, shown], cards: [])
    var merged = false
    let ran = await AccountMergeSheet.proceed(
      needsProof: true, prove: { await shield.reveal(reason: "test") }, perform: { merged = true })
    XCTAssertTrue(ran)
    XCTAssertTrue(merged)
    XCTAssertTrue(shield.isRevealed)
  }

  func testNoProofNeededNeverAsks() async {
    let authenticator = StubAuthenticator(.failed)
    var merged = false
    let ran = await AccountMergeSheet.proceed(
      needsProof: false, prove: { false }, perform: { merged = true })
    XCTAssertTrue(ran)
    XCTAssertTrue(merged)
    XCTAssertEqual(authenticator.requests, 0)
  }
}
