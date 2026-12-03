import CoreKit
import Foundation
import Testing

@testable import CoreParse

private struct AccuracyBankLine: Sendable {
  let text: String
  let bank: String
  let amount: String
  let currency: String
  let operation: String
  let merchant: String
  let tail: String
  let day: String
}

@Suite("Synthetic bank text accuracy")
struct AccuracyCorpusBankTests {
  @Test func measure() {
    var scan = AccuracyMeasurement()
    var formats = AccuracyMeasurement()
    let today = DateOnly(year: 2026, month: 11, day: 29)
    for item in Self.lines {
      let expected = [
        "amount": item.amount, "currency": item.currency, "type": item.operation,
        "bank": item.bank, "merchant": item.merchant, "card": item.tail,
        "day": item.day,
      ]
      let message = BankTextParser().parse(item.text, today: today)
      scan.record(item.text, got: fields(message), expected: expected)
      // Measure template coverage separately; fallback must not hide a missing SmsFormat.
      let formatted: BankMessage?
      switch SmsFormatLibrary.builtIn.outcome(for: item.text, today: today) {
      case .operation(let value): formatted = value
      default: formatted = nil
      }
      formats.record(item.text, got: fields(formatted), expected: expected)
    }
    scan.finish(
      "bank-scan",
      floors: [
        "amount": 240,
        "bank": 240,
        "card": 240,
        "currency": 240,
        "day": 240,
        "merchant": 240,
        "type": 240,
      ])
    formats.finish(
      "sms-formats",
      floors: [
        "amount": 240,
        "bank": 240,
        "card": 240,
        "currency": 240,
        "day": 240,
        "merchant": 240,
        "type": 240,
      ])
  }

  @Test func declinedPayments() {
    for bank in ["Сбер", "Т-Банк", "Альфа-Банк", "ВТБ", "Озон Банк", "Яндекс Банк"] {
      for status in [
        "Операция отклонена", "Недостаточно средств", "Payment declined", "Insufficient funds",
        "Платёж отклонен", "Платеж отклонён",
      ] {
        let text =
          "\(bank): Карта *9042. Покупка 712,35 ₽. COMET GARDEN. \(status). Доступно 18,43 ₽"
        #expect(BankTextParser().parse(text) == nil)
      }
    }
  }

  private func fields(_ message: BankMessage?) -> [String: String] {
    guard let message else { return [:] }
    return [
      "amount": NSDecimalNumber(decimal: message.money.amount.decimal).stringValue,
      "currency": message.money.currency.code, "type": message.operation.rawValue,
      "bank": message.bank.rawValue, "merchant": message.merchant ?? "nil",
      "card": message.cardLast4 ?? "nil", "day": message.day?.iso ?? "nil",
    ]
  }

