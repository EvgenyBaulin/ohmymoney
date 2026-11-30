import CoreKit
import Foundation
import Testing

@testable import CoreCSV

private struct AccuracyStatementRow: Sendable {
  let csv: String
  let amount: String
  let currency: String
  let kind: String
  let merchant: String
  let card: String
}

@Suite("Synthetic statement accuracy")
struct AccuracyCorpusStatementTests {
  @Test func measure() {
    var report = AccuracyMeasurement()
    for row in Self.rows {
      let text = StatementFixtures.vtbHeader + "\n" + row.csv + "\n"
      var got: [String: String] = [:]
      if case .parsed(let result) = StatementImporter.parseCSV(Data(text.utf8)),
        let op = result.operations.first
      {
        got = [
          "amount": NSDecimalNumber(decimal: op.amount.decimal).stringValue,
          "currency": op.currency.code, "type": op.kind.rawValue,
          "day": op.moment.day.iso, "card": op.cardTail ?? "nil",
          "merchant": op.merchant ?? "nil",
        ]
      }
      report.record(
        row.csv, got: got,
        expected: [
          "amount": row.amount, "currency": row.currency, "type": row.kind,
          "day": "2026-11-24", "card": row.card, "merchant": row.merchant,
        ])
    }
    report.finish(
      "statement-vtb-csv",
      floors: [
        "amount": 36,
        "card": 36,
        "currency": 36,
        "day": 36,
        "merchant": 36,
        "type": 24,
      ])
  }

