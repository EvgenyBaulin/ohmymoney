// The vectors are recorded on macOS, and the bytes are checked against the Foundation and ICU
// of macOS; on Linux the Rust core checks the same files (core-rust-linux.yml).
#if canImport(Darwin)

  import CoreArchive
  import CoreKit
  import CoreSample
  import Foundation
  import Testing

  /// The synthetic sets the app opens, made from a seed: the demo set of twelve months in full,
  /// and the large set of the performance suite as the SHA-256 of the same document and a few
  /// counts. A set is what the app writes into a new database: every layer after the history
  /// (`withEveryFeature`), then every account filed under a group and a bank.
  @Suite("CoreSample vectors")
  struct CoreSampleVectors {
    static let calendar = CalendarContext.moscow
    static let today = DateOnly(year: 2026, month: 9, day: 18)

    /// `hour:minute` of the last day in Moscow: the moment the set is made.
    static func now(_ hour: Int, _ minute: Int) -> Date {
      calendar.startOfDay(today).addingTimeInterval(TimeInterval(hour * 3_600 + minute * 60))
    }

    static func input(
      seed: UInt64, months: Int, density: Int, now: Date, language: String, demo: Bool
    ) -> [String: Any] {
      [
        "seed": String(seed), "history_months": months, "density": density, "today": today.iso,
        "now": VectorFile.instant(now), "time_zone": "Europe/Moscow", "language": language,
        "demo": demo,
      ]
    }

    static func set(
      seed: UInt64, months: Int, density: Int, now: Date, language: String, demo: Bool
    ) -> SampleDataSet {
      SampleDataGenerator(seed: seed).generate(
        months: months, endingOn: today, now: now, calendar: calendar, language: language,
        density: density
      )
      .withEveryFeature(seed: seed, calendar: calendar, language: language, now: now, demo: demo)
      .assigningAccounts().assigningBanks()
    }

    /// The demo set (`make demo SEED=…`), in English made in the afternoon of its last day and in
    /// Russian made before seven in the morning of it.
    @Test func demo() throws {
      let seed: UInt64 = 314_159_265
      var cases: [[String: Any]] = []
      for (language, hour, minute) in [("en", 15, 30), ("ru", 6, 40)] {
        let now = Self.now(hour, minute)
        let set = Self.set(
          seed: seed, months: 12, density: 1, now: now, language: language, demo: true)
        cases.append([
          "input": Self.input(
            seed: seed, months: 12, density: 1, now: now, language: language, demo: true),
          "expected": try Self.contents(of: set),
        ])
      }
      try VectorFile.check("CoreSample/demo", cases: cases)
    }

    /// The large set (`make sample-large`): about 20 000 operations over two years. Its document
    /// is the one the demo writes in full; here only its SHA-256, taken over the bytes the vector
    /// files are written with (two-space indentation, keys sorted, slashes unescaped, no final
    /// newline), and the counts of its rows.
    @Test func large() throws {
      let seed: UInt64 = 20_260_918
      let now = Self.now(15, 30)
      let months = SampleDataGenerator.largeSetMonths
      let density = SampleDataGenerator.largeSetDensity
      let set = Self.set(
        seed: seed, months: months, density: density, now: now, language: "en", demo: false)
      let bytes = try JSONSerialization.data(
        withJSONObject: try Self.contents(of: set),
        options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
      let counts: [String: Any] = [
        "entries": set.entries.count,
        "deleted": set.entries.filter(\.transaction.isDeleted).count,
        "parts": set.entries.reduce(0) { $0 + $1.parts.count },
        "transfers": set.transfers.count, "categories": set.categories.count,
        "accounts": set.paymentMethods.count, "debts": set.debts.count,
        "debt_entries": set.debtEntries.count, "reconciliations": set.reconciliations.count,
        "reconciled_balances": set.reconciledBalances.count, "cards": set.cards.count,
        "banks": set.banks.count, "links": set.links.count,
      ]
      try VectorFile.check(
        "CoreSample/large",
        cases: [
          [
            "input": Self.input(
              seed: seed, months: months, density: density, now: now, language: "en", demo: false),
            "expected": ["sha256": SHA256.hexDigest(bytes), "counts": counts],
          ]
        ])
    }

    /// Every row of the set as the app's own Codable writes it (moments as ISO 8601, months as
    /// their first day, money as the integer count of 1/10000), the planning the set carries, the
    /// settings and every map as pairs sorted by key, and the known answers of each month.
    static func contents(of set: SampleDataSet) throws -> [String: Any] {
      let planning = set.planning
      func pairs(_ map: [UUID: AmountE4]) -> [[Any]] {
        map.sorted { $0.key.uuidString < $1.key.uuidString }
          .map { [$0.key.uuidString, VectorFile.money($0.value)] }
      }
      let months: [[String: Any]] = set.expectations.monthKeys.map { month in
        let known = set.expectations[month]
        let others = known.forOthers
        return [
          "month_start": month.firstDay.iso,
          "my_expenses": VectorFile.money(known.myExpenses),
          "by_root_category": known.byRootCategory
            .sorted { ($0.key?.uuidString ?? "") < ($1.key?.uuidString ?? "") }
            .map { [VectorFile.nullable($0.key?.uuidString), VectorFile.money($0.value)] },
          "by_quality": known.byQuality.sorted { $0.key.rawValue < $1.key.rawValue }
            .map { [$0.key.rawValue, VectorFile.money($0.value)] },
          "for_others": [
            "paid": VectorFile.money(others.paid), "returned": VectorFile.money(others.returned),
            "written_off": VectorFile.money(others.writtenOff),
            "waiting": VectorFile.money(others.waiting),
            "shortfall": VectorFile.money(others.shortfall),
          ],
          "income": VectorFile.money(known.income), "surplus": VectorFile.money(known.surplus),
          "cashback_by_method": pairs(known.cashbackByMethod),
        ]
      }
      return [
        "categories": try encoded(set.categories), "people": try encoded(set.people),
        "places": try encoded(set.places), "accounts": try encoded(set.paymentMethods),
        "events": try encoded(set.events), "templates": try encoded(set.templates),
        "goals": try encoded(set.goals), "debts": try encoded(set.debts),
        "debt_entries": try encoded(set.debtEntries), "entries": try encoded(set.entries),
        "links": try encoded(set.links), "cashback_category_id": set.cashbackCategoryId.uuidString,
        "first_day": set.firstDay.iso, "last_day": set.lastDay.iso,
        "account_groups": try encoded(set.accountGroups),
        "transfers": try encoded(set.transfers),
        "reconciliations": try encoded(set.reconciliations),
        "reconciled_balances": try encoded(set.reconciledBalances),
        "settings": set.settings.sorted { $0.key < $1.key }.map { [$0.key, $0.value] },
        "one_off_payments": try encoded(set.oneOffPayments), "cards": try encoded(set.cards),
        "cashback_rules": try encoded(set.cashbackRules), "banks": try encoded(set.banks),
        "added_expected_income": try encoded(set.addedExpectedIncome),
        "assets": try encoded(set.assets), "asset_valuations": try encoded(set.assetValuations),
        "debt_costs": try encoded(set.debtCosts),
        "debt_instalments": try encoded(set.debtInstalments),
        "allocation_rules": try encoded(set.allocationRules),
        "custom_currencies": try encoded(set.customCurrencies), "rates": try encoded(set.rates),
        "planning": [
          "scheduled": try encoded(planning.scheduled), "prices": try encoded(planning.prices),
          "expected": try encoded(planning.expected),
          "expected_links": try encoded(planning.expectedLinks),
          "budgets": try encoded(planning.budgets),
        ],
        "known_answers": months,
        "account_expectations": set.accountExpectations.sorted { $0.key < $1.key }.map {
          [$0.key.accountId.uuidString, $0.key.currency.code, VectorFile.money($0.value)]
        },
      ]
    }

    /// The app's Codable shape, its moments as ISO 8601 and its months as their first day.
    static func encoded<T: Encodable>(_ value: T) throws -> Any {
      let encoder = JSONEncoder()
      encoder.dateEncodingStrategy = .custom { date, encoder in
        var container = encoder.singleValueContainer()
        try container.encode(VectorFile.instant(date))
      }
      return normalize(
        try JSONSerialization.jsonObject(with: encoder.encode(value), options: .fragmentsAllowed))
    }

    static func normalize(_ value: Any) -> Any {
      if let object = value as? [String: Any] { return object.mapValues { normalize($0) } }
      if let array = value as? [Any] { return array.map { normalize($0) } }
      if let text = value as? String, text.count == 7,
        text.range(of: #"^[0-9]{4}-[0-9]{2}$"#, options: .regularExpression) != nil
      {
        return text + "-01"
      }
      return value
    }
  }

#endif
