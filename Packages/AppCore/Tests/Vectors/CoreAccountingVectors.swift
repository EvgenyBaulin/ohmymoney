// The vectors are recorded on macOS, and the bytes are checked against the Foundation and ICU
// of macOS; on Linux the Rust core checks the same files (core-rust-linux.yml).
#if canImport(Darwin)

  import CoreAccounting
  import CoreAnalytics
  import CoreKit
  import CoreSample
  import Foundation
  import Testing

  @Suite("CoreAccounting vectors")
  struct CoreAccountingVectors {
    @Test func histories() throws {
      let calendar = CalendarContext.utc
      let today = DateOnly(year: 2026, month: 9, day: 18)
      let now = calendar.endOfDay(today)
      for seed in [UInt64(7), 42, 20_260_918] {
        for months in [6, 24] {
          let sample = SampleDataGenerator(seed: seed).generate(
            months: months, endingOn: today, now: now, calendar: calendar, language: "en"
          ).withAccounts(seed: seed, calendar: calendar, language: "en", now: now)
          let dataset = Dataset(
            entries: sample.entries, links: sample.links, categories: sample.categories,
            people: sample.people, places: sample.places, events: sample.events,
            paymentMethods: sample.paymentMethods, debts: sample.debts, goals: sample.goals,
            planning: sample.planningBook,
            settings: AnalyticsSettings(cashbackCategoryId: sample.cashbackCategoryId),
            transfers: sample.transfers, accountGroups: sample.accountGroups)
          let ledger = Ledger(dataset: dataset, calendar: calendar)
          let balances = AccountBalances.build(
            entries: sample.entries, transfers: sample.transfers, debtEntries: sample.debtEntries,
            debts: dataset.debtsById, reconciliations: sample.reconciliations,
            balances: sample.reconciledBalances, accounts: sample.paymentMethods,
            tree: ledger.tree, now: now, calendar: calendar)
          let monthKeys = Array(
            Set(
              MonthKey.range(sample.firstDay.monthKey, through: today.monthKey)
                + ledger.rows.map(\.month))
          ).sorted()
          let totals: [[String: Any]] = monthKeys.map { month in
            let period = Period.month(month)
            return [
              "monthStart": month.firstDay.iso,
              "income": VectorFile.money(ledger.income(in: period)),
              "myExpenses": VectorFile.money(ledger.expenses(in: period.range)),
            ]
          }
          let pairs: [[String: Any]] = balances.keys.sorted().map { key in
            [
              "accountId": key.accountId.uuidString, "currency": key.currency.code,
              "amount": VectorFile.nullable(balances.balance(key, at: now).map(VectorFile.money)),
            ]
          }
          let rows: [[String: Any]] = ledger.rows.map { row in
            [
              "amount": VectorFile.money(row.amountE4),
              "amountRub": VectorFile.money(row.amountRubE4),
              "contribution": VectorFile.money(row.contribution), "date": row.day.iso,
              "kind": row.kind.rawValue, "monthStart": row.month.firstDay.iso,
              "currency": row.currency.code,
              "refunded": VectorFile.money(row.refundedE4),
              "refundedRub": VectorFile.money(row.refundedRubE4),
              "occurredAt": VectorFile.instant(row.occurredAt),
              "categoryId": VectorFile.nullable(row.categoryId?.uuidString),
              "partId": row.partId.uuidString, "transactionId": row.transactionId.uuidString,
            ]
          }
          let input: [String: Any] = [
            "categories": try encoded(sample.categories), "entries": try encoded(sample.entries),
            "links": try encoded(sample.links), "debts": try encoded(sample.debts),
            "accounts": try encoded(sample.paymentMethods),
            "transfers": try encoded(sample.transfers),
            "debtEntries": try encoded(sample.debtEntries),
            "reconciliations": try encoded(sample.reconciliations),
            "reconciledBalances": try encoded(sample.reconciledBalances),
            "cashbackCategoryId": sample.cashbackCategoryId.uuidString,
            "historyMonths": months, "seed": String(seed), "today": today.iso,
            "now": VectorFile.instant(now), "timeZone": "UTC", "language": "en",
          ]
          try VectorFile.check(
            "CoreAccounting/ledger-\(seed)-\(months)",
            cases: [
              ["input": input, "expected": ["months": totals, "balances": pairs, "rows": rows]]
            ])
        }
      }
    }

    /// Money's Codable shape is replaced with an exact decimal string throughout the input.
    private func encoded<T: Encodable>(_ value: T) throws -> Any {
      let encoder = JSONEncoder()
      encoder.dateEncodingStrategy = .custom { date, encoder in
        var container = encoder.singleValueContainer()
        try container.encode(VectorFile.instant(date))
      }
      return normalize(
        try JSONSerialization.jsonObject(with: encoder.encode(value), options: .fragmentsAllowed))
    }

    private func normalize(_ value: Any) -> Any {
      if let object = value as? [String: Any] {
        if object.count == 1, let raw = object["raw"] as? NSNumber,
          let units = Int64(raw.stringValue)
        {
          return VectorFile.money(AmountE4(raw: units))
        }
        return object.mapValues { normalize($0) }
      }
      if let array = value as? [Any] { return array.map { normalize($0) } }
      if let text = value as? String, text.count == 7,
        text.range(of: #"^[0-9]{4}-[0-9]{2}$"#, options: .regularExpression) != nil
      {
        return text + "-01"
      }
      return value
    }

    /// An input amount keeps its stored form, the integer count of 1/10000 under a name ending in
    /// `E4`: no unit is lost at either end of `Int64`, and nothing is rounded on the way.
    @Test func encodedMoneyKeepsEveryStoredUnit() throws {
      #expect((try encoded(AmountE4(raw: .max)) as? NSNumber)?.int64Value == .max)
      #expect((try encoded(AmountE4(raw: .min)) as? NSNumber)?.int64Value == .min)
      #expect((try encoded(AmountE4(raw: -1)) as? NSNumber)?.int64Value == -1)
    }
  }

#endif