  private static let rows: [AccuracyStatementRow] = [
    .init(
      csv: "Учебный счёт;*8611;;24.11.2026 13:42;Списание;-1 723,40;USD;-1 "
        + "723,40;USD;0,00;0,00;ЛУНОБУЛКА;Оплата товаров и "
        + "услуг;Покупки;ЛУНОБУЛКА;5812;;Операция выполнена",
      amount: "-1723.4", currency: "USD", kind: "purchase", merchant: "ЛУНОБУЛКА", card: "8611"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Списание;-1 742,40;RUB;-1 "
        + "742,40;RUB;0,00;0,00;Исходящий перевод СБП;Исходящий перевод "
        + "СБП;;;;;Операция выполнена",
      amount: "-1742.4", currency: "RUB", kind: "sbpTransferOut", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;*8613;;24.11.2026 13:42;Зачисление;1 761,40;RUB;1 "
        + "761,40;RUB;0,00;0,00;ЛУНОБУЛКА;Возврат "
        + "покупки;;ЛУНОБУЛКА;;;Операция выполнена",
      amount: "1761.4",
      currency: "RUB",
      kind: "purchaseRefund",
      merchant: "ЛУНОБУЛКА",
      card: "8613"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Зачисление;1 780,40;RUB;1 "
        + "780,40;RUB;0,00;0,00;Кэшбэк;Кэшбэк;;;;;Операция выполнена",
      amount: "1780.4", currency: "RUB", kind: "cashbackPayout", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Списание;-1 799,40;RUB;-1 "
        + "799,40;RUB;0,00;0,00;Комиссия;Комиссия;;;;;Операция выполнена",
      amount: "-1799.4", currency: "RUB", kind: "bankFee", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Зачисление;1 818,40;RUB;1 "
        + "818,40;RUB;0,00;0,00;Внесение наличных через ATM;Внесение "
        + "наличных через ATM;;;;;Операция выполнена",
      amount: "1818.4", currency: "RUB", kind: "cashDeposit", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;*8617;;24.11.2026 13:42;Списание;-1 837,40;RUB;-1 "
        + "837,40;RUB;0,00;0,00;NEBULA KIOSK;Оплата товаров и "
        + "услуг;Покупки;NEBULA KIOSK;5812;;Операция выполнена",
      amount: "-1837.4", currency: "RUB", kind: "purchase", merchant: "NEBULA KIOSK", card: "8617"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Списание;-1 856,40;USD;-1 "
        + "856,40;USD;0,00;0,00;Исходящий перевод СБП;Исходящий перевод "
        + "СБП;;;;;Операция выполнена",
      amount: "-1856.4", currency: "USD", kind: "sbpTransferOut", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;*8619;;24.11.2026 13:42;Зачисление;1 875,40;RUB;1 "
        + "875,40;RUB;0,00;0,00;NEBULA KIOSK;Возврат покупки;;NEBULA "
        + "KIOSK;;;Операция выполнена",
      amount: "1875.4",
      currency: "RUB",
      kind: "purchaseRefund",
      merchant: "NEBULA KIOSK",
      card: "8619"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Зачисление;1 894,40;RUB;1 "
        + "894,40;RUB;0,00;0,00;Кэшбэк;Кэшбэк;;;;;Операция выполнена",
      amount: "1894.4", currency: "RUB", kind: "cashbackPayout", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Списание;-1 913,40;RUB;-1 "
        + "913,40;RUB;0,00;0,00;Комиссия;Комиссия;;;;;Операция выполнена",
      amount: "-1913.4", currency: "RUB", kind: "bankFee", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Зачисление;1 932,40;RUB;1 "
        + "932,40;RUB;0,00;0,00;Внесение наличных через ATM;Внесение "
        + "наличных через ATM;;;;;Операция выполнена",
      amount: "1932.4", currency: "RUB", kind: "cashDeposit", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;*8623;;24.11.2026 13:42;Списание;-1 951,40;RUB;-1 "
        + "951,40;RUB;0,00;0,00;ТУМАН МАРКЕТ;Оплата товаров и "
        + "услуг;Покупки;ТУМАН МАРКЕТ;5812;;Операция выполнена",
      amount: "-1951.4", currency: "RUB", kind: "purchase", merchant: "ТУМАН МАРКЕТ", card: "8623"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Списание;-1 970,40;RUB;-1 "
        + "970,40;RUB;0,00;0,00;Исходящий перевод СБП;Исходящий перевод "
        + "СБП;;;;;Операция выполнена",
      amount: "-1970.4", currency: "RUB", kind: "sbpTransferOut", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;*8625;;24.11.2026 13:42;Зачисление;1 989,40;USD;1 "
        + "989,40;USD;0,00;0,00;ТУМАН МАРКЕТ;Возврат покупки;;ТУМАН "
        + "МАРКЕТ;;;Операция выполнена",
      amount: "1989.4",
      currency: "USD",
      kind: "purchaseRefund",
      merchant: "ТУМАН МАРКЕТ",
      card: "8625"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Зачисление;2 008,40;RUB;2 "
        + "008,40;RUB;0,00;0,00;Кэшбэк;Кэшбэк;;;;;Операция выполнена",
      amount: "2008.4", currency: "RUB", kind: "cashbackPayout", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Списание;-2 027,40;RUB;-2 "
        + "027,40;RUB;0,00;0,00;Комиссия;Комиссия;;;;;Операция выполнена",
      amount: "-2027.4", currency: "RUB", kind: "bankFee", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Зачисление;2 046,40;RUB;2 "
        + "046,40;RUB;0,00;0,00;Внесение наличных через ATM;Внесение "
        + "наличных через ATM;;;;;Операция выполнена",
      amount: "2046.4", currency: "RUB", kind: "cashDeposit", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;*8629;;24.11.2026 13:42;Списание;-2 065,40;RUB;-2 "
        + "065,40;RUB;0,00;0,00;ЛУНОБУЛКА;Оплата товаров и "
        + "услуг;Покупки;ЛУНОБУЛКА;5812;;Операция выполнена",
      amount: "-2065.4", currency: "RUB", kind: "purchase", merchant: "ЛУНОБУЛКА", card: "8629"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Списание;-2 084,40;RUB;-2 "
        + "084,40;RUB;0,00;0,00;Исходящий перевод СБП;Исходящий перевод "
        + "СБП;;;;;Операция выполнена",
      amount: "-2084.4", currency: "RUB", kind: "sbpTransferOut", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;*8631;;24.11.2026 13:42;Зачисление;2 103,40;RUB;2 "
        + "103,40;RUB;0,00;0,00;ЛУНОБУЛКА;Возврат "
        + "покупки;;ЛУНОБУЛКА;;;Операция выполнена",
      amount: "2103.4",
      currency: "RUB",
      kind: "purchaseRefund",
      merchant: "ЛУНОБУЛКА",
      card: "8631"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Зачисление;2 122,40;USD;2 "
        + "122,40;USD;0,00;0,00;Кэшбэк;Кэшбэк;;;;;Операция выполнена",
      amount: "2122.4", currency: "USD", kind: "cashbackPayout", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Списание;-2 141,40;RUB;-2 "
        + "141,40;RUB;0,00;0,00;Комиссия;Комиссия;;;;;Операция выполнена",
      amount: "-2141.4", currency: "RUB", kind: "bankFee", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Зачисление;2 160,40;RUB;2 "
        + "160,40;RUB;0,00;0,00;Внесение наличных через ATM;Внесение "
        + "наличных через ATM;;;;;Операция выполнена",
      amount: "2160.4", currency: "RUB", kind: "cashDeposit", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;*8635;;24.11.2026 13:42;Списание;-2 179,40;RUB;-2 "
        + "179,40;RUB;0,00;0,00;NEBULA KIOSK;Оплата товаров и "
        + "услуг;Покупки;NEBULA KIOSK;5812;;Операция выполнена",
      amount: "-2179.4", currency: "RUB", kind: "purchase", merchant: "NEBULA KIOSK", card: "8635"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Списание;-2 198,40;RUB;-2 "
        + "198,40;RUB;0,00;0,00;Исходящий перевод СБП;Исходящий перевод "
        + "СБП;;;;;Операция выполнена",
      amount: "-2198.4", currency: "RUB", kind: "sbpTransferOut", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;*8637;;24.11.2026 13:42;Зачисление;2 217,40;RUB;2 "
        + "217,40;RUB;0,00;0,00;NEBULA KIOSK;Возврат покупки;;NEBULA "
        + "KIOSK;;;Операция выполнена",
      amount: "2217.4",
      currency: "RUB",
      kind: "purchaseRefund",
      merchant: "NEBULA KIOSK",
      card: "8637"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Зачисление;2 236,40;RUB;2 "
        + "236,40;RUB;0,00;0,00;Кэшбэк;Кэшбэк;;;;;Операция выполнена",
      amount: "2236.4", currency: "RUB", kind: "cashbackPayout", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Списание;-2 255,40;USD;-2 "
        + "255,40;USD;0,00;0,00;Комиссия;Комиссия;;;;;Операция выполнена",
      amount: "-2255.4", currency: "USD", kind: "bankFee", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Зачисление;2 274,40;RUB;2 "
        + "274,40;RUB;0,00;0,00;Внесение наличных через ATM;Внесение "
        + "наличных через ATM;;;;;Операция выполнена",
      amount: "2274.4", currency: "RUB", kind: "cashDeposit", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;*8641;;24.11.2026 13:42;Списание;-2 293,40;RUB;-2 "
        + "293,40;RUB;0,00;0,00;ТУМАН МАРКЕТ;Оплата товаров и "
        + "услуг;Покупки;ТУМАН МАРКЕТ;5812;;Операция выполнена",
      amount: "-2293.4", currency: "RUB", kind: "purchase", merchant: "ТУМАН МАРКЕТ", card: "8641"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Списание;-2 312,40;RUB;-2 "
        + "312,40;RUB;0,00;0,00;Исходящий перевод СБП;Исходящий перевод "
        + "СБП;;;;;Операция выполнена",
      amount: "-2312.4", currency: "RUB", kind: "sbpTransferOut", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;*8643;;24.11.2026 13:42;Зачисление;2 331,40;RUB;2 "
        + "331,40;RUB;0,00;0,00;ТУМАН МАРКЕТ;Возврат покупки;;ТУМАН "
        + "МАРКЕТ;;;Операция выполнена",
      amount: "2331.4",
      currency: "RUB",
      kind: "purchaseRefund",
      merchant: "ТУМАН МАРКЕТ",
      card: "8643"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Зачисление;2 350,40;RUB;2 "
        + "350,40;RUB;0,00;0,00;Кэшбэк;Кэшбэк;;;;;Операция выполнена",
      amount: "2350.4", currency: "RUB", kind: "cashbackPayout", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Списание;-2 369,40;RUB;-2 "
        + "369,40;RUB;0,00;0,00;Комиссия;Комиссия;;;;;Операция выполнена",
      amount: "-2369.4", currency: "RUB", kind: "bankFee", merchant: "nil", card: "nil"),
    .init(
      csv: "Учебный счёт;;;24.11.2026 13:42;Зачисление;2 388,40;USD;2 "
        + "388,40;USD;0,00;0,00;Внесение наличных через ATM;Внесение "
        + "наличных через ATM;;;;;Операция выполнена",
      amount: "2388.4", currency: "USD", kind: "cashDeposit", merchant: "nil", card: "nil"),
  ]
}
