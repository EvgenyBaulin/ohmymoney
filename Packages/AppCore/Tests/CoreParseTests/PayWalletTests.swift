import CoreKit
import Foundation
import Testing

@testable import CoreParse

/// Question 97 (В): a payment through SberPay, T-Pay, Mir Pay or an SBP QR is tagged in the note;
/// the card it is bound to stays the account.
@Suite("Pay wallets")
struct PayWalletTests {
  @Test func eachWalletIsRecognisedInItsSpellings() {
    #expect(PayWallet.detect(in: "Оплата SberPay COMET GARDEN") == .sberPay)
    #expect(PayWallet.detect(in: "оплата СберПэй, магазин") == .sberPay)
    #expect(PayWallet.detect(in: "Покупка T-Pay 100 ₽") == .tPay)
    #expect(PayWallet.detect(in: "Т-Pay Пятёрочка") == .tPay)
    #expect(PayWallet.detect(in: "Mir Pay KOFE") == .mirPay)
    #expect(PayWallet.detect(in: "Оплата по QR СБП") == .sbpQR)
    #expect(PayWallet.detect(in: "Покупка 712,35 ₽. COMET GARDEN") == nil)
  }

  @Test func theTagGoesAfterTheNoteOnce() {
    #expect(PayWallet.sberPay.tagged("Кофе") == "Кофе · SberPay")
    #expect(PayWallet.sberPay.tagged(nil) == "SberPay")
    #expect(PayWallet.sberPay.tagged("Кофе · SberPay") == "Кофе · SberPay")
  }

  @Test func aMessageNamingAWalletStoresTheTagAndKeepsItsCard() throws {
    let message = try #require(
      BankTextParser().parse(
        "Сбер: Карта *1234. Оплата SberPay 712,35 ₽. COMET GARDEN. Доступно 5000 ₽", today: nil))
    #expect(message.wallet == .sberPay)
    #expect(message.storedFields?.wallet == .sberPay)
    #expect(message.cardLast4 == "1234")
  }
}
