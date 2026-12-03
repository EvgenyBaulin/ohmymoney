import CoreKit
import Foundation
import Testing

@testable import CoreCSV

private struct AccuracyStatementRow: Sendable {
  var header = StatementFixtures.vtbHeader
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
      let text = row.header + "\n" + row.csv + "\n"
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
      "statement-csv",
      floors: [
        "amount": 78,
        "card": 78,
        "currency": 78,
        "day": 78,
        "merchant": 78,
        "type": 78,
      ])
  }

  private static let rows: [AccuracyStatementRow] = [
    .init(
      header:
        "Название продукта,Карта,Номер счёта/Кредитного договора,Дата и время операции,Списание/Зачисление,Сумма в валюте операции,Валюта операции,Сумма в валюте счёта,Валюта счёта,Комиссия в валюте счёта,Кешбэк,Наименование операции,Тип операции,Категория,Наименование ТСП,Код МСС,Комментарий к операции,Статус операции",
      csv:
        "Учебный продукт,*9042,,24.11.2026,Зачисление,+801.25,RUB,+801.25,RUB,0,0,COMET; GARDEN A,Возврат покупки,,COMET; GARDEN A,5812,,Операция выполнена",
      amount: "801.25", currency: "RUB", kind: "purchaseRefund", merchant: "COMET; GARDEN A",
      card: "9042"),
    .init(
      header:
        "Название продукта\tКарта\tНомер счёта/Кредитного договора\tДата и время операции\tСписание/Зачисление\tСумма в валюте операции\tВалюта операции\tСумма в валюте счёта\tВалюта счёта\tКомиссия в валюте счёта\tКешбэк\tНаименование операции\tТип операции\tКатегория\tНаименование ТСП\tКод МСС\tКомментарий к операции\tСтатус операции",
      csv:
        "Учебный продукт\t*9042\t\t24.11.2026\tЗачисление\t+801.25\tRUB\t+801.25\tRUB\t0\t0\tCOMET; GARDEN A\tВозврат покупки\t\tCOMET; GARDEN A\t5812\t\tОперация выполнена",
      amount: "801.25", currency: "RUB", kind: "purchaseRefund", merchant: "COMET; GARDEN A",
      card: "9042"),
    .init(
      header:
        "Название продукта,Карта,Номер счёта/Кредитного договора,Дата и время операции,Списание/Зачисление,Сумма в валюте операции,Валюта операции,Сумма в валюте счёта,Валюта счёта,Комиссия в валюте счёта,Кешбэк,Наименование операции,Тип операции,Категория,Наименование ТСП,Код МСС,Комментарий к операции,Статус операции",
      csv:
        "Учебный продукт,*9042,,24.11.2026 09:17,Списание,-802.25,EUR,-802.25,RUB,0,0,COMET; GARDEN B,Оплата товаров и услуг,,COMET; GARDEN B,5812,,Операция выполнена",
      amount: "-802.25", currency: "EUR", kind: "purchase", merchant: "COMET; GARDEN B",
      card: "9042"),
    .init(
      header:
        "Название продукта\tКарта\tНомер счёта/Кредитного договора\tДата и время операции\tСписание/Зачисление\tСумма в валюте операции\tВалюта операции\tСумма в валюте счёта\tВалюта счёта\tКомиссия в валюте счёта\tКешбэк\tНаименование операции\tТип операции\tКатегория\tНаименование ТСП\tКод МСС\tКомментарий к операции\tСтатус операции",
      csv:
        "Учебный продукт\t*9042\t\t24.11.2026 09:17\tСписание\t-802.25\tEUR\t-802.25\tRUB\t0\t0\tCOMET; GARDEN B\tОплата товаров и услуг\t\tCOMET; GARDEN B\t5812\t\tОперация выполнена",
      amount: "-802.25", currency: "EUR", kind: "purchase", merchant: "COMET; GARDEN B",
      card: "9042"),
    .init(
      header:
        "Название продукта,Карта,Номер счёта/Кредитного договора,Дата и время операции,Списание/Зачисление,Сумма в валюте операции,Валюта операции,Сумма в валюте счёта,Валюта счёта,Комиссия в валюте счёта,Кешбэк,Наименование операции,Тип операции,Категория,Наименование ТСП,Код МСС,Комментарий к операции,Статус операции",
      csv:
        "Учебный продукт,*9042,,24.11.2026,Списание,-803.25,RUB,-803.25,RUB,0,0,COMET; GARDEN C,Оплата товаров и услуг,,COMET; GARDEN C,5812,,Операция выполнена",
      amount: "-803.25", currency: "RUB", kind: "purchase", merchant: "COMET; GARDEN C",
      card: "9042"),
    .init(
      header:
        "Название продукта\tКарта\tНомер счёта/Кредитного договора\tДата и время операции\tСписание/Зачисление\tСумма в валюте операции\tВалюта операции\tСумма в валюте счёта\tВалюта счёта\tКомиссия в валюте счёта\tКешбэк\tНаименование операции\tТип операции\tКатегория\tНаименование ТСП\tКод МСС\tКомментарий к операции\tСтатус операции",
      csv:
        "Учебный продукт\t*9042\t\t24.11.2026\tСписание\t-803.25\tRUB\t-803.25\tRUB\t0\t0\tCOMET; GARDEN C\tОплата товаров и услуг\t\tCOMET; GARDEN C\t5812\t\tОперация выполнена",
      amount: "-803.25", currency: "RUB", kind: "purchase", merchant: "COMET; GARDEN C",
      card: "9042"),
    .init(
      header:
        "Дата операции,Выполнено банком,Номер документа,Сумма в валюте операции (поступления),Сумма в валюте операции (расходы),Валюта операции,Сумма в валюте счета (поступления),Сумма в валюте счета (расходы),Валюта счета,Детали операции (назначение платежа),Номер карты",
      csv: "24.11.2026,25.11.2026,SYNTH0,,+911.75,USD,,+911.75,USD,COMET GARDEN A,*9042",
      amount: "-911.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN A", card: "9042"
    ),
    .init(
      header:
        "Дата операции\tВыполнено банком\tНомер документа\tСумма в валюте операции (поступления)\tСумма в валюте операции (расходы)\tВалюта операции\tСумма в валюте счета (поступления)\tСумма в валюте счета (расходы)\tВалюта счета\tДетали операции (назначение платежа)\tНомер карты",
      csv: "24.11.2026\t25.11.2026\tSYNTH0\t\t+911.75\tUSD\t\t+911.75\tUSD\tCOMET GARDEN A\t*9042",
      amount: "-911.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN A", card: "9042"
    ),
    .init(
      header:
        "Дата операции,Выполнено банком,Номер документа,Сумма в валюте операции (поступления),Сумма в валюте операции (расходы),Валюта операции,Сумма в валюте счета (поступления),Сумма в валюте счета (расходы),Валюта счета,Детали операции (назначение платежа),Номер карты",
      csv: "24.11.2026 09:17,25.11.2026,SYNTH1,,+912.75,USD,,+912.75,USD,COMET GARDEN B,*9042",
      amount: "-912.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN B", card: "9042"
    ),
    .init(
      header:
        "Дата операции\tВыполнено банком\tНомер документа\tСумма в валюте операции (поступления)\tСумма в валюте операции (расходы)\tВалюта операции\tСумма в валюте счета (поступления)\tСумма в валюте счета (расходы)\tВалюта счета\tДетали операции (назначение платежа)\tНомер карты",
      csv:
        "24.11.2026 09:17\t25.11.2026\tSYNTH1\t\t+912.75\tUSD\t\t+912.75\tUSD\tCOMET GARDEN B\t*9042",
      amount: "-912.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN B", card: "9042"
    ),
    .init(
      header:
        "Дата операции,Выполнено банком,Номер документа,Сумма в валюте операции (поступления),Сумма в валюте операции (расходы),Валюта операции,Сумма в валюте счета (поступления),Сумма в валюте счета (расходы),Валюта счета,Детали операции (назначение платежа),Номер карты",
      csv: "24.11.2026,25.11.2026,SYNTH2,,+913.75,USD,,+913.75,USD,COMET GARDEN C,*9042",
      amount: "-913.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN C", card: "9042"
    ),
    .init(
      header:
        "Дата операции\tВыполнено банком\tНомер документа\tСумма в валюте операции (поступления)\tСумма в валюте операции (расходы)\tВалюта операции\tСумма в валюте счета (поступления)\tСумма в валюте счета (расходы)\tВалюта счета\tДетали операции (назначение платежа)\tНомер карты",
      csv: "24.11.2026\t25.11.2026\tSYNTH2\t\t+913.75\tUSD\t\t+913.75\tUSD\tCOMET GARDEN C\t*9042",
      amount: "-913.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN C", card: "9042"
    ),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026;Зачисление;+801.25;RUB;+801.25;RUB;0;0;\"COMET; GARDEN A\";Возврат покупки;;\"COMET; GARDEN A\";5812;;Операция выполнена",
      amount: "801.25", currency: "RUB", kind: "purchaseRefund", merchant: "COMET; GARDEN A",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026 09:17;Списание;-802.25;EUR;-802.25;RUB;0;0;\"COMET; GARDEN B\";Оплата товаров и услуг;;\"COMET; GARDEN B\";5812;;Операция выполнена",
      amount: "-802.25", currency: "EUR", kind: "purchase", merchant: "COMET; GARDEN B",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026;Списание;-803.25;RUB;-803.25;RUB;0;0;\"COMET; GARDEN C\";Оплата товаров и услуг;;\"COMET; GARDEN C\";5812;;Операция выполнена",
      amount: "-803.25", currency: "RUB", kind: "purchase", merchant: "COMET; GARDEN C",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026 09:17;Зачисление;+804.25;EUR;+804.25;RUB;0;0;\"COMET; GARDEN D\";Возврат покупки;;\"COMET; GARDEN D\";5812;;Операция выполнена",
      amount: "804.25", currency: "EUR", kind: "purchaseRefund", merchant: "COMET; GARDEN D",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026;Списание;-805.25;RUB;-805.25;RUB;0;0;\"COMET; GARDEN E\";Оплата товаров и услуг;;\"COMET; GARDEN E\";5812;;Операция выполнена",
      amount: "-805.25", currency: "RUB", kind: "purchase", merchant: "COMET; GARDEN E",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026 09:17;Списание;-806.25;EUR;-806.25;RUB;0;0;\"COMET; GARDEN F\";Оплата товаров и услуг;;\"COMET; GARDEN F\";5812;;Операция выполнена",
      amount: "-806.25", currency: "EUR", kind: "purchase", merchant: "COMET; GARDEN F",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026;Зачисление;+807.25;RUB;+807.25;RUB;0;0;\"COMET; GARDEN G\";Возврат покупки;;\"COMET; GARDEN G\";5812;;Операция выполнена",
      amount: "807.25", currency: "RUB", kind: "purchaseRefund", merchant: "COMET; GARDEN G",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026 09:17;Списание;-808.25;EUR;-808.25;RUB;0;0;\"COMET; GARDEN H\";Оплата товаров и услуг;;\"COMET; GARDEN H\";5812;;Операция выполнена",
      amount: "-808.25", currency: "EUR", kind: "purchase", merchant: "COMET; GARDEN H",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026;Списание;-809.25;RUB;-809.25;RUB;0;0;\"COMET; GARDEN I\";Оплата товаров и услуг;;\"COMET; GARDEN I\";5812;;Операция выполнена",
      amount: "-809.25", currency: "RUB", kind: "purchase", merchant: "COMET; GARDEN I",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026 09:17;Зачисление;+810.25;EUR;+810.25;RUB;0;0;\"COMET; GARDEN J\";Возврат покупки;;\"COMET; GARDEN J\";5812;;Операция выполнена",
      amount: "810.25", currency: "EUR", kind: "purchaseRefund", merchant: "COMET; GARDEN J",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026;Списание;-811.25;RUB;-811.25;RUB;0;0;\"COMET; GARDEN K\";Оплата товаров и услуг;;\"COMET; GARDEN K\";5812;;Операция выполнена",
      amount: "-811.25", currency: "RUB", kind: "purchase", merchant: "COMET; GARDEN K",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026 09:17;Списание;-812.25;EUR;-812.25;RUB;0;0;\"COMET; GARDEN L\";Оплата товаров и услуг;;\"COMET; GARDEN L\";5812;;Операция выполнена",
      amount: "-812.25", currency: "EUR", kind: "purchase", merchant: "COMET; GARDEN L",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026;Зачисление;+813.25;RUB;+813.25;RUB;0;0;\"COMET; GARDEN M\";Возврат покупки;;\"COMET; GARDEN M\";5812;;Операция выполнена",
      amount: "813.25", currency: "RUB", kind: "purchaseRefund", merchant: "COMET; GARDEN M",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026 09:17;Списание;-814.25;EUR;-814.25;RUB;0;0;\"COMET; GARDEN N\";Оплата товаров и услуг;;\"COMET; GARDEN N\";5812;;Операция выполнена",
      amount: "-814.25", currency: "EUR", kind: "purchase", merchant: "COMET; GARDEN N",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026;Списание;-815.25;RUB;-815.25;RUB;0;0;\"COMET; GARDEN O\";Оплата товаров и услуг;;\"COMET; GARDEN O\";5812;;Операция выполнена",
      amount: "-815.25", currency: "RUB", kind: "purchase", merchant: "COMET; GARDEN O",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026 09:17;Зачисление;+816.25;EUR;+816.25;RUB;0;0;\"COMET; GARDEN P\";Возврат покупки;;\"COMET; GARDEN P\";5812;;Операция выполнена",
      amount: "816.25", currency: "EUR", kind: "purchaseRefund", merchant: "COMET; GARDEN P",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026;Списание;-817.25;RUB;-817.25;RUB;0;0;\"COMET; GARDEN Q\";Оплата товаров и услуг;;\"COMET; GARDEN Q\";5812;;Операция выполнена",
      amount: "-817.25", currency: "RUB", kind: "purchase", merchant: "COMET; GARDEN Q",
      card: "9042"),
    .init(
      csv:
        "Учебный продукт;*9042;;24.11.2026 09:17;Списание;-818.25;EUR;-818.25;RUB;0;0;\"COMET; GARDEN R\";Оплата товаров и услуг;;\"COMET; GARDEN R\";5812;;Операция выполнена",
      amount: "-818.25", currency: "EUR", kind: "purchase", merchant: "COMET; GARDEN R",
      card: "9042"),
    .init(
      header: StatementFixtures.raiffeisenHeader,
      csv: "24.11.2026;25.11.2026;SYNTH0;;+911.75;USD;;+911.75;USD;COMET GARDEN A;*9042",
      amount: "-911.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN A", card: "9042"
    ),
    .init(
      header: StatementFixtures.raiffeisenHeader,
      csv: "24.11.2026 09:17;25.11.2026;SYNTH1;;+912.75;USD;;+912.75;USD;COMET GARDEN B;*9042",
      amount: "-912.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN B", card: "9042"
    ),
    .init(
      header: StatementFixtures.raiffeisenHeader,
      csv: "24.11.2026;25.11.2026;SYNTH2;;+913.75;USD;;+913.75;USD;COMET GARDEN C;*9042",
      amount: "-913.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN C", card: "9042"
    ),
    .init(
      header: StatementFixtures.raiffeisenHeader,
      csv: "24.11.2026 09:17;25.11.2026;SYNTH3;;+914.75;USD;;+914.75;USD;COMET GARDEN D;*9042",
      amount: "-914.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN D", card: "9042"
    ),
    .init(
      header: StatementFixtures.raiffeisenHeader,
      csv: "24.11.2026;25.11.2026;SYNTH4;;+915.75;USD;;+915.75;USD;COMET GARDEN E;*9042",
      amount: "-915.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN E", card: "9042"
    ),
    .init(
      header: StatementFixtures.raiffeisenHeader,
      csv: "24.11.2026 09:17;25.11.2026;SYNTH5;;+916.75;USD;;+916.75;USD;COMET GARDEN F;*9042",
      amount: "-916.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN F", card: "9042"
    ),
    .init(
      header: StatementFixtures.raiffeisenHeader,
      csv: "24.11.2026;25.11.2026;SYNTH6;;+917.75;USD;;+917.75;USD;COMET GARDEN G;*9042",
      amount: "-917.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN G", card: "9042"
    ),
    .init(
      header: StatementFixtures.raiffeisenHeader,
      csv: "24.11.2026 09:17;25.11.2026;SYNTH7;;+918.75;USD;;+918.75;USD;COMET GARDEN H;*9042",
      amount: "-918.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN H", card: "9042"
    ),
    .init(
      header: StatementFixtures.raiffeisenHeader,
      csv: "24.11.2026;25.11.2026;SYNTH8;;+919.75;USD;;+919.75;USD;COMET GARDEN I;*9042",
      amount: "-919.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN I", card: "9042"
    ),
    .init(
      header: StatementFixtures.raiffeisenHeader,
      csv: "24.11.2026 09:17;25.11.2026;SYNTH9;;+920.75;USD;;+920.75;USD;COMET GARDEN J;*9042",
      amount: "-920.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN J", card: "9042"
    ),
    .init(
      header: StatementFixtures.raiffeisenHeader,
      csv: "24.11.2026;25.11.2026;SYNTH10;;+921.75;USD;;+921.75;USD;COMET GARDEN K;*9042",
      amount: "-921.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN K", card: "9042"
    ),
    .init(
      header: StatementFixtures.raiffeisenHeader,
      csv: "24.11.2026 09:17;25.11.2026;SYNTH11;;+922.75;USD;;+922.75;USD;COMET GARDEN L;*9042",
      amount: "-922.75", currency: "USD", kind: "purchase", merchant: "COMET GARDEN L", card: "9042"
    ),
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
