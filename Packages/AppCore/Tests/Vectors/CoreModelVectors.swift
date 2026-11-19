// The vectors are recorded on macOS, and the bytes are checked against the Foundation and ICU
// of macOS; on Linux the Rust core checks the same files (core-rust-linux.yml).
#if canImport(Darwin)

  import CoreKit
  import Foundation
  import Testing

  @testable import CoreModel

  /// The category model vectors: what the model sees of an operation, what it learns and answers,
  /// its file to the byte, what it may learn from and how it is measured. Every key is lower-case
  /// letters and underscores; amounts and moments travel as strings, maps as arrays of pairs.
  ///
  /// The data is synthetic: a seeded generator writes the notes from a small vocabulary that mixes
  /// scripts, marks, digits and emoji on purpose, so the features are probed where Unicode is
  /// least obvious.
  @Suite("CoreModel vectors")
  struct CoreModelVectors {
    // MARK: Synthetic data

    static let categories: [UUID] = (1...8).map {
      UUID(uuidString: String(format: "%08X-0000-4000-8000-%012X", $0 * 0x1111_1111, $0))!
    }

    static let vocabulary: [String] = [
      "кофе", "Кофейня", "такси", "метро", "продукты", "ПЯТЁРОЧКА", "пятерочка", "аптека",
      "книга", "кино", "зарплата", "перевод", "аренда", "spotify", "Uber", "STARBUCKS", "café",
      "cafe\u{0301}", "ёлка", "е\u{0308}лка", "ΟΔΟΣ", "İstanbul", "Straße", "नमस्ते", "สวัสดี",
      "مَرْحَبًا", "👨‍👩‍👧", "🇷🇺", "₽250", "12/34", "№7", "x²", "Ⅻ", "１２３", "١٢٣", "ǅemal",
      "ﬁsh", "ा test", "a\u{0301}\u{0301}b", "한국어", "\u{1100}\u{1161}\u{11A8}", "o'neil",
      "e-mail", "snake_case", "tab\there", "line\r\nbreak", "  ", "", "Ⓐ", "ʼn", "ﬀ",
    ]

    static let places: [UUID] = (1...5).map {
      UUID(uuidString: String(format: "AAAAAAAA-0000-4000-8000-%012X", $0))!
    }

    static let methods: [UUID] = (1...3).map {
      UUID(uuidString: String(format: "BBBBBBBB-0000-4000-8000-%012X", $0))!
    }

    static let people: [UUID] = (1...2).map {
      UUID(uuidString: String(format: "CCCCCCCC-0000-4000-8000-%012X", $0))!
    }

    /// A note of one to four pieces of the vocabulary, sometimes with a number in it.
    static func note(_ source: inout ModelSplitMix) -> String {
      let count = 1 + Int(source.nextUInt64() % 4)
      var pieces: [String] = []
      for _ in 0..<count {
        pieces.append(vocabulary[Int(source.nextUInt64() % UInt64(vocabulary.count))])
      }
      if source.nextUInt64() % 3 == 0 { pieces.append(String(source.nextUInt64() % 100_000)) }
      return pieces.joined(separator: " ")
    }

    static func pick<T>(_ list: [T], _ source: inout ModelSplitMix, absentOneIn: UInt64) -> T? {
      if source.nextUInt64() % absentOneIn != 0 { return nil }
      return list[Int(source.nextUInt64() % UInt64(list.count))]
    }

    static func query(_ source: inout ModelSplitMix, anchor: DateOnly, spread: Int) -> CategoryQuery
    {
      let offset = Int(source.nextUInt64() % UInt64(spread)) - spread * 9 / 10
      let day = CalendarContext.utc.adding(days: offset, to: anchor)
      let kind: CategoryKind = source.nextUInt64() % 5 == 0 ? .income : .expense
      let forWhom = ["me", "me", "me", "partner", "kids", "другой"][Int(source.nextUInt64() % 6)]
      let amount = Int64(source.nextUInt64() % 1_200_000) - 1_000
      return CategoryQuery(
        day: day, weekday: 1 + Int(source.nextUInt64() % 7), kind: kind, text: note(&source),
        placeId: pick(places, &source, absentOneIn: 3),
        paymentMethodId: pick(methods, &source, absentOneIn: 2), forWhom: forWhom,
        forPersonId: pick(people, &source, absentOneIn: 5), amountWhole: amount)
    }

    /// Examples whose category leans on the words: the category of the first word most of the
    /// time, any other now and then — a history with a pattern and with noise.
    static func examples(
      count: Int, seed: UInt64, anchor: DateOnly, spread: Int
    )
      -> [CategoryExample]
    {
      var source = ModelSplitMix(seed: seed)
      var result: [CategoryExample] = []
      for index in 0..<count {
        let query = query(&source, anchor: anchor, spread: spread)
        let lean = query.text.unicodeScalars.first.map { Int($0.value) % categories.count } ?? 0
        let category =
          source.nextUInt64() % 5 == 0
          ? categories[Int(source.nextUInt64() % UInt64(categories.count))] : categories[lean]
        let part = UUID(uuidString: String(format: "DDDDDDDD-0000-4000-8000-%012X", index + 1))!
        result.append(CategoryExample(query: query, partId: part, categoryId: category))
      }
      return result
    }

    // MARK: Encoding

    static func queryJSON(_ query: CategoryQuery) -> [String: Any] {
      [
        "amount": String(query.amountWhole), "day": query.day.iso,
        "for_person": VectorFile.nullable(query.forPersonId?.uuidString),
        "for_whom": query.forWhom, "kind": query.kind.rawValue,
        "payment_method": VectorFile.nullable(query.paymentMethodId?.uuidString),
        "place": VectorFile.nullable(query.placeId?.uuidString), "text": query.text,
        "weekday": query.weekday,
      ]
    }

    static func exampleJSON(_ example: CategoryExample) -> [String: Any] {
      [
        "category": example.categoryId.uuidString, "part": example.partId.uuidString,
        "query": queryJSON(example.query),
      ]
    }

    static func optionsJSON(_ options: CategoryModelOptions) -> [String: Any] {
      [
        "confidence_threshold_bp": options.confidenceThresholdBp,
        "exact_minimum_observations": options.exactMinimumObservations,
        "feature_smoothing_milli": options.featureSmoothingMilli,
        "half_life_days": options.halfLifeDays, "minimum_examples": options.minimumExamples,
        "minimum_per_class": options.minimumPerClass,
        "prior_smoothing_milli": options.priorSmoothingMilli,
        "suggestion_floor_bp": options.suggestionFloorBp, "top_k": options.topK,
      ]
    }

    static func readinessJSON(_ readiness: CategoryModelReadiness) -> [String: Any] {
      switch readiness {
      case .on(let classes): return ["name": "on", "classes": classes]
      case .tooFewExamples(let have, let needed):
        return ["name": "too_few_examples", "have": have, "needed": needed]
      case .noClassReady(let needed): return ["name": "no_class_ready", "needed": needed]
      }
    }

    static func predictionJSON(_ prediction: CategoryPrediction) -> [String: Any] {
      [
        "applies_top": prediction.appliesTop, "readiness": readinessJSON(prediction.readiness),
        "suggestions": prediction.suggestions.map {
          [$0.categoryId.uuidString, $0.confidenceBp, $0.reason.rawValue] as [Any]
        },
      ]
    }

    static func summaryJSON(_ summary: CategoryModel.Summary) -> [String: Any] {
      [
        "anchor": summary.anchorDay.iso, "classes": summary.classes,
        "classes_ready": summary.classesReady, "examples": summary.examples,
        "exact_keys": summary.exactKeys, "features": summary.features,
      ]
    }

    static func uuidPairs(_ map: [UUID: Int]) -> [[Any]] {
      map.keys.sorted { $0.uuidString < $1.uuidString }.map { [$0.uuidString, map[$0] ?? 0] }
    }

    static func metricsJSON(_ metrics: PrequentialEvaluation.Metrics) -> [String: Any] {
      [
        "asked": metrics.asked, "baseline_last_same_text_bp": metrics.baselineLastSameTextBp,
        "baseline_most_frequent_bp": metrics.baselineMostFrequentBp, "classes": metrics.classes,
        "classes_ready": metrics.classesReady, "coverage_bp": metrics.coverageBp,
        "examples": metrics.examples, "macro_f1_bp": metrics.macroF1Bp,
        "precision_bp": metrics.precisionBp, "recall_by_class": uuidPairs(metrics.recallByClass),
        "support_by_class": uuidPairs(metrics.supportByClass), "top1_bp": metrics.top1Bp,
        "top3_bp": metrics.top3Bp,
      ]
    }

    static let trainedAt = Date(timeIntervalSince1970: 1_789_000_000)

    static func fileText(_ model: CategoryModel) throws -> String {
      String(decoding: try CategoryModelFile.data(of: model, trainedAt: trainedAt), as: UTF8.self)
    }

    /// The SHA-256 of the file of `model`: the bytes compared without carrying them all.
    static func fileDigest(_ model: CategoryModel) throws -> String {
      CategoryModelFile.checksum(of: try CategoryModelFile.data(of: model, trainedAt: trainedAt))
    }

    // MARK: Features

    @Test func features() throws {
      var cases: [[String: Any]] = []
      var texts = Self.vocabulary
      texts += [
        "Кофе, 250₽ — ЁЛКА!", "  Taxi   to   the   Airport ", "счёт №12/34", "заказ 12345",
        "кофе кофе кофе", "ΣΊΣΥΦΟΣ ΟΔΟΣ.", "I İ ı i", "Ǆǅǆ", "ΐ", "ﬃ", "ß ẞ", "\u{0345}x",
        "\u{093E}\u{093F} word", "क्षत्रिय", "ᄀ", "\u{FEFF}hidden", "\u{200D}zwj", "1a2b3c",
        "٣٤ and ۵۶", "e\u{0301}\u{0323}", "\u{1E9B}\u{0323}", "Å", "\u{212B}", "0x1F",
        (0..<60).map { "слово\($0)" }.joined(separator: " "),
        String(repeating: "абвгдеёжзий", count: 20),
      ]
      var source = ModelSplitMix(seed: 7)
      for _ in 0..<40 { texts.append(Self.note(&source)) }
      for text in texts {
        cases.append([
          "input": ["kind": "text", "text": text],
          "expected": [
            "grams": CategoryFeatures.grams(in: text),
            "normalized": CategoryFeatures.normalize(text),
            "words": CategoryFeatures.words(in: text),
          ],
        ])
      }
      var anchor = ModelSplitMix(seed: 8)
      for _ in 0..<30 {
        let query = Self.query(
          &anchor, anchor: DateOnly(year: 2026, month: 9, day: 20), spread: 400)
        cases.append([
          "input": ["kind": "query", "query": Self.queryJSON(query)],
          "expected": [
            "exact_key": VectorFile.nullable(query.exactKey), "keys": query.featureKeys,
          ],
        ])
      }
      let amounts: [Int64] = [
        Int64.min, -1, 0, 49, 50, 99, 100, 499_999, 500_000, 9_000_000, Int64.max,
      ]
      for amount in amounts {
        cases.append([
          "input": ["amount": String(amount), "kind": "bucket"],
          "expected": ["bucket": CategoryFeatures.amountBucket(whole: amount)],
        ])
      }
      try VectorFile.check("CoreModel/features", cases: cases)
    }

    // MARK: Recency

    @Test func recency() throws {
      var cases: [[String: Any]] = []
      let deltas = [
        0, 1, -1, 2, -2, 63, -63, 179, -179, 180, -180, 181, -181, 359, -360, 5_759, -5_759,
        5_760, -5_760, 5_761, -5_761, 100_000, -100_000, 7, -7, 13, -13,
      ]
      for halfLife in [180, 7, 1, 64, 90, 0, -5, 365] {
        cases.append([
          "input": ["deltas": deltas, "half_life": halfLife, "kind": "weight"],
          "expected": [
            "weights": deltas.map { String(Recency.weight(daysFromAnchor: $0, halfLife: halfLife)) }
          ],
        ])
      }
      let days: [DateOnly] = [
        DateOnly(year: 1970, month: 1, day: 1), DateOnly(year: 1969, month: 12, day: 31),
        DateOnly(year: 2000, month: 2, day: 29), DateOnly(year: 1900, month: 3, day: 1),
        DateOnly(year: 1, month: 1, day: 1), DateOnly(year: 0, month: 3, day: 1),
        DateOnly(year: -1, month: 12, day: 31), DateOnly(year: -400, month: 2, day: 28),
        DateOnly(year: 9999, month: 12, day: 31), DateOnly(year: 2026, month: 9, day: 20),
        DateOnly(year: 2026, month: 1, day: 31), DateOnly(year: 2026, month: 2, day: 28),
      ]
      for day in days {
        cases.append([
          "input": ["day": [day.year, day.month, day.day], "kind": "day_number"],
          "expected": ["number": Recency.dayNumber(of: day)],
        ])
      }
      try VectorFile.check("CoreModel/recency", cases: cases)
    }

    // MARK: The model

    static let small = CategoryModelOptions(
      minimumExamples: 10, minimumPerClass: 2, confidenceThresholdBp: 5_000,
      suggestionFloorBp: 500, halfLifeDays: 7, featureSmoothingMilli: 50,
      priorSmoothingMilli: 300, exactMinimumObservations: 1, topK: 5)

    @Test func model() throws {
      var cases: [[String: Any]] = []
      let anchor = DateOnly(year: 2026, month: 9, day: 20)
      let scenarios: [(String, CategoryModelOptions, Int, UInt64, Int)] = [
        ("standard", .standard, 300, 11, 400),
        ("small", Self.small, 120, 12, 60),
        ("too_few", .standard, 30, 13, 400),
        ("long_history", CategoryModelOptions(halfLifeDays: 30, topK: 0), 200, 14, 9_000),
        ("no_half_life", CategoryModelOptions(minimumPerClass: 40, halfLifeDays: 0), 150, 15, 400),
      ]
      for (name, options, count, seed, spread) in scenarios {
        let examples = Self.examples(count: count, seed: seed, anchor: anchor, spread: spread)
        var model = CategoryModel.train(on: examples, anchor: anchor, options: options)
        var queries: [[String: Any]] = []
        var predictions: [[String: Any]] = []
        var source = ModelSplitMix(seed: seed + 100)
        for index in 0..<50 {
          // Every third question repeats the words of an example; the rest are new.
          var query = Self.query(&source, anchor: anchor, spread: spread)
          if index % 3 == 0 { query = examples[Int(source.nextUInt64() % UInt64(count))].query }
          if index % 7 == 0 { query.text = "" }
          var candidates = Self.categories.filter { _ in source.nextUInt64() % 4 != 0 }
          if index % 5 == 0 {
            candidates.append(UUID(uuidString: "EEEEEEEE-0000-4000-8000-000000000000")!)
          }
          queries.append([
            "candidates": candidates.map(\.uuidString), "query": Self.queryJSON(query),
          ])
          predictions.append(Self.predictionJSON(model.predict(query, among: candidates)))
        }
        // One file is kept whole, so a difference can be read; the others by their digest.
        let trained = name == "standard" ? try Self.fileText(model) : try Self.fileDigest(model)
        let summary = Self.summaryJSON(model.summary)
        // Corrections: every tenth example refiled, then the first five taken back.
        var corrected: [CategoryExample] = []
        for (index, example) in examples.enumerated() where index % 10 == 0 {
          var right = example
          right.categoryId = Self.categories[(index / 10) % Self.categories.count]
          model.unlearn(example)
          model.learn(right)
          corrected.append(right)
        }
        for example in examples.prefix(5) { model.unlearn(example) }
        cases.append([
          "input": [
            "anchor": anchor.iso, "corrections": corrected.map(Self.exampleJSON),
            "examples": examples.map(Self.exampleJSON), "kind": name,
            "options": Self.optionsJSON(options), "queries": queries, "taken_back": 5,
          ],
          "expected": [
            "corrected_file": try Self.fileDigest(model),
            "file": trained, "predictions": predictions, "summary": summary,
          ],
        ])
      }
      try VectorFile.check("CoreModel/model", cases: cases)
    }

    // MARK: The file

    @Test func file() throws {
      var cases: [[String: Any]] = []
      let anchor = DateOnly(year: 2026, month: 9, day: 20)
      let examples = Self.examples(count: 30, seed: 21, anchor: anchor, spread: 200)
      let model = CategoryModel.train(on: examples, anchor: anchor)
      let text = try Self.fileText(model)
      let small = try Self.fileText(
        CategoryModel.train(on: examples, anchor: anchor, options: Self.small))
      let empty = try Self.fileText(CategoryModel(anchorDay: anchor))
      let firstClass = Self.categories.sorted { $0.uuidString < $1.uuidString }.first { id in
        text.contains("\"id\":\"\(id.uuidString)\",\"weight\"")
      }!.uuidString

      func replacing(_ of: String, _ with: String, in base: String = text) -> String {
        base.replacingOccurrences(of: of, with: with)
      }
      func once(_ of: String, _ with: String) -> String {
        guard let range = text.range(of: of) else { return text }
        return text.replacingCharacters(in: range, with: with)
      }
      func regex(_ pattern: String, _ with: String) -> String {
        text.replacingOccurrences(of: pattern, with: with, options: .regularExpression)
      }
      let edits: [(String, String, CategoryModelOptions)] = [
        ("as_written", text, .standard),
        ("small_expected_small", small, Self.small),
        ("small_expected_standard", small, .standard),
        ("empty", empty, .standard),
        ("other_format", replacing(CategoryModelFile.format, "x"), .standard),
        ("format_version_2", replacing("\"formatVersion\":3", "\"formatVersion\":2"), .standard),
        (
          "format_version_float", replacing("\"formatVersion\":3", "\"formatVersion\":3.0"),
          .standard
        ),
        (
          "format_version_text", replacing("\"formatVersion\":3", "\"formatVersion\":\"3\""),
          .standard
        ),
        ("feature_version_2", replacing("\"featureVersion\":1", "\"featureVersion\":2"), .standard),
        ("no_format", replacing("\"format\":", "\"formats\":"), .standard),
        (
          "documents_plus", replacing("\"documents\":30,\"exact\"", "\"documents\":31,\"exact\""),
          .standard
        ),
        (
          "documents_float", replacing("\"documents\":30,\"exact\"", "\"documents\":3e1,\"exact\""),
          .standard
        ),
        (
          "documents_fraction",
          replacing("\"documents\":30,\"exact\"", "\"documents\":30.5,\"exact\""), .standard
        ),
        (
          "documents_null", replacing("\"documents\":30,\"exact\"", "\"documents\":null,\"exact\""),
          .standard
        ),
        ("no_trained_at", regex("\"trainedAt\":\"[^\"]*\"", "\"trainedAt\":7"), .standard),
        (
          "bad_anchor", replacing("\"anchorDay\":\"2026-09-20\"", "\"anchorDay\":\"2026-02-30\""),
          .standard
        ),
        ("negative_weight", once("\"weight\":", "\"weight\":-"), .standard),
        ("bad_class_id", once("\"id\":\"", "\"id\":\"Z"), .standard),
        ("lower_case_id", replacing(firstClass, firstClass.lowercased()), .standard),
        ("zero_exact", regex("\"documents\":\\d+,\"key\"", "\"documents\":0,\"key\""), .standard),
        (
          "many_exact", regex("\"documents\":\\d+,\"key\"", "\"documents\":1000,\"key\""), .standard
        ),
        ("empty_feature", once("\"byClass\":[", "\"byClass\":[],\"was\":["), .standard),
        ("trailing_commas", replacing("]}", ",]}"), .standard),
        ("duplicate_key", replacing("{\"anchorDay\"", "{\"documents\":1,\"anchorDay\""), .standard),
        ("not_json", "not json", .standard),
        ("array", "[]", .standard),
        (
          "unknown_field",
          replacing("{\"anchorDay\"", "{\"future\":[1,{\"a\":null}],\"anchorDay\""), .standard
        ),
        ("other_options", replacing("\"halfLifeDays\":180", "\"halfLifeDays\":90"), .standard),
        ("missing_option", replacing("\"topK\":3,", ""), .standard),
      ]
      var inputs: [(String, Data, CategoryModelOptions)] = edits.map {
        ($0.0, Data($0.1.utf8), $0.2)
      }
      inputs.append(("bom", Data([0xEF, 0xBB, 0xBF]) + Data(text.utf8), .standard))
      inputs.append(("utf16", text.data(using: .utf16)!, .standard))
      for (name, data, expecting) in inputs {
        let expected: [String: Any]
        do {
          let read = try CategoryModelFile.model(from: data, expecting: expecting)
          expected = ["file": try Self.fileDigest(read), "summary": Self.summaryJSON(read.summary)]
        } catch let refusal as CategoryModelFile.Refusal {
          expected = ["refusal": refusal.rawValue]
        }
        cases.append([
          "input": [
            "data": data.base64EncodedString(), "expecting": Self.optionsJSON(expecting),
            "name": name,
          ],
          "expected": expected,
        ])
      }
      cases.append([
        "input": [
          "data": Data(text.utf8).base64EncodedString(), "kind": "checksum", "name": "checksum",
        ],
        "expected": ["checksum": CategoryModelFile.checksum(of: Data(text.utf8))],
      ])
      try VectorFile.check("CoreModel/file", cases: cases)
    }

    // MARK: Training and fingerprints

    @Test func training() throws {
      var cases: [[String: Any]] = []
      let anchor = DateOnly(year: 2026, month: 9, day: 20)
      var source = ModelSplitMix(seed: 31)
      let roles: [SystemRole?] = [nil, nil, nil, nil] + SystemRole.allCases.map { $0 }
      let sources = CategorySource.allCases
      let externals: [String?] = [nil, nil, nil, "sched:1", "reimb:2", "reconcile:3", ""]
      var rows: [CategoryTraining.Row] = []
      for index in 0..<120 {
        let query = Self.query(&source, anchor: anchor, spread: 300)
        rows.append(
          CategoryTraining.Row(
            partId: UUID(uuidString: String(format: "FFFFFFFF-0000-4000-8000-%012X", index))!,
            categoryId: source.nextUInt64() % 9 == 0
              ? nil : Self.categories[Int(source.nextUInt64() % 8)],
            systemRole: roles[Int(source.nextUInt64() % UInt64(roles.count))],
            categorySource: sources[Int(source.nextUInt64() % UInt64(sources.count))],
            externalId: externals[Int(source.nextUInt64() % UInt64(externals.count))],
            isDeleted: source.nextUInt64() % 11 == 0, query: query))
      }
      let examples = CategoryTraining.examples(from: rows)
      cases.append([
        "input": [
          "kind": "rows",
          "rows": rows.map { row -> [String: Any] in
            [
              "category": VectorFile.nullable(row.categoryId?.uuidString),
              "deleted": row.isDeleted, "external_id": VectorFile.nullable(row.externalId),
              "part": row.partId.uuidString, "query": Self.queryJSON(row.query),
              "source": row.categorySource.rawValue,
              "system_role": VectorFile.nullable(row.systemRole?.rawValue),
            ]
          },
        ],
        "expected": [
          "fingerprint": CategoryTraining.fingerprint(of: examples),
          "labelled": rows.map(CategoryTraining.isLabelled),
          "parts": examples.map(\.partId.uuidString),
        ],
      ])
      for (count, seed) in [(0, 32), (1, 33), (40, 34)] as [(Int, UInt64)] {
        let some = Self.examples(count: count, seed: seed, anchor: anchor, spread: 100)
        cases.append([
          "input": ["examples": some.map(Self.exampleJSON), "kind": "fingerprint"],
          "expected": ["fingerprint": CategoryTraining.fingerprint(of: some)],
        ])
      }
      try VectorFile.check("CoreModel/training", cases: cases)
    }

    // MARK: Evaluation

    @Test func evaluation() throws {
      var cases: [[String: Any]] = []
      let anchor = DateOnly(year: 2026, month: 9, day: 20)
      let runs: [(String, Int, UInt64, CategoryModelOptions, DateOnly?)] = [
        ("standard", 400, 41, .standard, nil),
        ("small", 150, 42, Self.small, nil),
        ("anchored", 200, 43, .standard, DateOnly(year: 2027, month: 9, day: 20)),
        ("empty", 0, 44, .standard, nil),
      ]
      for (name, count, seed, options, given) in runs {
        let examples = Self.examples(count: count, seed: seed, anchor: anchor, spread: 500)
        let report = PrequentialEvaluation.report(on: examples, options: options, anchor: given)
        cases.append([
          "input": [
            "anchor": VectorFile.nullable(given?.iso), "examples": examples.map(Self.exampleJSON),
            "kind": "report", "name": name, "options": Self.optionsJSON(options),
          ],
          "expected": [
            "metrics": Self.metricsJSON(report.metrics),
            "months": report.months.map {
              [$0.month.iso, $0.asked, $0.accuracyBp, $0.historyBp] as [Any]
            },
            "text": EvaluationReport.text(of: report.metrics, milliseconds: count * 37 + 5),
          ],
        ])
      }
      let curveExamples = Self.examples(count: 160, seed: 45, anchor: anchor, spread: 300)
      cases.append([
        "input": [
          "examples": curveExamples.map(Self.exampleJSON), "kind": "curve",
          "thresholds": EvaluationReport.thresholds + [0, 10_000],
        ],
        "expected": [
          "text": EvaluationReport.curve(
            of: curveExamples, thresholds: EvaluationReport.thresholds + [0, 10_000])
        ],
      ])
      let points = [0, 4, 5, 994, 995, 8_123, 9_994, 9_995, 10_000, 10_004, 10_005, 12_345, 99_999]
      cases.append([
        "input": ["kind": "fraction", "points": points],
        "expected": ["fractions": points.map(EvaluationReport.fraction)],
      ])
      let shares: [[Int]] = [
        [0, 0], [1, 3], [2, 3], [1, 7], [5, 8], [1, 20_000], [3, 20_000], [7, 7],
      ]
      cases.append([
        "input": ["kind": "share", "pairs": shares],
        "expected": ["shares": shares.map { PrequentialEvaluation.share($0[0], of: $0[1]) }],
      ])
      var source = ModelSplitMix(seed: 46)
      for _ in 0..<6 {
        var hits: [UUID: Int] = [:]
        var support: [UUID: Int] = [:]
        var predicted: [UUID: Int] = [:]
        for id in Self.categories where source.nextUInt64() % 4 != 0 {
          support[id] = Int(source.nextUInt64() % 50)
          hits[id] = Int(source.nextUInt64() % UInt64((support[id] ?? 0) + 1))
          if source.nextUInt64() % 3 != 0 { predicted[id] = Int(source.nextUInt64() % 60) }
        }
        cases.append([
          "input": [
            "hits": Self.uuidPairs(hits), "kind": "macro_f1",
            "predicted": Self.uuidPairs(predicted),
            "support": Self.uuidPairs(support),
          ],
          "expected": [
            "macro_f1": PrequentialEvaluation.macroF1(
              hits: hits, support: support, predicted: predicted)
          ],
        ])
      }
      try VectorFile.check("CoreModel/evaluation", cases: cases)
    }

    // MARK: Reading an export

    @Test func reader() throws {
      var cases: [[String: Any]] = []
      let transactions = #"""
        id,kind,occurred_at,time_zone,note,place_id,payment_method_id,external_id,deleted_at
        t1,expense,2026-09-17T21:30:00Z,,кофе у дома,aaaaaaaa-0000-4000-8000-000000000001,,,
        t2,income,2026-09-17T23:59:59Z,Asia/Tokyo,Зарплата,,BBBBBBBB-0000-4000-8000-000000000001,,
        t3,expense,2026-09-18T00:00:00Z,Mars/Olympus,,,,sched:1,
        t4,Income,2026-01-01T12:00:00Z,America/Los_Angeles,такси,,,,2026-02-01T00:00:00Z
        t5,expense,not a moment,,битая,,,,
        t6,expense,1999-12-31T22:00:00Z,Europe/Moscow,"запятая, и ""кавычки""",,,,
        t1,expense,2026-09-16T10:00:00Z,,повтор строки,,,,
        t7,refund,2026-03-29T00:30:00Z,Europe/London,возврат,,,,
        """#
      let parts = #"""
        id,transaction_id,category_id,category_source,note,for_whom,for_person_id,amount_rub,amount
        11111111-0000-4000-8000-000000000001,t1,c-food,manual,,,,250.5,1
        11111111-0000-4000-8000-000000000002,t1,c-food,model,своя заметка,partner,cccccccc-0000-4000-8000-000000000001,-12.5,
        11111111-0000-4000-8000-000000000003,t2,c-salary,history,,,,100000,
        11111111-0000-4000-8000-000000000004,t3,c-goal,template,,,,1e3,
        11111111-0000-4000-8000-000000000005,t4,c-child-of-goal,,,,, 7,
        11111111-0000-4000-8000-000000000006,t5,c-food,manual,,,,1,
        11111111-0000-4000-8000-000000000007,t6,,manual,,kids,,abc,
        11111111-0000-4000-8000-000000000008,missing,c-food,manual,,,,1,
        not-a-uuid,t1,c-food,manual,,,,1,
        11111111-0000-4000-8000-00000000000ﬀ,t7,c-food,import,,,,0.5,
        11111111-0000-4000-8000-000000000009,t7,22222222-0000-4000-8000-000000000001,system,,,,,42
        11111111-0000-4000-8000-00000000000a,t6,22222222-0000-4000-8000-000000000002,weird,,,,999999999999999999999,
        """#
      let categories = #"""
        id,parent_id,system_role
        c-food,,
        c-goal,,goals
        c-child-of-goal,c-goal,
        c-salary,,notARole
        22222222-0000-4000-8000-000000000001,c-child-of-goal,
        ,,loans
        """#
      let noRub = #"""
        id,transaction_id,category_id,category_source,note,for_whom,for_person_id,amount
        11111111-0000-4000-8000-000000000001,t1,c-food,manual,,,,250.5
        11111111-0000-4000-8000-000000000002,t2,c-salary,manual,,,,-0.5
        """#
      let calendars: [(String, String?, Int)] = [
        ("Europe/Moscow", nil, 2), ("UTC", "Asia/Tokyo", 1), ("America/New_York", nil, 1),
      ]
      let folder = FileManager.default.temporaryDirectory
        .appendingPathComponent("model-vectors-\(UUID().uuidString)")
      try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
      defer { try? FileManager.default.removeItem(at: folder) }
      for (partsText, partsName) in [(parts, "with_rub"), (noRub, "without_rub")] {
        for (zone, unrecorded, firstWeekday) in calendars {
          try Data((transactions + "\n").utf8).write(
            to: folder.appendingPathComponent("transactions.csv"))
          try Data((partsText + "\n").utf8).write(
            to: folder.appendingPathComponent("transaction_parts.csv"))
          try Data((categories + "\n").utf8).write(
            to: folder.appendingPathComponent("categories.csv"))
          let calendar = CalendarContext(
            timeZone: TimeZone(identifier: zone)!,
            unrecordedZone: unrecorded.flatMap(TimeZone.init(identifier:)),
            firstWeekday: firstWeekday)
          let reader = try CSVExportReader(folder: folder, calendar: calendar)
          let rows = reader.rows()
          cases.append([
            "input": [
              "calendar": [
                "first_weekday": firstWeekday, "unrecorded": VectorFile.nullable(unrecorded),
                "zone": zone,
              ],
              "categories": categories + "\n", "kind": "rows", "name": partsName,
              "parts": partsText + "\n", "transactions": transactions + "\n",
            ],
            "expected": [
              "examples": reader.examples().map(\.partId.uuidString),
              "rows": rows.map { row -> [String: Any] in
                [
                  "category": VectorFile.nullable(row.categoryId?.uuidString),
                  "deleted": row.isDeleted, "external_id": VectorFile.nullable(row.externalId),
                  "part": row.partId.uuidString, "query": Self.queryJSON(row.query),
                  "source": row.categorySource.rawValue,
                  "system_role": VectorFile.nullable(row.systemRole?.rawValue),
                ]
              },
            ],
          ])
        }
      }
      try VectorFile.check("CoreModel/reader", cases: cases)
    }
  }

  /// SplitMix64, the seeded source of the synthetic data.
  struct ModelSplitMix {
    private var state: UInt64
    init(seed: UInt64) { state = seed }

    mutating func nextUInt64() -> UInt64 {
      state = state &+ 0x9E37_79B9_7F4A_7C15
      var result = state
      result = (result ^ (result >> 30)) &* 0xBF58_476D_1CE4_E5B9
      result = (result ^ (result >> 27)) &* 0x94D0_49BB_1331_11EB
      return result ^ (result >> 31)
    }
  }

#endif
