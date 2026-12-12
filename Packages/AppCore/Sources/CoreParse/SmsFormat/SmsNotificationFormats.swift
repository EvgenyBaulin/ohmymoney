import CoreKit
import Foundation

extension SmsBuiltInFormats {
  // Separate operation patterns keep transfers and refunds from matching purchase templates.
  static let notificationFormats: [SmsFormat] = {
    let banks: [(String, BankBrand)] = [
      ("Сбер", .sber), ("Т-Банк", .tbank), ("Альфа-Банк", .alfa),
      ("ВТБ", .vtb), ("Озон Банк", .ozon), ("Яндекс Банк", .yandex),
    ]
    let money = #"([\d\s.,]+)\s*(₽|\$|€|RUB|USD|EUR)"#
    let shapes: [(String, String, [SmsColumn], BankOperation)] = [
      (
        "purchase", #"(?:Покупка|Оплата|Purchase) "# + money + #"[.,]\s+(.+?)"#,
        [.opOutcome, .opInstrument, .payee], .purchase
      ),
      (
        "refund", #"(?:Возврат покупки|Refund) "# + money + #"\.\s+(.+?)"#,
        [.opIncome, .opInstrument, .payee],
        .refund
      ),
      (
        "reversal", #"Отмена операции покупки "# + money + #"\.\s+(.+?)\.\s+Зачислено на карту"#,
        [.opIncome, .opInstrument, .payee], .refund
      ),
      (
        "sbp", #"Оплата (?:СБП|SBP) (.+?) "# + money, [.payee, .opOutcome, .opInstrument], .purchase
      ),
      (
        "phone", #"Перевод по номеру телефона получателю (.+?) "# + money,
        [.payee, .opOutcome, .opInstrument], .transferOut
      ),
      ("card", #"Перевод с карты на карту "# + money, [.opOutcome, .opInstrument], .transferOut),
      ("salary", #"(?:Зарплата|Salary) "# + money, [.opIncome, .opInstrument], .income),
      ("cashback", #"Кэшбэк "# + money, [.opIncome, .opInstrument], .income),
      ("fee", #"(?:Комиссия|Fee) "# + money, [.opOutcome, .opInstrument], .fee),
      (
        "cash", #"(?:Снятие наличных|Cash withdrawal) "# + money + #"\.\s+(?:Банкомат|ATM)"#,
        [.opOutcome, .opInstrument],
        .cashWithdrawal
      ),
    ]
    let examples = [
      "purchase": "Покупка 712,35 ₽. COMET GARDEN",
      "refund": "Возврат покупки 712,35 ₽. COMET GARDEN",
      "reversal": "Отмена операции покупки 712,35 ₽. COMET GARDEN. Зачислено на карту",
      "sbp": "Оплата СБП COMET GARDEN 712,35 ₽",
      "phone": "Перевод по номеру телефона получателю Зория Ф. 712,35 ₽",
      "card": "Перевод с карты на карту 712,35 ₽",
      "salary": "Зарплата 712,35 ₽", "cashback": "Кэшбэк 712,35 ₽",
      "fee": "Комиссия 712,35 ₽", "cash": "Снятие наличных 712,35 ₽. Банкомат",
    ]
    return banks.flatMap { name, bank in
      shapes.map { id, body, columns, operation in
        SmsFormat(
          id: "notification.\(bank.rawValue).\(id)", bank: bank,
          pattern: #"(?s)^(?:(\d{2}\.\d{2}\.\d{4}) (\d{2}:\d{2}) )?"#
            + NSRegularExpression.escapedPattern(for: name)
            + #": Карта \*(\d{4})\.\s+"# + body
            + #"\.\s+Доступно ([\d\s.,]+) ₽$"#,
          columns: [.date("dd.MM.yyyy"), .time, .card] + columns + [.balance],
          operation: operation,
          examples: examples[id].map {
            ["\(name): Карта *9042. \($0). Доступно 9218,43 ₽"]
          } ?? [])
      }
    }
  }()
}