  private static let lines: [AccuracyBankLine] = [
    .init(
      text:
        "24.11.2026 08:31 Сбер: Карта *6284.\nPurchase 211.25 USD.\nPETAL RADIO.\nДоступно 9321.50 ₽",
      bank: "sber", amount: "211.25", currency: "USD", operation: "purchase",
      merchant: "PETAL RADIO", tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Сбер: Карта *6284. Refund 212.25 EUR. PETAL RADIO. Доступно 9321.50 ₽",
      bank: "sber", amount: "212.25", currency: "EUR", operation: "refund", merchant: "PETAL RADIO",
      tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Сбер: Карта *6284.\nSalary 213.25 RUB.\nДоступно 9321.50 ₽",
      bank: "sber", amount: "213.25", currency: "RUB", operation: "income", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Сбер: Карта *6284. Cash withdrawal 214.25 RUB. ATM. Доступно 9321.50 ₽",
      bank: "sber", amount: "214.25", currency: "RUB", operation: "cashWithdrawal", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Сбер: Карта *6284.\nFee 215.25 RUB.\nДоступно 9321.50 ₽",
      bank: "sber", amount: "215.25", currency: "RUB", operation: "fee", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Сбер: Карта *6284. Перевод с карты на карту 216.25 ₽. Доступно 9321.50 ₽",
      bank: "sber", amount: "216.25", currency: "RUB", operation: "transferOut", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Сбер: Карта *6284.\nОплата СБП ТУМАНЦВЕТ 217.25 ₽.\nДоступно 9321.50 ₽",
      bank: "sber", amount: "217.25", currency: "RUB", operation: "purchase", merchant: "ТУМАНЦВЕТ",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Сбер: Карта *6284. Отмена операции покупки 218.25 ₽. ТУМАНЦВЕТ. Зачислено на карту. Доступно 9321.50 ₽",
      bank: "sber", amount: "218.25", currency: "RUB", operation: "refund", merchant: "ТУМАНЦВЕТ",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Сбер: Карта *6284.\nПокупка 219.25 €.\nPETAL CLOUD.\nДоступно 9321.50 ₽",
      bank: "sber", amount: "219.25", currency: "EUR", operation: "purchase",
      merchant: "PETAL CLOUD", tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Сбер: Карта *6284. Оплата 220.25 ₽. Сплит. Доступно 9321.50 ₽",
      bank: "sber", amount: "220.25", currency: "RUB", operation: "purchase", merchant: "Сплит",
      tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Сбер: Карта *6284.\nОплата 221.25 ₽.\nДолями.\nДоступно 9321.50 ₽",
      bank: "sber", amount: "221.25", currency: "RUB", operation: "purchase", merchant: "Долями",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Сбер: Карта *6284. Перевод по номеру телефона получателю Элия Ф. 222.25 ₽. Доступно 9321.50 ₽",
      bank: "sber", amount: "222.25", currency: "RUB", operation: "transferOut",
      merchant: "Элия Ф.", tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Т-Банк: Карта *6284.\nPurchase 251.25 USD.\nPETAL RADIO.\nДоступно 9321.50 ₽",
      bank: "tbank", amount: "251.25", currency: "USD", operation: "purchase",
      merchant: "PETAL RADIO", tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Т-Банк: Карта *6284. Refund 252.25 EUR. PETAL RADIO. Доступно 9321.50 ₽",
      bank: "tbank", amount: "252.25", currency: "EUR", operation: "refund",
      merchant: "PETAL RADIO", tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Т-Банк: Карта *6284.\nSalary 253.25 RUB.\nДоступно 9321.50 ₽",
      bank: "tbank", amount: "253.25", currency: "RUB", operation: "income", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Т-Банк: Карта *6284. Cash withdrawal 254.25 RUB. ATM. Доступно 9321.50 ₽",
      bank: "tbank", amount: "254.25", currency: "RUB", operation: "cashWithdrawal",
      merchant: "nil", tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Т-Банк: Карта *6284.\nFee 255.25 RUB.\nДоступно 9321.50 ₽",
      bank: "tbank", amount: "255.25", currency: "RUB", operation: "fee", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Т-Банк: Карта *6284. Перевод с карты на карту 256.25 ₽. Доступно 9321.50 ₽",
      bank: "tbank", amount: "256.25", currency: "RUB", operation: "transferOut", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Т-Банк: Карта *6284.\nОплата СБП ТУМАНЦВЕТ 257.25 ₽.\nДоступно 9321.50 ₽",
      bank: "tbank", amount: "257.25", currency: "RUB", operation: "purchase",
      merchant: "ТУМАНЦВЕТ", tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Т-Банк: Карта *6284. Отмена операции покупки 258.25 ₽. ТУМАНЦВЕТ. Зачислено на карту. Доступно 9321.50 ₽",
      bank: "tbank", amount: "258.25", currency: "RUB", operation: "refund", merchant: "ТУМАНЦВЕТ",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Т-Банк: Карта *6284.\nПокупка 259.25 €.\nPETAL CLOUD.\nДоступно 9321.50 ₽",
      bank: "tbank", amount: "259.25", currency: "EUR", operation: "purchase",
      merchant: "PETAL CLOUD", tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Т-Банк: Карта *6284. Оплата 260.25 ₽. Сплит. Доступно 9321.50 ₽",
      bank: "tbank", amount: "260.25", currency: "RUB", operation: "purchase", merchant: "Сплит",
      tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Т-Банк: Карта *6284.\nОплата 261.25 ₽.\nДолями.\nДоступно 9321.50 ₽",
      bank: "tbank", amount: "261.25", currency: "RUB", operation: "purchase", merchant: "Долями",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Т-Банк: Карта *6284. Перевод по номеру телефона получателю Элия Ф. 262.25 ₽. Доступно 9321.50 ₽",
      bank: "tbank", amount: "262.25", currency: "RUB", operation: "transferOut",
      merchant: "Элия Ф.", tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Альфа-Банк: Карта *6284.\nPurchase 291.25 USD.\nPETAL RADIO.\nДоступно 9321.50 ₽",
      bank: "alfa", amount: "291.25", currency: "USD", operation: "purchase",
      merchant: "PETAL RADIO", tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Альфа-Банк: Карта *6284. Refund 292.25 EUR. PETAL RADIO. Доступно 9321.50 ₽",
      bank: "alfa", amount: "292.25", currency: "EUR", operation: "refund", merchant: "PETAL RADIO",
      tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Альфа-Банк: Карта *6284.\nSalary 293.25 RUB.\nДоступно 9321.50 ₽",
      bank: "alfa", amount: "293.25", currency: "RUB", operation: "income", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Альфа-Банк: Карта *6284. Cash withdrawal 294.25 RUB. ATM. Доступно 9321.50 ₽",
      bank: "alfa", amount: "294.25", currency: "RUB", operation: "cashWithdrawal", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Альфа-Банк: Карта *6284.\nFee 295.25 RUB.\nДоступно 9321.50 ₽",
      bank: "alfa", amount: "295.25", currency: "RUB", operation: "fee", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Альфа-Банк: Карта *6284. Перевод с карты на карту 296.25 ₽. Доступно 9321.50 ₽",
      bank: "alfa", amount: "296.25", currency: "RUB", operation: "transferOut", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Альфа-Банк: Карта *6284.\nОплата СБП ТУМАНЦВЕТ 297.25 ₽.\nДоступно 9321.50 ₽",
      bank: "alfa", amount: "297.25", currency: "RUB", operation: "purchase", merchant: "ТУМАНЦВЕТ",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Альфа-Банк: Карта *6284. Отмена операции покупки 298.25 ₽. ТУМАНЦВЕТ. Зачислено на карту. Доступно 9321.50 ₽",
      bank: "alfa", amount: "298.25", currency: "RUB", operation: "refund", merchant: "ТУМАНЦВЕТ",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Альфа-Банк: Карта *6284.\nПокупка 299.25 €.\nPETAL CLOUD.\nДоступно 9321.50 ₽",
      bank: "alfa", amount: "299.25", currency: "EUR", operation: "purchase",
      merchant: "PETAL CLOUD", tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Альфа-Банк: Карта *6284. Оплата 300.25 ₽. Сплит. Доступно 9321.50 ₽",
      bank: "alfa", amount: "300.25", currency: "RUB", operation: "purchase", merchant: "Сплит",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Альфа-Банк: Карта *6284.\nОплата 301.25 ₽.\nДолями.\nДоступно 9321.50 ₽",
      bank: "alfa", amount: "301.25", currency: "RUB", operation: "purchase", merchant: "Долями",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Альфа-Банк: Карта *6284. Перевод по номеру телефона получателю Элия Ф. 302.25 ₽. Доступно 9321.50 ₽",
      bank: "alfa", amount: "302.25", currency: "RUB", operation: "transferOut",
      merchant: "Элия Ф.", tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 ВТБ: Карта *6284.\nPurchase 331.25 USD.\nPETAL RADIO.\nДоступно 9321.50 ₽",
      bank: "vtb", amount: "331.25", currency: "USD", operation: "purchase",
      merchant: "PETAL RADIO", tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 ВТБ: Карта *6284. Refund 332.25 EUR. PETAL RADIO. Доступно 9321.50 ₽",
      bank: "vtb", amount: "332.25", currency: "EUR", operation: "refund", merchant: "PETAL RADIO",
      tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 ВТБ: Карта *6284.\nSalary 333.25 RUB.\nДоступно 9321.50 ₽",
      bank: "vtb", amount: "333.25", currency: "RUB", operation: "income", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 ВТБ: Карта *6284. Cash withdrawal 334.25 RUB. ATM. Доступно 9321.50 ₽",
      bank: "vtb", amount: "334.25", currency: "RUB", operation: "cashWithdrawal", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 ВТБ: Карта *6284.\nFee 335.25 RUB.\nДоступно 9321.50 ₽", bank: "vtb",
      amount: "335.25", currency: "RUB", operation: "fee", merchant: "nil", tail: "6284",
      day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 ВТБ: Карта *6284. Перевод с карты на карту 336.25 ₽. Доступно 9321.50 ₽",
      bank: "vtb", amount: "336.25", currency: "RUB", operation: "transferOut", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 ВТБ: Карта *6284.\nОплата СБП ТУМАНЦВЕТ 337.25 ₽.\nДоступно 9321.50 ₽",
      bank: "vtb", amount: "337.25", currency: "RUB", operation: "purchase", merchant: "ТУМАНЦВЕТ",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 ВТБ: Карта *6284. Отмена операции покупки 338.25 ₽. ТУМАНЦВЕТ. Зачислено на карту. Доступно 9321.50 ₽",
      bank: "vtb", amount: "338.25", currency: "RUB", operation: "refund", merchant: "ТУМАНЦВЕТ",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 ВТБ: Карта *6284.\nПокупка 339.25 €.\nPETAL CLOUD.\nДоступно 9321.50 ₽",
      bank: "vtb", amount: "339.25", currency: "EUR", operation: "purchase",
      merchant: "PETAL CLOUD", tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 ВТБ: Карта *6284. Оплата 340.25 ₽. Сплит. Доступно 9321.50 ₽",
      bank: "vtb", amount: "340.25", currency: "RUB", operation: "purchase", merchant: "Сплит",
      tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 ВТБ: Карта *6284.\nОплата 341.25 ₽.\nДолями.\nДоступно 9321.50 ₽",
      bank: "vtb", amount: "341.25", currency: "RUB", operation: "purchase", merchant: "Долями",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 ВТБ: Карта *6284. Перевод по номеру телефона получателю Элия Ф. 342.25 ₽. Доступно 9321.50 ₽",
      bank: "vtb", amount: "342.25", currency: "RUB", operation: "transferOut", merchant: "Элия Ф.",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Озон Банк: Карта *6284.\nPurchase 371.25 USD.\nPETAL RADIO.\nДоступно 9321.50 ₽",
      bank: "ozon", amount: "371.25", currency: "USD", operation: "purchase",
      merchant: "PETAL RADIO", tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Озон Банк: Карта *6284. Refund 372.25 EUR. PETAL RADIO. Доступно 9321.50 ₽",
      bank: "ozon", amount: "372.25", currency: "EUR", operation: "refund", merchant: "PETAL RADIO",
      tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Озон Банк: Карта *6284.\nSalary 373.25 RUB.\nДоступно 9321.50 ₽",
      bank: "ozon", amount: "373.25", currency: "RUB", operation: "income", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Озон Банк: Карта *6284. Cash withdrawal 374.25 RUB. ATM. Доступно 9321.50 ₽",
      bank: "ozon", amount: "374.25", currency: "RUB", operation: "cashWithdrawal", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Озон Банк: Карта *6284.\nFee 375.25 RUB.\nДоступно 9321.50 ₽",
      bank: "ozon", amount: "375.25", currency: "RUB", operation: "fee", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Озон Банк: Карта *6284. Перевод с карты на карту 376.25 ₽. Доступно 9321.50 ₽",
      bank: "ozon", amount: "376.25", currency: "RUB", operation: "transferOut", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Озон Банк: Карта *6284.\nОплата СБП ТУМАНЦВЕТ 377.25 ₽.\nДоступно 9321.50 ₽",
      bank: "ozon", amount: "377.25", currency: "RUB", operation: "purchase", merchant: "ТУМАНЦВЕТ",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Озон Банк: Карта *6284. Отмена операции покупки 378.25 ₽. ТУМАНЦВЕТ. Зачислено на карту. Доступно 9321.50 ₽",
      bank: "ozon", amount: "378.25", currency: "RUB", operation: "refund", merchant: "ТУМАНЦВЕТ",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Озон Банк: Карта *6284.\nПокупка 379.25 €.\nPETAL CLOUD.\nДоступно 9321.50 ₽",
      bank: "ozon", amount: "379.25", currency: "EUR", operation: "purchase",
      merchant: "PETAL CLOUD", tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Озон Банк: Карта *6284. Оплата 380.25 ₽. Сплит. Доступно 9321.50 ₽",
      bank: "ozon", amount: "380.25", currency: "RUB", operation: "purchase", merchant: "Сплит",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Озон Банк: Карта *6284.\nОплата 381.25 ₽.\nДолями.\nДоступно 9321.50 ₽",
      bank: "ozon", amount: "381.25", currency: "RUB", operation: "purchase", merchant: "Долями",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Озон Банк: Карта *6284. Перевод по номеру телефона получателю Элия Ф. 382.25 ₽. Доступно 9321.50 ₽",
      bank: "ozon", amount: "382.25", currency: "RUB", operation: "transferOut",
      merchant: "Элия Ф.", tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Яндекс Банк: Карта *6284.\nPurchase 411.25 USD.\nPETAL RADIO.\nДоступно 9321.50 ₽",
      bank: "yandex", amount: "411.25", currency: "USD", operation: "purchase",
      merchant: "PETAL RADIO", tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Яндекс Банк: Карта *6284. Refund 412.25 EUR. PETAL RADIO. Доступно 9321.50 ₽",
      bank: "yandex", amount: "412.25", currency: "EUR", operation: "refund",
      merchant: "PETAL RADIO", tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Яндекс Банк: Карта *6284.\nSalary 413.25 RUB.\nДоступно 9321.50 ₽",
      bank: "yandex", amount: "413.25", currency: "RUB", operation: "income", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Яндекс Банк: Карта *6284. Cash withdrawal 414.25 RUB. ATM. Доступно 9321.50 ₽",
      bank: "yandex", amount: "414.25", currency: "RUB", operation: "cashWithdrawal",
      merchant: "nil", tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Яндекс Банк: Карта *6284.\nFee 415.25 RUB.\nДоступно 9321.50 ₽",
      bank: "yandex", amount: "415.25", currency: "RUB", operation: "fee", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Яндекс Банк: Карта *6284. Перевод с карты на карту 416.25 ₽. Доступно 9321.50 ₽",
      bank: "yandex", amount: "416.25", currency: "RUB", operation: "transferOut", merchant: "nil",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Яндекс Банк: Карта *6284.\nОплата СБП ТУМАНЦВЕТ 417.25 ₽.\nДоступно 9321.50 ₽",
      bank: "yandex", amount: "417.25", currency: "RUB", operation: "purchase",
      merchant: "ТУМАНЦВЕТ", tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Яндекс Банк: Карта *6284. Отмена операции покупки 418.25 ₽. ТУМАНЦВЕТ. Зачислено на карту. Доступно 9321.50 ₽",
      bank: "yandex", amount: "418.25", currency: "RUB", operation: "refund", merchant: "ТУМАНЦВЕТ",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Яндекс Банк: Карта *6284.\nПокупка 419.25 €.\nPETAL CLOUD.\nДоступно 9321.50 ₽",
      bank: "yandex", amount: "419.25", currency: "EUR", operation: "purchase",
      merchant: "PETAL CLOUD", tail: "6284", day: "2026-11-24"),
    .init(
      text: "24.11.2026 08:31 Яндекс Банк: Карта *6284. Оплата 420.25 ₽. Сплит. Доступно 9321.50 ₽",
      bank: "yandex", amount: "420.25", currency: "RUB", operation: "purchase", merchant: "Сплит",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Яндекс Банк: Карта *6284.\nОплата 421.25 ₽.\nДолями.\nДоступно 9321.50 ₽",
      bank: "yandex", amount: "421.25", currency: "RUB", operation: "purchase", merchant: "Долями",
      tail: "6284", day: "2026-11-24"),
    .init(
      text:
        "24.11.2026 08:31 Яндекс Банк: Карта *6284. Перевод по номеру телефона получателю Элия Ф. 422.25 ₽. Доступно 9321.50 ₽",
      bank: "yandex", amount: "422.25", currency: "RUB", operation: "transferOut",
      merchant: "Элия Ф.", tail: "6284", day: "2026-11-24"),

    .init(
      text:
        "25.11.2026 09:17 Сбер: Карта *9042. Покупка 712,35 ₽. КОМЕТНЫЙ САД. Доступно 9218,43 ₽",
      bank: "sber", amount: "712.35", currency: "RUB", operation: "purchase",
      merchant: "КОМЕТНЫЙ САД", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Сбер: Карта *9042. Возврат покупки 712,35 ₽. КОМЕТНЫЙ САД. Доступно 9218,43 ₽",
      bank: "sber", amount: "712.35", currency: "RUB", operation: "refund",
      merchant: "КОМЕТНЫЙ САД", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Сбер: Карта *9042. Перевод по номеру телефона получателю Зория Ф. 712,35 ₽. Доступно 9218,43 ₽",
      bank: "sber", amount: "712.35", currency: "RUB", operation: "transferOut",
      merchant: "Зория Ф.", tail: "9042", day: "2026-11-25"),
    .init(
      text: "25.11.2026 09:17 Сбер: Карта *9042. Зарплата 712,35 ₽. Доступно 9218,43 ₽",
      bank: "sber", amount: "712.35", currency: "RUB", operation: "income", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Сбер: Карта *9042. Снятие наличных 712,35 ₽. Банкомат. Доступно 9218,43 ₽",
      bank: "sber", amount: "712.35", currency: "RUB", operation: "cashWithdrawal", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text: "25.11.2026 09:17 Сбер: Карта *9042. Оплата 712,35 €, COMET GARDEN. Доступно 9218,43 ₽",
      bank: "sber", amount: "712.35", currency: "EUR", operation: "purchase",
      merchant: "COMET GARDEN", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Сбер: Карта *9042. Перевод с карты на карту 712,35 ₽. Доступно 9218,43 ₽",
      bank: "sber", amount: "712.35", currency: "RUB", operation: "transferOut", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Сбер: Карта *9042. Оплата СБП COMET GARDEN 712,35 ₽. Доступно 9218,43 ₽",
      bank: "sber", amount: "712.35", currency: "RUB", operation: "purchase",
      merchant: "COMET GARDEN", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Т-Банк: Карта *9042. Покупка 712,35 ₽. КОМЕТНЫЙ САД. Доступно 9218,43 ₽",
      bank: "tbank", amount: "712.35", currency: "RUB", operation: "purchase",
      merchant: "КОМЕТНЫЙ САД", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Т-Банк: Карта *9042. Возврат покупки 712,35 ₽. КОМЕТНЫЙ САД. Доступно 9218,43 ₽",
      bank: "tbank", amount: "712.35", currency: "RUB", operation: "refund",
      merchant: "КОМЕТНЫЙ САД", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Т-Банк: Карта *9042. Перевод по номеру телефона получателю Зория Ф. 712,35 ₽. Доступно 9218,43 ₽",
      bank: "tbank", amount: "712.35", currency: "RUB", operation: "transferOut",
      merchant: "Зория Ф.", tail: "9042", day: "2026-11-25"),
    .init(
      text: "25.11.2026 09:17 Т-Банк: Карта *9042. Зарплата 712,35 ₽. Доступно 9218,43 ₽",
      bank: "tbank", amount: "712.35", currency: "RUB", operation: "income", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Т-Банк: Карта *9042. Снятие наличных 712,35 ₽. Банкомат. Доступно 9218,43 ₽",
      bank: "tbank", amount: "712.35", currency: "RUB", operation: "cashWithdrawal",
      merchant: "nil", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Т-Банк: Карта *9042. Оплата 712,35 €, COMET GARDEN. Доступно 9218,43 ₽",
      bank: "tbank", amount: "712.35", currency: "EUR", operation: "purchase",
      merchant: "COMET GARDEN", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Т-Банк: Карта *9042. Перевод с карты на карту 712,35 ₽. Доступно 9218,43 ₽",
      bank: "tbank", amount: "712.35", currency: "RUB", operation: "transferOut", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Т-Банк: Карта *9042. Оплата СБП COMET GARDEN 712,35 ₽. Доступно 9218,43 ₽",
      bank: "tbank", amount: "712.35", currency: "RUB", operation: "purchase",
      merchant: "COMET GARDEN", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Альфа-Банк: Карта *9042. Покупка 712,35 ₽. КОМЕТНЫЙ САД. Доступно 9218,43 ₽",
      bank: "alfa", amount: "712.35", currency: "RUB", operation: "purchase",
      merchant: "КОМЕТНЫЙ САД", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Альфа-Банк: Карта *9042. Возврат покупки 712,35 ₽. КОМЕТНЫЙ САД. Доступно 9218,43 ₽",
      bank: "alfa", amount: "712.35", currency: "RUB", operation: "refund",
      merchant: "КОМЕТНЫЙ САД", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Альфа-Банк: Карта *9042. Перевод по номеру телефона получателю Зория Ф. 712,35 ₽. Доступно 9218,43 ₽",
      bank: "alfa", amount: "712.35", currency: "RUB", operation: "transferOut",
      merchant: "Зория Ф.", tail: "9042", day: "2026-11-25"),
    .init(
      text: "25.11.2026 09:17 Альфа-Банк: Карта *9042. Зарплата 712,35 ₽. Доступно 9218,43 ₽",
      bank: "alfa", amount: "712.35", currency: "RUB", operation: "income", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Альфа-Банк: Карта *9042. Снятие наличных 712,35 ₽. Банкомат. Доступно 9218,43 ₽",
      bank: "alfa", amount: "712.35", currency: "RUB", operation: "cashWithdrawal", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Альфа-Банк: Карта *9042. Оплата 712,35 €, COMET GARDEN. Доступно 9218,43 ₽",
      bank: "alfa", amount: "712.35", currency: "EUR", operation: "purchase",
      merchant: "COMET GARDEN", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Альфа-Банк: Карта *9042. Перевод с карты на карту 712,35 ₽. Доступно 9218,43 ₽",
      bank: "alfa", amount: "712.35", currency: "RUB", operation: "transferOut", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Альфа-Банк: Карта *9042. Оплата СБП COMET GARDEN 712,35 ₽. Доступно 9218,43 ₽",
      bank: "alfa", amount: "712.35", currency: "RUB", operation: "purchase",
      merchant: "COMET GARDEN", tail: "9042", day: "2026-11-25"),
    .init(
      text: "25.11.2026 09:17 ВТБ: Карта *9042. Покупка 712,35 ₽. КОМЕТНЫЙ САД. Доступно 9218,43 ₽",
      bank: "vtb", amount: "712.35", currency: "RUB", operation: "purchase",
      merchant: "КОМЕТНЫЙ САД", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 ВТБ: Карта *9042. Возврат покупки 712,35 ₽. КОМЕТНЫЙ САД. Доступно 9218,43 ₽",
      bank: "vtb", amount: "712.35", currency: "RUB", operation: "refund", merchant: "КОМЕТНЫЙ САД",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 ВТБ: Карта *9042. Перевод по номеру телефона получателю Зория Ф. 712,35 ₽. Доступно 9218,43 ₽",
      bank: "vtb", amount: "712.35", currency: "RUB", operation: "transferOut",
      merchant: "Зория Ф.", tail: "9042", day: "2026-11-25"),
    .init(
      text: "25.11.2026 09:17 ВТБ: Карта *9042. Зарплата 712,35 ₽. Доступно 9218,43 ₽", bank: "vtb",
      amount: "712.35", currency: "RUB", operation: "income", merchant: "nil", tail: "9042",
      day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 ВТБ: Карта *9042. Снятие наличных 712,35 ₽. Банкомат. Доступно 9218,43 ₽",
      bank: "vtb", amount: "712.35", currency: "RUB", operation: "cashWithdrawal", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text: "25.11.2026 09:17 ВТБ: Карта *9042. Оплата 712,35 €, COMET GARDEN. Доступно 9218,43 ₽",
      bank: "vtb", amount: "712.35", currency: "EUR", operation: "purchase",
      merchant: "COMET GARDEN", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 ВТБ: Карта *9042. Перевод с карты на карту 712,35 ₽. Доступно 9218,43 ₽",
      bank: "vtb", amount: "712.35", currency: "RUB", operation: "transferOut", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 ВТБ: Карта *9042. Оплата СБП COMET GARDEN 712,35 ₽. Доступно 9218,43 ₽",
      bank: "vtb", amount: "712.35", currency: "RUB", operation: "purchase",
      merchant: "COMET GARDEN", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Озон Банк: Карта *9042. Покупка 712,35 ₽. КОМЕТНЫЙ САД. Доступно 9218,43 ₽",
      bank: "ozon", amount: "712.35", currency: "RUB", operation: "purchase",
      merchant: "КОМЕТНЫЙ САД", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Озон Банк: Карта *9042. Возврат покупки 712,35 ₽. КОМЕТНЫЙ САД. Доступно 9218,43 ₽",
      bank: "ozon", amount: "712.35", currency: "RUB", operation: "refund",
      merchant: "КОМЕТНЫЙ САД", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Озон Банк: Карта *9042. Перевод по номеру телефона получателю Зория Ф. 712,35 ₽. Доступно 9218,43 ₽",
      bank: "ozon", amount: "712.35", currency: "RUB", operation: "transferOut",
      merchant: "Зория Ф.", tail: "9042", day: "2026-11-25"),
    .init(
      text: "25.11.2026 09:17 Озон Банк: Карта *9042. Зарплата 712,35 ₽. Доступно 9218,43 ₽",
      bank: "ozon", amount: "712.35", currency: "RUB", operation: "income", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Озон Банк: Карта *9042. Снятие наличных 712,35 ₽. Банкомат. Доступно 9218,43 ₽",
      bank: "ozon", amount: "712.35", currency: "RUB", operation: "cashWithdrawal", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Озон Банк: Карта *9042. Оплата 712,35 €, COMET GARDEN. Доступно 9218,43 ₽",
      bank: "ozon", amount: "712.35", currency: "EUR", operation: "purchase",
      merchant: "COMET GARDEN", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Озон Банк: Карта *9042. Перевод с карты на карту 712,35 ₽. Доступно 9218,43 ₽",
      bank: "ozon", amount: "712.35", currency: "RUB", operation: "transferOut", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Озон Банк: Карта *9042. Оплата СБП COMET GARDEN 712,35 ₽. Доступно 9218,43 ₽",
      bank: "ozon", amount: "712.35", currency: "RUB", operation: "purchase",
      merchant: "COMET GARDEN", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Яндекс Банк: Карта *9042. Покупка 712,35 ₽. КОМЕТНЫЙ САД. Доступно 9218,43 ₽",
      bank: "yandex", amount: "712.35", currency: "RUB", operation: "purchase",
      merchant: "КОМЕТНЫЙ САД", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Яндекс Банк: Карта *9042. Возврат покупки 712,35 ₽. КОМЕТНЫЙ САД. Доступно 9218,43 ₽",
      bank: "yandex", amount: "712.35", currency: "RUB", operation: "refund",
      merchant: "КОМЕТНЫЙ САД", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Яндекс Банк: Карта *9042. Перевод по номеру телефона получателю Зория Ф. 712,35 ₽. Доступно 9218,43 ₽",
      bank: "yandex", amount: "712.35", currency: "RUB", operation: "transferOut",
      merchant: "Зория Ф.", tail: "9042", day: "2026-11-25"),
    .init(
      text: "25.11.2026 09:17 Яндекс Банк: Карта *9042. Зарплата 712,35 ₽. Доступно 9218,43 ₽",
      bank: "yandex", amount: "712.35", currency: "RUB", operation: "income", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Яндекс Банк: Карта *9042. Снятие наличных 712,35 ₽. Банкомат. Доступно 9218,43 ₽",
      bank: "yandex", amount: "712.35", currency: "RUB", operation: "cashWithdrawal",
      merchant: "nil", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Яндекс Банк: Карта *9042. Оплата 712,35 €, COMET GARDEN. Доступно 9218,43 ₽",
      bank: "yandex", amount: "712.35", currency: "EUR", operation: "purchase",
      merchant: "COMET GARDEN", tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Яндекс Банк: Карта *9042. Перевод с карты на карту 712,35 ₽. Доступно 9218,43 ₽",
      bank: "yandex", amount: "712.35", currency: "RUB", operation: "transferOut", merchant: "nil",
      tail: "9042", day: "2026-11-25"),
    .init(
      text:
        "25.11.2026 09:17 Яндекс Банк: Карта *9042. Оплата СБП COMET GARDEN 712,35 ₽. Доступно 9218,43 ₽",
      bank: "yandex", amount: "712.35", currency: "RUB", operation: "purchase",
      merchant: "COMET GARDEN", tail: "9042", day: "2026-11-25"),
    .init(
      text: "Сбер: Карта *7301. Покупка 1 341,40 ₽. ЛУНОБУЛКА. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1341.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "ЛУНОБУЛКА",
      tail: "7301",
      day: "nil"),
    .init(
      text: "Сбер: Карта *7302. Оплата SBP NEBULA KIOSK 1 358,40 ₽. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1358.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "NEBULA KIOSK",
      tail: "7302",
      day: "nil"),
    .init(
      text: "Сбер: Карта *7303. Перевод по номеру телефона получателю Лира Ф. "
        + "1 375,40 ₽. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1375.4",
      currency: "RUB",
      operation: "transferOut",
      merchant: "Лира Ф.",
      tail: "7303",
      day: "nil"),
    .init(
      text: "Сбер: Карта *7304. Оплата 1 392,40 $, MOONBUN. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1392.4",
      currency: "USD",
      operation: "purchase",
      merchant: "MOONBUN",
      tail: "7304",
      day: "nil"),
    .init(
      text: "Сбер: Карта *7305. Отмена операции покупки 1 409,40 ₽. "
        + "ЛУНОБУЛКА. Зачислено на карту. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1409.4",
      currency: "RUB",
      operation: "refund",
      merchant: "ЛУНОБУЛКА",
      tail: "7305",
      day: "nil"),
    .init(
      text: "Сбер: Карта *7306. Кэшбэк 1 426,40 ₽. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1426.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7306",
      day: "nil"),
    .init(
      text: "Сбер: Карта *7307. Комиссия 1 443,40 ₽. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1443.4",
      currency: "RUB",
      operation: "fee",
      merchant: "nil",
      tail: "7307",
      day: "nil"),
    .init(
      text: "Сбер: Карта *7308. Возврат покупки 1 460,40 ₽. MOONBUN. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1460.4",
      currency: "RUB",
      operation: "refund",
      merchant: "MOONBUN",
      tail: "7308",
      day: "nil"),
    .init(
      text: "Сбер: Карта *7309. Зарплата 1 477,40 ₽. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1477.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7309",
      day: "nil"),
    .init(
      text: "Сбер: Карта *7310. Снятие наличных 1 494,40 ₽. Банкомат. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1494.4",
      currency: "RUB",
      operation: "cashWithdrawal",
      merchant: "nil",
      tail: "7310",
      day: "nil"),
    .init(
      text: "24.11.2026 13:42 Сбер: Карта *7311. Покупка 1 511,40 ₽. ТУМАН "
        + "МАРКЕТ. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1511.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "ТУМАН МАРКЕТ",
      tail: "7311",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Сбер: Карта *7312. Оплата SBP MOONBUN 1 528,40 "
        + "₽. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1528.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "MOONBUN",
      tail: "7312",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Сбер: Карта *7313. Перевод по номеру телефона "
        + "получателю Лира Ф. 1 545,40 ₽. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1545.4",
      currency: "RUB",
      operation: "transferOut",
      merchant: "Лира Ф.",
      tail: "7313",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Сбер: Карта *7314. Оплата 1 562,40 $, NEBULA "
        + "KIOSK. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1562.4",
      currency: "USD",
      operation: "purchase",
      merchant: "NEBULA KIOSK",
      tail: "7314",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Сбер: Карта *7315. Отмена операции покупки 1 "
        + "579,40 ₽. ТУМАН МАРКЕТ. Зачислено на карту. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1579.4",
      currency: "RUB",
      operation: "refund",
      merchant: "ТУМАН МАРКЕТ",
      tail: "7315",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Сбер: Карта *7316. Кэшбэк 1 596,40 ₽. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1596.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7316",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Сбер: Карта *7317. Комиссия 1 613,40 ₽. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1613.4",
      currency: "RUB",
      operation: "fee",
      merchant: "nil",
      tail: "7317",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Сбер: Карта *7318. Возврат покупки 1 630,40 ₽. "
        + "NEBULA KIOSK. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1630.4",
      currency: "RUB",
      operation: "refund",
      merchant: "NEBULA KIOSK",
      tail: "7318",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Сбер: Карта *7319. Зарплата 1 647,40 ₽. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1647.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7319",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Сбер: Карта *7320. Снятие наличных 1 664,40 ₽. "
        + "Банкомат. Доступно 48 719,23 ₽",
      bank: "sber",
      amount: "1664.4",
      currency: "RUB",
      operation: "cashWithdrawal",
      merchant: "nil",
      tail: "7320",
      day: "2026-11-24"),
    .init(
      text: "Т-Банк: Карта *7321. Покупка 1 681,40 ₽. ЛУНОБУЛКА. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1681.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "ЛУНОБУЛКА",
      tail: "7321",
      day: "nil"),
    .init(
      text: "Т-Банк: Карта *7322. Оплата SBP NEBULA KIOSK 1 698,40 ₽. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1698.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "NEBULA KIOSK",
      tail: "7322",
      day: "nil"),
    .init(
      text: "Т-Банк: Карта *7323. Перевод по номеру телефона получателю Лира "
        + "Ф. 1 715,40 ₽. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1715.4",
      currency: "RUB",
      operation: "transferOut",
      merchant: "Лира Ф.",
      tail: "7323",
      day: "nil"),
    .init(
      text: "Т-Банк: Карта *7324. Оплата 1 732,40 $, MOONBUN. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1732.4",
      currency: "USD",
      operation: "purchase",
      merchant: "MOONBUN",
      tail: "7324",
      day: "nil"),
    .init(
      text: "Т-Банк: Карта *7325. Отмена операции покупки 1 749,40 ₽. "
        + "ЛУНОБУЛКА. Зачислено на карту. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1749.4",
      currency: "RUB",
      operation: "refund",
      merchant: "ЛУНОБУЛКА",
      tail: "7325",
      day: "nil"),
    .init(
      text: "Т-Банк: Карта *7326. Кэшбэк 1 766,40 ₽. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1766.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7326",
      day: "nil"),
    .init(
      text: "Т-Банк: Карта *7327. Комиссия 1 783,40 ₽. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1783.4",
      currency: "RUB",
      operation: "fee",
      merchant: "nil",
      tail: "7327",
      day: "nil"),
    .init(
      text: "Т-Банк: Карта *7328. Возврат покупки 1 800,40 ₽. MOONBUN. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1800.4",
      currency: "RUB",
      operation: "refund",
      merchant: "MOONBUN",
      tail: "7328",
      day: "nil"),
    .init(
      text: "Т-Банк: Карта *7329. Зарплата 1 817,40 ₽. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1817.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7329",
      day: "nil"),
    .init(
      text: "Т-Банк: Карта *7330. Снятие наличных 1 834,40 ₽. Банкомат. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1834.4",
      currency: "RUB",
      operation: "cashWithdrawal",
      merchant: "nil",
      tail: "7330",
      day: "nil"),
    .init(
      text: "24.11.2026 13:42 Т-Банк: Карта *7331. Покупка 1 851,40 ₽. ТУМАН "
        + "МАРКЕТ. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1851.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "ТУМАН МАРКЕТ",
      tail: "7331",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Т-Банк: Карта *7332. Оплата SBP MOONBUN 1 "
        + "868,40 ₽. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1868.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "MOONBUN",
      tail: "7332",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Т-Банк: Карта *7333. Перевод по номеру телефона "
        + "получателю Лира Ф. 1 885,40 ₽. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1885.4",
      currency: "RUB",
      operation: "transferOut",
      merchant: "Лира Ф.",
      tail: "7333",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Т-Банк: Карта *7334. Оплата 1 902,40 $, NEBULA "
        + "KIOSK. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1902.4",
      currency: "USD",
      operation: "purchase",
      merchant: "NEBULA KIOSK",
      tail: "7334",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Т-Банк: Карта *7335. Отмена операции покупки 1 "
        + "919,40 ₽. ТУМАН МАРКЕТ. Зачислено на карту. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1919.4",
      currency: "RUB",
      operation: "refund",
      merchant: "ТУМАН МАРКЕТ",
      tail: "7335",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Т-Банк: Карта *7336. Кэшбэк 1 936,40 ₽. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1936.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7336",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Т-Банк: Карта *7337. Комиссия 1 953,40 ₽. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1953.4",
      currency: "RUB",
      operation: "fee",
      merchant: "nil",
      tail: "7337",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Т-Банк: Карта *7338. Возврат покупки 1 970,40 "
        + "₽. NEBULA KIOSK. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1970.4",
      currency: "RUB",
      operation: "refund",
      merchant: "NEBULA KIOSK",
      tail: "7338",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Т-Банк: Карта *7339. Зарплата 1 987,40 ₽. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "1987.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7339",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Т-Банк: Карта *7340. Снятие наличных 2 004,40 "
        + "₽. Банкомат. Доступно 48 719,23 ₽",
      bank: "tbank",
      amount: "2004.4",
      currency: "RUB",
      operation: "cashWithdrawal",
      merchant: "nil",
      tail: "7340",
      day: "2026-11-24"),
    .init(
      text: "Альфа-Банк: Карта *7341. Покупка 2 021,40 ₽. ЛУНОБУЛКА. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2021.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "ЛУНОБУЛКА",
      tail: "7341",
      day: "nil"),
    .init(
      text: "Альфа-Банк: Карта *7342. Оплата SBP NEBULA KIOSK 2 038,40 ₽. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2038.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "NEBULA KIOSK",
      tail: "7342",
      day: "nil"),
    .init(
      text: "Альфа-Банк: Карта *7343. Перевод по номеру телефона получателю "
        + "Лира Ф. 2 055,40 ₽. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2055.4",
      currency: "RUB",
      operation: "transferOut",
      merchant: "Лира Ф.",
      tail: "7343",
      day: "nil"),
    .init(
      text: "Альфа-Банк: Карта *7344. Оплата 2 072,40 $, MOONBUN. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2072.4",
      currency: "USD",
      operation: "purchase",
      merchant: "MOONBUN",
      tail: "7344",
      day: "nil"),
    .init(
      text: "Альфа-Банк: Карта *7345. Отмена операции покупки 2 089,40 ₽. "
        + "ЛУНОБУЛКА. Зачислено на карту. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2089.4",
      currency: "RUB",
      operation: "refund",
      merchant: "ЛУНОБУЛКА",
      tail: "7345",
      day: "nil"),
    .init(
      text: "Альфа-Банк: Карта *7346. Кэшбэк 2 106,40 ₽. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2106.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7346",
      day: "nil"),
    .init(
      text: "Альфа-Банк: Карта *7347. Комиссия 2 123,40 ₽. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2123.4",
      currency: "RUB",
      operation: "fee",
      merchant: "nil",
      tail: "7347",
      day: "nil"),
    .init(
      text: "Альфа-Банк: Карта *7348. Возврат покупки 2 140,40 ₽. MOONBUN. "
        + "Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2140.4",
      currency: "RUB",
      operation: "refund",
      merchant: "MOONBUN",
      tail: "7348",
      day: "nil"),
    .init(
      text: "Альфа-Банк: Карта *7349. Зарплата 2 157,40 ₽. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2157.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7349",
      day: "nil"),
    .init(
      text: "Альфа-Банк: Карта *7350. Снятие наличных 2 174,40 ₽. Банкомат. "
        + "Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2174.4",
      currency: "RUB",
      operation: "cashWithdrawal",
      merchant: "nil",
      tail: "7350",
      day: "nil"),
    .init(
      text: "24.11.2026 13:42 Альфа-Банк: Карта *7351. Покупка 2 191,40 ₽. "
        + "ТУМАН МАРКЕТ. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2191.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "ТУМАН МАРКЕТ",
      tail: "7351",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Альфа-Банк: Карта *7352. Оплата SBP MOONBUN 2 "
        + "208,40 ₽. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2208.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "MOONBUN",
      tail: "7352",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Альфа-Банк: Карта *7353. Перевод по номеру "
        + "телефона получателю Лира Ф. 2 225,40 ₽. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2225.4",
      currency: "RUB",
      operation: "transferOut",
      merchant: "Лира Ф.",
      tail: "7353",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Альфа-Банк: Карта *7354. Оплата 2 242,40 $, "
        + "NEBULA KIOSK. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2242.4",
      currency: "USD",
      operation: "purchase",
      merchant: "NEBULA KIOSK",
      tail: "7354",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Альфа-Банк: Карта *7355. Отмена операции "
        + "покупки 2 259,40 ₽. ТУМАН МАРКЕТ. Зачислено на карту. Доступно "
        + "48 719,23 ₽",
      bank: "alfa",
      amount: "2259.4",
      currency: "RUB",
      operation: "refund",
      merchant: "ТУМАН МАРКЕТ",
      tail: "7355",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Альфа-Банк: Карта *7356. Кэшбэк 2 276,40 ₽. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2276.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7356",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Альфа-Банк: Карта *7357. Комиссия 2 293,40 ₽. "
        + "Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2293.4",
      currency: "RUB",
      operation: "fee",
      merchant: "nil",
      tail: "7357",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Альфа-Банк: Карта *7358. Возврат покупки 2 "
        + "310,40 ₽. NEBULA KIOSK. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2310.4",
      currency: "RUB",
      operation: "refund",
      merchant: "NEBULA KIOSK",
      tail: "7358",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Альфа-Банк: Карта *7359. Зарплата 2 327,40 ₽. "
        + "Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2327.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7359",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Альфа-Банк: Карта *7360. Снятие наличных 2 "
        + "344,40 ₽. Банкомат. Доступно 48 719,23 ₽",
      bank: "alfa",
      amount: "2344.4",
      currency: "RUB",
      operation: "cashWithdrawal",
      merchant: "nil",
      tail: "7360",
      day: "2026-11-24"),
    .init(
      text: "ВТБ: Карта *7361. Покупка 2 361,40 ₽. ЛУНОБУЛКА. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2361.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "ЛУНОБУЛКА",
      tail: "7361",
      day: "nil"),
    .init(
      text: "ВТБ: Карта *7362. Оплата SBP NEBULA KIOSK 2 378,40 ₽. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2378.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "NEBULA KIOSK",
      tail: "7362",
      day: "nil"),
    .init(
      text: "ВТБ: Карта *7363. Перевод по номеру телефона получателю Лира Ф. "
        + "2 395,40 ₽. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2395.4",
      currency: "RUB",
      operation: "transferOut",
      merchant: "Лира Ф.",
      tail: "7363",
      day: "nil"),
    .init(
      text: "ВТБ: Карта *7364. Оплата 2 412,40 $, MOONBUN. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2412.4",
      currency: "USD",
      operation: "purchase",
      merchant: "MOONBUN",
      tail: "7364",
      day: "nil"),
    .init(
      text: "ВТБ: Карта *7365. Отмена операции покупки 2 429,40 ₽. ЛУНОБУЛКА. "
        + "Зачислено на карту. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2429.4",
      currency: "RUB",
      operation: "refund",
      merchant: "ЛУНОБУЛКА",
      tail: "7365",
      day: "nil"),
    .init(
      text: "ВТБ: Карта *7366. Кэшбэк 2 446,40 ₽. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2446.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7366",
      day: "nil"),
    .init(
      text: "ВТБ: Карта *7367. Комиссия 2 463,40 ₽. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2463.4",
      currency: "RUB",
      operation: "fee",
      merchant: "nil",
      tail: "7367",
      day: "nil"),
    .init(
      text: "ВТБ: Карта *7368. Возврат покупки 2 480,40 ₽. MOONBUN. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2480.4",
      currency: "RUB",
      operation: "refund",
      merchant: "MOONBUN",
      tail: "7368",
      day: "nil"),
    .init(
      text: "ВТБ: Карта *7369. Зарплата 2 497,40 ₽. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2497.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7369",
      day: "nil"),
    .init(
      text: "ВТБ: Карта *7370. Снятие наличных 2 514,40 ₽. Банкомат. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2514.4",
      currency: "RUB",
      operation: "cashWithdrawal",
      merchant: "nil",
      tail: "7370",
      day: "nil"),
    .init(
      text: "24.11.2026 13:42 ВТБ: Карта *7371. Покупка 2 531,40 ₽. ТУМАН "
        + "МАРКЕТ. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2531.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "ТУМАН МАРКЕТ",
      tail: "7371",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 ВТБ: Карта *7372. Оплата SBP MOONBUN 2 548,40 "
        + "₽. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2548.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "MOONBUN",
      tail: "7372",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 ВТБ: Карта *7373. Перевод по номеру телефона "
        + "получателю Лира Ф. 2 565,40 ₽. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2565.4",
      currency: "RUB",
      operation: "transferOut",
      merchant: "Лира Ф.",
      tail: "7373",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 ВТБ: Карта *7374. Оплата 2 582,40 $, NEBULA "
        + "KIOSK. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2582.4",
      currency: "USD",
      operation: "purchase",
      merchant: "NEBULA KIOSK",
      tail: "7374",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 ВТБ: Карта *7375. Отмена операции покупки 2 "
        + "599,40 ₽. ТУМАН МАРКЕТ. Зачислено на карту. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2599.4",
      currency: "RUB",
      operation: "refund",
      merchant: "ТУМАН МАРКЕТ",
      tail: "7375",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 ВТБ: Карта *7376. Кэшбэк 2 616,40 ₽. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2616.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7376",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 ВТБ: Карта *7377. Комиссия 2 633,40 ₽. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2633.4",
      currency: "RUB",
      operation: "fee",
      merchant: "nil",
      tail: "7377",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 ВТБ: Карта *7378. Возврат покупки 2 650,40 ₽. "
        + "NEBULA KIOSK. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2650.4",
      currency: "RUB",
      operation: "refund",
      merchant: "NEBULA KIOSK",
      tail: "7378",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 ВТБ: Карта *7379. Зарплата 2 667,40 ₽. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2667.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7379",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 ВТБ: Карта *7380. Снятие наличных 2 684,40 ₽. "
        + "Банкомат. Доступно 48 719,23 ₽",
      bank: "vtb",
      amount: "2684.4",
      currency: "RUB",
      operation: "cashWithdrawal",
      merchant: "nil",
      tail: "7380",
      day: "2026-11-24"),
    .init(
      text: "Озон Банк: Карта *7381. Покупка 2 701,40 ₽. ЛУНОБУЛКА. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2701.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "ЛУНОБУЛКА",
      tail: "7381",
      day: "nil"),
    .init(
      text: "Озон Банк: Карта *7382. Оплата SBP NEBULA KIOSK 2 718,40 ₽. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2718.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "NEBULA KIOSK",
      tail: "7382",
      day: "nil"),
    .init(
      text: "Озон Банк: Карта *7383. Перевод по номеру телефона получателю "
        + "Лира Ф. 2 735,40 ₽. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2735.4",
      currency: "RUB",
      operation: "transferOut",
      merchant: "Лира Ф.",
      tail: "7383",
      day: "nil"),
    .init(
      text: "Озон Банк: Карта *7384. Оплата 2 752,40 $, MOONBUN. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2752.4",
      currency: "USD",
      operation: "purchase",
      merchant: "MOONBUN",
      tail: "7384",
      day: "nil"),
    .init(
      text: "Озон Банк: Карта *7385. Отмена операции покупки 2 769,40 ₽. "
        + "ЛУНОБУЛКА. Зачислено на карту. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2769.4",
      currency: "RUB",
      operation: "refund",
      merchant: "ЛУНОБУЛКА",
      tail: "7385",
      day: "nil"),
    .init(
      text: "Озон Банк: Карта *7386. Кэшбэк 2 786,40 ₽. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2786.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7386",
      day: "nil"),
    .init(
      text: "Озон Банк: Карта *7387. Комиссия 2 803,40 ₽. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2803.4",
      currency: "RUB",
      operation: "fee",
      merchant: "nil",
      tail: "7387",
      day: "nil"),
    .init(
      text: "Озон Банк: Карта *7388. Возврат покупки 2 820,40 ₽. MOONBUN. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2820.4",
      currency: "RUB",
      operation: "refund",
      merchant: "MOONBUN",
      tail: "7388",
      day: "nil"),
    .init(
      text: "Озон Банк: Карта *7389. Зарплата 2 837,40 ₽. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2837.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7389",
      day: "nil"),
    .init(
      text: "Озон Банк: Карта *7390. Снятие наличных 2 854,40 ₽. Банкомат. "
        + "Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2854.4",
      currency: "RUB",
      operation: "cashWithdrawal",
      merchant: "nil",
      tail: "7390",
      day: "nil"),
    .init(
      text: "24.11.2026 13:42 Озон Банк: Карта *7391. Покупка 2 871,40 ₽. "
        + "ТУМАН МАРКЕТ. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2871.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "ТУМАН МАРКЕТ",
      tail: "7391",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Озон Банк: Карта *7392. Оплата SBP MOONBUN 2 "
        + "888,40 ₽. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2888.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "MOONBUN",
      tail: "7392",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Озон Банк: Карта *7393. Перевод по номеру "
        + "телефона получателю Лира Ф. 2 905,40 ₽. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2905.4",
      currency: "RUB",
      operation: "transferOut",
      merchant: "Лира Ф.",
      tail: "7393",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Озон Банк: Карта *7394. Оплата 2 922,40 $, "
        + "NEBULA KIOSK. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2922.4",
      currency: "USD",
      operation: "purchase",
      merchant: "NEBULA KIOSK",
      tail: "7394",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Озон Банк: Карта *7395. Отмена операции покупки "
        + "2 939,40 ₽. ТУМАН МАРКЕТ. Зачислено на карту. Доступно 48 719,23 "
        + "₽",
      bank: "ozon",
      amount: "2939.4",
      currency: "RUB",
      operation: "refund",
      merchant: "ТУМАН МАРКЕТ",
      tail: "7395",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Озон Банк: Карта *7396. Кэшбэк 2 956,40 ₽. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2956.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7396",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Озон Банк: Карта *7397. Комиссия 2 973,40 ₽. "
        + "Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2973.4",
      currency: "RUB",
      operation: "fee",
      merchant: "nil",
      tail: "7397",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Озон Банк: Карта *7398. Возврат покупки 2 "
        + "990,40 ₽. NEBULA KIOSK. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "2990.4",
      currency: "RUB",
      operation: "refund",
      merchant: "NEBULA KIOSK",
      tail: "7398",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Озон Банк: Карта *7399. Зарплата 3 007,40 ₽. "
        + "Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "3007.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7399",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Озон Банк: Карта *7400. Снятие наличных 3 "
        + "024,40 ₽. Банкомат. Доступно 48 719,23 ₽",
      bank: "ozon",
      amount: "3024.4",
      currency: "RUB",
      operation: "cashWithdrawal",
      merchant: "nil",
      tail: "7400",
      day: "2026-11-24"),
    .init(
      text: "Яндекс Банк: Карта *7401. Покупка 3 041,40 ₽. ЛУНОБУЛКА. Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3041.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "ЛУНОБУЛКА",
      tail: "7401",
      day: "nil"),
    .init(
      text: "Яндекс Банк: Карта *7402. Оплата SBP NEBULA KIOSK 3 058,40 ₽. "
        + "Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3058.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "NEBULA KIOSK",
      tail: "7402",
      day: "nil"),
    .init(
      text: "Яндекс Банк: Карта *7403. Перевод по номеру телефона получателю "
        + "Лира Ф. 3 075,40 ₽. Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3075.4",
      currency: "RUB",
      operation: "transferOut",
      merchant: "Лира Ф.",
      tail: "7403",
      day: "nil"),
    .init(
      text: "Яндекс Банк: Карта *7404. Оплата 3 092,40 $, MOONBUN. Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3092.4",
      currency: "USD",
      operation: "purchase",
      merchant: "MOONBUN",
      tail: "7404",
      day: "nil"),
    .init(
      text: "Яндекс Банк: Карта *7405. Отмена операции покупки 3 109,40 ₽. "
        + "ЛУНОБУЛКА. Зачислено на карту. Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3109.4",
      currency: "RUB",
      operation: "refund",
      merchant: "ЛУНОБУЛКА",
      tail: "7405",
      day: "nil"),
    .init(
      text: "Яндекс Банк: Карта *7406. Кэшбэк 3 126,40 ₽. Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3126.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7406",
      day: "nil"),
    .init(
      text: "Яндекс Банк: Карта *7407. Комиссия 3 143,40 ₽. Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3143.4",
      currency: "RUB",
      operation: "fee",
      merchant: "nil",
      tail: "7407",
      day: "nil"),
    .init(
      text: "Яндекс Банк: Карта *7408. Возврат покупки 3 160,40 ₽. MOONBUN. "
        + "Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3160.4",
      currency: "RUB",
      operation: "refund",
      merchant: "MOONBUN",
      tail: "7408",
      day: "nil"),
    .init(
      text: "Яндекс Банк: Карта *7409. Зарплата 3 177,40 ₽. Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3177.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7409",
      day: "nil"),
    .init(
      text: "Яндекс Банк: Карта *7410. Снятие наличных 3 194,40 ₽. Банкомат. "
        + "Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3194.4",
      currency: "RUB",
      operation: "cashWithdrawal",
      merchant: "nil",
      tail: "7410",
      day: "nil"),
    .init(
      text: "24.11.2026 13:42 Яндекс Банк: Карта *7411. Покупка 3 211,40 ₽. "
        + "ТУМАН МАРКЕТ. Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3211.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "ТУМАН МАРКЕТ",
      tail: "7411",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Яндекс Банк: Карта *7412. Оплата SBP MOONBUN 3 "
        + "228,40 ₽. Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3228.4",
      currency: "RUB",
      operation: "purchase",
      merchant: "MOONBUN",
      tail: "7412",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Яндекс Банк: Карта *7413. Перевод по номеру "
        + "телефона получателю Лира Ф. 3 245,40 ₽. Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3245.4",
      currency: "RUB",
      operation: "transferOut",
      merchant: "Лира Ф.",
      tail: "7413",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Яндекс Банк: Карта *7414. Оплата 3 262,40 $, "
        + "NEBULA KIOSK. Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3262.4",
      currency: "USD",
      operation: "purchase",
      merchant: "NEBULA KIOSK",
      tail: "7414",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Яндекс Банк: Карта *7415. Отмена операции "
        + "покупки 3 279,40 ₽. ТУМАН МАРКЕТ. Зачислено на карту. Доступно "
        + "48 719,23 ₽",
      bank: "yandex",
      amount: "3279.4",
      currency: "RUB",
      operation: "refund",
      merchant: "ТУМАН МАРКЕТ",
      tail: "7415",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Яндекс Банк: Карта *7416. Кэшбэк 3 296,40 ₽. "
        + "Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3296.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7416",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Яндекс Банк: Карта *7417. Комиссия 3 313,40 ₽. "
        + "Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3313.4",
      currency: "RUB",
      operation: "fee",
      merchant: "nil",
      tail: "7417",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Яндекс Банк: Карта *7418. Возврат покупки 3 "
        + "330,40 ₽. NEBULA KIOSK. Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3330.4",
      currency: "RUB",
      operation: "refund",
      merchant: "NEBULA KIOSK",
      tail: "7418",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Яндекс Банк: Карта *7419. Зарплата 3 347,40 ₽. "
        + "Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3347.4",
      currency: "RUB",
      operation: "income",
      merchant: "nil",
      tail: "7419",
      day: "2026-11-24"),
    .init(
      text: "24.11.2026 13:42 Яндекс Банк: Карта *7420. Снятие наличных 3 "
        + "364,40 ₽. Банкомат. Доступно 48 719,23 ₽",
      bank: "yandex",
      amount: "3364.4",
      currency: "RUB",
      operation: "cashWithdrawal",
      merchant: "nil",
      tail: "7420",
      day: "2026-11-24"),
  ]
}
