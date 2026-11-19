// The vectors are recorded on macOS; on Linux the Rust core checks the same files
// (core-rust-linux.yml).
#if canImport(Darwin)

  import CoreKit
  import Foundation
  import Testing

  @testable import CoreGuide

  /// The guide vectors: the whole catalog as data, which tasks synthetic facts make done, the
  /// tutorial of a starter set, «Что нового» due after an update, the quiet sections of a
  /// beginner, the first month day by day, walks of «Показать, где» and the memory of the guide
  /// read back from stored texts. Every key is lower-case letters and underscores; the inputs
  /// hold everything a case needs, so no random numbers cross the languages.
  @Suite("CoreGuide vectors")
  struct CoreGuideVectors {
    struct SplitMix {
      var state: UInt64
      mutating func next() -> UInt64 {
        state &+= 0x9E37_79B9_7F4A_7C15
        var z = state
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
      }
      mutating func below(_ bound: Int) -> Int { Int(next() % UInt64(bound)) }
      mutating func flip() -> Bool { below(2) == 0 }
      mutating func pick<T>(_ items: [T]) -> T { items[below(items.count)] }
      mutating func subset<T>(_ items: [T]) -> [T] { items.filter { _ in below(3) == 0 } }
    }

    // MARK: - The catalog as data

    func text(_ t: GuideText) -> [String: Any] { ["russian": t.russian, "english": t.english] }
    func nullable(_ t: GuideText?) -> Any { t.map(text) ?? NSNull() }

    func card(_ c: GuideCard) -> [String: Any] {
      [
        "id": c.id, "title": text(c.title), "body": text(c.body), "symbol": c.symbol,
        "seconds": c.seconds, "target": VectorFile.nullable(c.target),
      ]
    }

    func hint(_ h: GuideHint) -> [String: Any] {
      [
        "target": h.target, "text": text(h.text), "why": nullable(h.why),
        "keys": VectorFile.nullable(h.keys), "gesture": nullable(h.gesture),
        "advances_on_click": h.advancesOnClick,
      ]
    }

    func condition(_ c: GuideCondition) -> [String: Any] {
      switch c {
      case .event(let token): ["event": token]
      case .operation(let words, let amount):
        ["operation": ["words": words, "amount_e4": amount.map { $0 as Any } ?? NSNull()]]
      case .income(let words): ["income": words]
      case .operationForSomebodyElse: ["count": "operationForSomebodyElse"]
      case .scheduledPaymentAdded: ["count": "scheduledPaymentAdded"]
      case .countMade: ["count": "countMade"]
      case .transferAdded: ["count": "transferAdded"]
      case .debtAdded: ["count": "debtAdded"]
      case .goalAdded: ["count": "goalAdded"]
      case .cashbackRuleAdded: ["count": "cashbackRuleAdded"]
      case .any(let list): ["any": list.map(condition)]
      }
    }

    func traitName(_ t: GuideTrait) -> String {
      switch t {
      case .lifestyle(let l): "lifestyle:\(l.rawValue)"
      case .loans: "loans"
      case .subscriptions: "subscriptions"
      case .cashback: "cashback"
      case .cushion: "cushion"
      }
    }

    func audience(_ a: GuideAudience) -> Any {
      switch a {
      case .everyone: "everyone"
      case .only(let t): ["only": traitName(t)]
      case .unlessNot(let t): ["unless_not": traitName(t)]
      }
    }

    func task(_ t: GuideTask) -> [String: Any] {
      [
        "id": t.id, "title": text(t.title), "hints": t.hints.map(hint),
        "done": condition(t.done), "audience": audience(t.audience),
      ]
    }

    func scenario(_ s: GuideScenario) -> [String: Any] {
      ["id": s.id, "revision": s.revision, "cards": s.cards.map(card), "tasks": s.tasks.map(task)]
    }

    func monthCondition(_ c: FirstMonthCondition) -> Any {
      switch c {
      case .accountsReady: "accountsReady"
      case .operations(let n): ["operations": n]
      case .entryDays(let n): ["entry_days": n]
      case .scheduledPayment: "scheduledPayment"
      case .limit: "limit"
      case .goal: "goal"
      case .counts(let n): ["counts": n]
      }
    }

    @Test func catalog() throws {
      var cases: [[String: Any]] = []
      for s in GuideCatalog.scenarios {
        cases.append(["input": ["scenario": s.id], "expected": scenario(s)])
      }
      for lesson in GuideLessons.all {
        cases.append([
          "input": ["lesson": lesson.id],
          "expected": [
            "title": text(lesson.title), "symbol": lesson.symbol,
            "scenario": scenario(lesson.scenario),
          ],
        ])
      }
      cases.append(["input": ["lesson": "nowhere"], "expected": NSNull()])
      cases.append([
        "input": ["first_month": "tasks"],
        "expected": FirstMonth.tasks.map { t -> [String: Any] in
          [
            "id": t.id, "day": t.day, "title": text(t.title), "why": text(t.why),
            "hints": t.hints.map(hint), "done": monthCondition(t.done),
          ]
        },
      ])
      cases.append([
        "input": ["where_to_click": "steps"], "expected": GuideCatalog.whereToClick.map(hint),
      ])
      cases.append([
        "input": ["events": "all"], "expected": Self.events,
      ])
      cases.append([
        "input": ["targets": "outside_the_content"],
        "expected": GuideTarget.outsideTheContent.sorted(),
      ])
      try VectorFile.check("CoreGuide/catalog", cases: cases)
    }

    // MARK: - Facts and conditions

    static let words = [
      "Кофе", "КОФЕ у дома", "кофе", "ёлка", "Ёлка", "е\u{0308}лка", "Е\u{0308}ЛКА", "кофе\u{0301}",
      "ΟΔΟΣ", "İstanbul", "coffee", "Coffee 300", "учебник", "Textbook", "обед", "LUNCH",
      "заказчик", "Client", "помощь маме", "help mum", "свидание", "DATE", "игрушки", "Toys",
      "чай", "", "e\u{0301}", "\u{0301}", "ё\u{0301}лка", "ǅ", "ß", "ﬁ", "😀кофе",
    ]
    static let events = GuideEvent.all.sorted()
    static let tokens =
      events + [
        "spending", "caf\u{E9}", "cafe\u{301}", "SPENDING.OPENED", "",
      ]

    func operation(_ o: GuideOperation) -> [String: Any] {
      [
        "text": o.text, "amount_e4": o.amountE4, "currency": o.currency.code,
        "kind": o.kind.rawValue, "for_somebody_else": o.forSomebodyElse,
      ]
    }

    func facts(_ f: GuideFacts) -> [String: Any] {
      [
        "events": f.events.sorted(by: scalarOrder), "operations": f.operations.map(operation),
        "scheduled_payments_added": f.scheduledPaymentsAdded, "counts_made": f.countsMade,
        "transfers_added": f.transfersAdded, "debts_added": f.debtsAdded,
        "goals_added": f.goalsAdded, "cashback_rules_added": f.cashbackRulesAdded,
      ]
    }

    func randomFacts(_ rng: inout SplitMix, busy: Bool) -> GuideFacts {
      var result = GuideFacts()
      result.events = Set(rng.subset(Self.tokens))
      for _ in 0..<rng.below(busy ? 5 : 3) {
        result.operations.append(
          GuideOperation(
            text: rng.pick(Self.words), amountE4: rng.pick([3_000_000, 2_500_000, 1, 0]),
            currency: rng.below(4) == 0 ? CurrencyCode("USD") : .rub,
            kind: rng.pick(TransactionKind.allCases), forSomebodyElse: rng.below(4) == 0))
      }
      result.scheduledPaymentsAdded = rng.below(4) == 0 ? 1 : 0
      result.countsMade = rng.below(4) == 0 ? 2 : 0
      result.transfersAdded = rng.below(4) == 0 ? 1 : 0
      result.debtsAdded = rng.below(4) == 0 ? 1 : 0
      result.goalsAdded = rng.below(4) == 0 ? 1 : 0
      result.cashbackRulesAdded = rng.below(4) == 0 ? 1 : 0
      return result
    }

    /// The order of the scalars, which is the order of the bytes of UTF-8 too.
    func scalarOrder(_ left: String, _ right: String) -> Bool {
      left.unicodeScalars.map(\.value).lexicographicallyPrecedes(right.unicodeScalars.map(\.value))
    }

    static let probes: [GuideCondition] = [
      .operation(words: "кофе", amountE4: 3_000_000), .operation(words: "ёлка", amountE4: nil),
      .operation(words: "Ёлка", amountE4: nil), .operation(words: "е", amountE4: nil),
      .operation(words: "", amountE4: nil), .operation(words: "σ", amountE4: nil),
      .operation(words: "ς", amountE4: nil), .operation(words: "i", amountE4: nil),
      .operation(words: "i\u{307}", amountE4: nil), .operation(words: "e", amountE4: nil),
      .operation(words: "é", amountE4: nil), .operation(words: "ss", amountE4: nil),
      .operation(words: "ǆ", amountE4: nil), .operation(words: "fi", amountE4: nil),
      .operation(words: "кофе 300", amountE4: 1), .income(words: "заказчик"),
      .income(words: "ё"), .income(words: "CLIENT"), .event("spending.opened"),
      .event("caf\u{E9}"), .event("cafe\u{301}"), .event(""), .operationForSomebodyElse,
      .any([]), .any([.countMade, .income(words: "toys")]),
    ]

    @Test func conditions() throws {
      var cases: [[String: Any]] = []
      let tasks = GuideCatalog.tutorial.tasks
      for seed in 0..<160 {
        var rng = SplitMix(state: UInt64(seed) &* 7919)
        let f = randomFacts(&rng, busy: seed % 2 == 0)
        cases.append([
          "input": ["facts": facts(f), "conditions": Self.probes.map(condition)],
          "expected": [
            "met": Self.probes.map { $0.isMet(by: f) },
            "tasks_done": tasks.filter { $0.done.isMet(by: f) }.map(\.id),
          ],
        ])
      }
      // Each word alone, as an expense in rubles, as an income and as an expense in dollars: every
      // probe meets the word it is about.
      for word in Self.words {
        for (kind, currency) in [
          (TransactionKind.expense, CurrencyCode.rub), (.income, .rub),
          (.expense, CurrencyCode("USD")),
        ] {
          let f = GuideFacts(operations: [
            GuideOperation(text: word, amountE4: 3_000_000, currency: currency, kind: kind)
          ])
          cases.append([
            "input": ["facts": facts(f), "conditions": Self.probes.map(condition)],
            "expected": [
              "met": Self.probes.map { $0.isMet(by: f) },
              "tasks_done": tasks.filter { $0.done.isMet(by: f) }.map(\.id),
            ],
          ])
        }
      }
      try VectorFile.check("CoreGuide/conditions", cases: cases)
    }

    // MARK: - The tutorial of a starter set

    func profile(_ p: GuideProfile?) -> Any {
      guard let p else { return NSNull() }
      return [
        "lifestyles": p.lifestyles.map(\.rawValue).sorted(), "has_loans": p.hasLoans,
        "has_subscriptions": p.hasSubscriptions, "tracks_cashback": p.tracksCashback,
        "wants_a_cushion": p.wantsACushion,
      ]
    }

    @Test func tutorial() throws {
      var cases: [[String: Any]] = []
      let names = GuideLifestyle.allCases.map(\.rawValue) + ["pirate", "Kids", ""]
      for seed in 0..<80 {
        var rng = SplitMix(state: UInt64(seed) &+ 1000)
        let chosen = seed % 7 == 0 ? nil : rng.subset(names)
        let flags = (0..<4).map { _ in rng.flip() }
        let p = chosen.map {
          GuideProfile(
            lifestyleNames: $0, hasLoans: flags[0], hasSubscriptions: flags[1],
            tracksCashback: flags[2], wantsACushion: flags[3])
        }
        var progress = GuideProgress(
          events: Set(rng.subset(Self.events)), profile: p)
        let known = progress.events
        let tasks = progress.tutorialTasks
        let steps = (0..<3).map { _ in randomFacts(&rng, busy: true) }
        var played: [[String: Any]] = []
        for step in steps {
          let fresh = progress.record(step, tasks: tasks)
          let counted = progress.progress(of: tasks)
          played.append(["fresh": fresh, "done": counted.done, "total": counted.total])
        }
        progress.restartTutorial()
        cases.append([
          "input": [
            "lifestyle_names": chosen.map { $0 as Any } ?? NSNull(), "flags": flags,
            "events": known.sorted(), "steps": steps.map(facts),
          ],
          "expected": [
            "profile": profile(p), "tasks": tasks.map { $0.id }, "steps": played,
            "after_restart": progress.progress(of: tasks).done,
          ],
        ])
      }
      try VectorFile.check("CoreGuide/tutorial", cases: cases)
    }

    // MARK: - Versions and «Что нового»

    @Test func versions() throws {
      var cases: [[String: Any]] = []
      let texts = [
        "1.4.0", "1.4", "v1.4.2", "1", "abc", "1..2", "1.4.", "+1.4", "-1.4", "v", "vv1.4",
        "1.4.0.0", " 1.4", "1.4 ", "٣.٤", "01.04", "9223372036854775807.1",
        "9223372036854775808.1", "1.\u{301}4", "V1.4", "v\u{301}1.4", "", ".", "1.+2", "1.-0",
        "１.４", "1.4.x", "v2.13.1",
      ]
      for t in texts {
        let version = GuideVersion(t)
        cases.append([
          "input": ["parse": t],
          "expected": version.map { [$0.major, $0.minor] as Any } ?? NSNull(),
        ])
      }
      let seen: [String?] = [
        nil, "1.3", "1.13.0", "2.7.0", "2.8", "garbage", "0.9", "2.13.0", "v1.9",
      ]
      let current = ["1.4.0", "1.10", "2.7.0", "2.13.1", "3.0", "x", "1.3.9"]
      for shown in [true, false] {
        for s in seen {
          for c in current {
            let progress = GuideProgress(firstLaunchShown: shown, whatsNewSeen: s)
            cases.append([
              "input": [
                "first_launch_shown": shown, "whats_new_seen": VectorFile.nullable(s), "current": c,
              ],
              "expected": progress.whatsNewDue(current: c, catalog: GuideCatalog.whatsNew).map(
                \.id),
            ])
          }
        }
      }
      for inUse in [true, false] {
        var progress = GuideProgress.starting(onADatabaseInUse: inUse)
        let before = progress.firstLaunchDue()
        progress.firstLaunchWasShown(in: "2.13.0")
        cases.append([
          "input": ["starting_in_use": inUse],
          "expected": [
            "due_before": before, "due_after": progress.firstLaunchDue(),
            "whats_new": progress.whatsNewDue(current: "2.13.1", catalog: GuideCatalog.whatsNew)
              .map(\.id),
          ],
        ])
      }
      try VectorFile.check("CoreGuide/versions", cases: cases)
    }

    // MARK: - The beginner mode

    func unlock(_ u: BeginnerUnlock) -> [String: Any] {
      switch u {
      case .entryDays(let needed, let have): ["entry_days": [needed, have]]
      case .monthOfEntries(let left): ["month_of_entries": left]
      case .firstCount: ["first_count": true]
      }
    }

    @Test func beginner() throws {
      var cases: [[String: Any]] = []
      let today = DateOnly(year: 2026, month: 11, day: 20)
      let firsts: [DateOnly?] = [
        nil, DateOnly(year: 2026, month: 11, day: 17), DateOnly(year: 2026, month: 10, day: 22),
        DateOnly(year: 2026, month: 10, day: 21), DateOnly(year: 2026, month: 10, day: 20),
        DateOnly(year: 2026, month: 11, day: 22), DateOnly(year: 2025, month: 2, day: 28),
        DateOnly(year: 2026, month: 11, day: 20),
      ]
      for seed in 0..<240 {
        var rng = SplitMix(state: UInt64(seed) &+ 5000)
        let entryDays = rng.pick([0, 3, 6, 7, 13, 14, 30])
        let first = rng.pick(firsts)
        let counts = rng.pick([0, 0, 1, -1])
        let debts = rng.pick([0, 0, 1])
        let loans: Bool? = rng.pick([nil, true, false])
        let analysisDays: Int? = rng.pick([nil, nil, 0, 14, 40])
        let analysisFirst: DateOnly?? = rng.below(3) == 0 ? .some(rng.pick(firsts)) : .none
        let enabled = seed % 9 != 0
        let facts = BeginnerFacts(
          entryDays: entryDays, firstEntry: first, counts: counts, debts: debts, hasLoans: loans,
          today: today, analysisEntryDays: analysisDays, analysisFirstEntry: analysisFirst ?? nil)
        let quiet = BeginnerMode.quiet(enabled: enabled, facts: facts)
        let input: [String: Any] = [
          "enabled": enabled, "entry_days": entryDays,
          "first_entry": VectorFile.nullable(first?.iso), "counts": counts, "debts": debts,
          "has_loans": loans.map { $0 as Any } ?? NSNull(), "today": today.iso,
          "analysis_entry_days": analysisDays.map { $0 as Any } ?? NSNull(),
          "analysis_first_entry": VectorFile.nullable((analysisFirst ?? nil)?.iso),
        ]
        cases.append([
          "input": input,
          "expected": [
            "quiet": BeginnerSection.allCases.compactMap { section -> [String: Any]? in
              quiet[section].map { ["section": section.rawValue, "unlock": unlock($0)] }
            },
            "starts_enabled": BeginnerMode.startsEnabled(hasOperations: entryDays > 0),
          ],
        ])
      }
      try VectorFile.check("CoreGuide/beginner", cases: cases)
    }

    // MARK: - The first month

    func monthFacts(_ f: FirstMonthFacts) -> [String: Any] {
      [
        "accounts_ready": f.accountsReady, "operations": f.operations, "entry_days": f.entryDays,
        "scheduled_payments": f.scheduledPayments, "limits": f.limits, "goals": f.goals,
        "counts": f.counts,
      ]
    }

    @Test func firstMonth() throws {
      var cases: [[String: Any]] = []
      let starts = [
        DateOnly(year: 2026, month: 11, day: 2), DateOnly(year: 2024, month: 2, day: 15),
        DateOnly(year: 2026, month: 12, day: 20), DateOnly(year: 2000, month: 2, day: 28),
        DateOnly(year: 1900, month: 2, day: 20),
      ]
      let ids = FirstMonth.tasks.map(\.id) + ["month.nowhere"]
      for seed in 0..<240 {
        var rng = SplitMix(state: UInt64(seed) &+ 9000)
        let start = rng.pick(starts)
        let offset = rng.below(40) - 3
        let today = CalendarContext.moscow.adding(days: offset, to: start)
        let f = FirstMonthFacts(
          accountsReady: rng.flip(), operations: rng.pick([0, 1, 2, 5]),
          entryDays: rng.pick([0, 1, 3, 10]), scheduledPayments: rng.pick([0, 1]),
          limits: rng.pick([0, 1]), goals: rng.pick([0, 1]), counts: rng.pick([0, 1, 2]))
        let done = Set(rng.subset(ids))
        var progress = FirstMonthProgress(start: start, done: done, hidden: rng.below(5) == 0)
        let open = FirstMonth.open(start: start, today: today, facts: f, done: done)
        let counted = FirstMonth.progress(facts: f, done: done)
        let shows = progress.shows(today: today, facts: f)
        let fresh = progress.record(f)
        cases.append([
          "input": [
            "start": start.iso, "today": today.iso, "facts": monthFacts(f),
            "done": done.sorted(), "hidden": progress.hidden,
          ],
          "expected": [
            "day_index": FirstMonth.dayIndex(start: start, today: today).map { $0 as Any }
              ?? NSNull(),
            "open": open.map(\.id), "progress": [counted.done, counted.total], "shows": shows,
            "fresh": fresh, "done_after": progress.done.sorted(),
          ],
        ])
      }
      try VectorFile.check("CoreGuide/first_month", cases: cases)
    }

    // MARK: - Walks

    func moveName(_ m: GuideWalkthrough.Move) -> String {
      switch m {
      case .moved: "moved"
      case .finished: "finished"
      case .ignored: "ignored"
      }
    }

    @Test func walkthrough() throws {
      var cases: [[String: Any]] = []
      var walks: [(String, GuideWalkthrough?)] = [("where_to_click", .whereToClick())]
      for t in GuideCatalog.tutorial.tasks {
        walks.append(("task:\(t.id)", GuideWalkthrough(task: t)))
      }
      for c in GuideCatalog.scenarios.flatMap(\.cards) + GuideLessons.all.flatMap(\.cards) {
        walks.append(("card:\(c.id)", GuideWalkthrough(card: c)))
      }
      let strangers = ["nowhere", "", "entry.line ", GuideTarget.toolbarSettings]
      for (index, (source, built)) in walks.enumerated() {
        var rng = SplitMix(state: UInt64(index) &+ 77)
        guard var walk = built else {
          cases.append(["input": ["source": source, "moves": []], "expected": NSNull()])
          continue
        }
        var moves: [String] = []
        var played: [[String: Any]] = []
        for _ in 0..<(walk.steps.count * 2 + 2) {
          let move: String
          switch rng.below(4) {
          case 0: move = "next"
          case 1: move = "click:" + rng.pick(strangers)
          default: move = "click:" + walk.current.target
          }
          moves.append(move)
          let result =
            move == "next" ? walk.next() : walk.clicked(String(move.dropFirst("click:".count)))
          played.append([
            "move": moveName(result), "index": walk.index, "last": walk.isLast,
            "position": [walk.position.number, walk.position.total],
          ])
          if result == .finished { break }
        }
        cases.append([
          "input": ["source": source, "moves": moves],
          "expected": ["steps": walk.steps.count, "played": played],
        ])
      }
      try VectorFile.check("CoreGuide/walkthrough", cases: cases)
    }

    // MARK: - The memory

    func memory(_ p: GuideProgress) -> [String: Any] {
      [
        "first_launch_shown": p.firstLaunchShown,
        "whats_new_seen": VectorFile.nullable(p.whatsNewSeen),
        "tasks_done": p.tasksDone.sorted(by: scalarOrder),
        "events": p.events.sorted(by: scalarOrder), "tips_off": p.tipsOff,
        "profile": profile(p.profile),
      ]
    }

    @Test func memory() throws {
      var cases: [[String: Any]] = []
      let base =
        #"{"events":["transactions.searched"],"firstLaunchShown":true,"tasksDone":["task.coffee"],"tipsOff":false,"whatsNewSeen":"2.13.0"}"#
      let profileText =
        #""profile":{"hasLoans":true,"hasSubscriptions":false,"lifestyles":["kids","student"],"tracksCashback":false,"wantsACushion":true}"#
      var texts = [
        base,
        #"{"events":[],"firstLaunchShown":false,"tasksDone":[],"tipsOff":true}"#,
        #"{"events":[],"firstLaunchShown":false,"tasksDone":[],"tipsOff":true,"whatsNewSeen":null}"#,
        #"{"events":[],"firstLaunchShown":false,"tasksDone":[],"tipsOff":true,"profile":null}"#,
        #"{"events":[],"firstLaunchShown":true,"tasksDone":[],"tipsOff":false,"#
          + profileText + "}",
        #"{"events":[],"firstLaunchShown":true,"tasksDone":[],"tipsOff":false,"profile":{"hasLoans":true,"hasSubscriptions":false,"lifestyles":["kids","pirate"],"tracksCashback":false,"wantsACushion":true}}"#,
        #"{"events":[],"firstLaunchShown":true,"tasksDone":[],"tipsOff":false,"profile":{"hasLoans":true,"lifestyles":[],"tracksCashback":false,"wantsACushion":true}}"#,
        #"{"events":[],"firstLaunchShown":true,"tasksDone":[],"tipsOff":false,"profile":{"hasLoans":true,"hasSubscriptions":false,"lifestyles":["kids","kids"],"tracksCashback":false,"wantsACushion":true,"extra":1}}"#,
        #"{"events":["café","café","café","a"],"firstLaunchShown":true,"tasksDone":["task.coffee","task.coffee"],"tipsOff":false}"#,
        #"{"events":[],"firstLaunchShown":1,"tasksDone":[],"tipsOff":false}"#,
        #"{"events":[],"firstLaunchShown":true,"tasksDone":[],"tipsOff":"false"}"#,
        #"{"events":[],"firstLaunchShown":true,"tasksDone":[]}"#,
        #"{"events":[1],"firstLaunchShown":true,"tasksDone":[],"tipsOff":false}"#,
        #"{"events":"x","firstLaunchShown":true,"tasksDone":[],"tipsOff":false}"#,
        #"{"events":[],"firstLaunchShown":true,"tasksDone":[],"tipsOff":false,"whatsNewSeen":2.13}"#,
        #"{"events":[],"firstLaunchShown":true,"firstLaunchShown":false,"tasksDone":[],"tipsOff":false}"#,
        #"{"events":[],"firstLaunchShown":true,"tasksDone":[],"tipsOff":false,"whatsNewSeen":"2\/13"}"#,
        #"[]"#, "", "null", #"{"#,
        #"  {"events":[ ],"firstLaunchShown":true , "tasksDone":[],"tipsOff":false}  "#,
      ]
      // Texts of the memory Swift itself writes, read back.
      for seed in 0..<12 {
        var rng = SplitMix(state: UInt64(seed) &+ 31)
        let p = GuideProgress(
          firstLaunchShown: rng.flip(), whatsNewSeen: rng.pick([nil, "1.3", "2.13.0"]),
          tasksDone: Set(rng.subset(GuideCatalog.tutorial.tasks.map(\.id))),
          events: Set(rng.subset(Self.tokens)), tipsOff: rng.flip(),
          profile: rng.flip()
            ? GuideProfile(
              lifestyles: Set(rng.subset(GuideLifestyle.allCases)), hasLoans: rng.flip(),
              hasSubscriptions: rng.flip(), tracksCashback: rng.flip(), wantsACushion: rng.flip())
            : nil)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.sortedKeys]
        let written = try encoder.encode(p)
        #expect(try JSONDecoder().decode(GuideProgress.self, from: written) == p)
        texts.append(canonicalMemory(p))
      }
      for t in texts {
        let read = try? JSONDecoder().decode(GuideProgress.self, from: Data(t.utf8))
        cases.append(["input": ["memory": t], "expected": read.map(memory) ?? NSNull()])
      }
      let monthTexts = [
        #"{"done":["month.accounts"],"hidden":true,"start":"2026-11-02"}"#,
        #"{"done":[],"hidden":false,"start":"2026-02-30"}"#,
        #"{"done":[],"hidden":false,"start":"2026-13-01"}"#,
        #"{"done":[],"hidden":false,"start":"2026--11--02"}"#,
        #"{"done":[],"hidden":false,"start":"+2026-1-2"}"#,
        #"{"done":[],"hidden":false,"start":"2026-11"}"#,
        #"{"done":[],"start":"2026-11-02"}"#,
        #"{"done":["a","a"],"hidden":false,"start":"2026-11-02","more":[]}"#,
        #"{"done":[],"hidden":false,"start":20261102}"#,
      ]
      for t in monthTexts {
        let read = try? JSONDecoder().decode(FirstMonthProgress.self, from: Data(t.utf8))
        cases.append([
          "input": ["first_month": t],
          "expected": read.map {
            ["start": $0.start.iso, "done": $0.done.sorted(by: scalarOrder), "hidden": $0.hidden]
          } ?? NSNull(),
        ])
      }
      try VectorFile.check("CoreGuide/memory", cases: cases)
    }

    /// A stored memory written with its sets in order, so the text is the same on every run.
    func canonicalMemory(_ p: GuideProgress) -> String {
      func list(_ items: [String]) -> String {
        "[" + items.map { quoted($0) }.joined(separator: ",") + "]"
      }
      func quoted(_ s: String) -> String {
        let data = try! JSONSerialization.data(
          withJSONObject: [s], options: [.withoutEscapingSlashes])
        return String(String(decoding: data, as: UTF8.self).dropFirst().dropLast())
      }
      var members = [
        #""events":"# + list(p.events.sorted(by: scalarOrder)),
        #""firstLaunchShown":"# + String(p.firstLaunchShown),
      ]
      if let profile = p.profile {
        members.append(
          #""profile":{"hasLoans":\#(profile.hasLoans),"hasSubscriptions":\#(profile.hasSubscriptions),"lifestyles":"#
            + list(profile.lifestyles.map(\.rawValue).sorted())
            + #","tracksCashback":\#(profile.tracksCashback),"wantsACushion":\#(profile.wantsACushion)}"#
        )
      }
      members.append(#""tasksDone":"# + list(p.tasksDone.sorted()))
      members.append(#""tipsOff":"# + String(p.tipsOff))
      if let seen = p.whatsNewSeen { members.append(#""whatsNewSeen":"# + quoted(seen)) }
      return "{" + members.joined(separator: ",") + "}"
    }
  }

#endif
