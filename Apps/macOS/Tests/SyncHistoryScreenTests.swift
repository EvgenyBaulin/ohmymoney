import AppCore
import Foundation
import XCTest

@testable import OhMyMoney

// Synthetic data only.

/// What the screens of the journal of changes, the cashback advisor and the sync key show: the
/// tab «История» in words with the device and no hidden account named, the ceilings and the day
/// of the choice through the rules sheet, the month's choice and its rules, the lines of «Стоит
/// посмотреть» about cashback, the missed cashback, and the key in the keychain — in both
/// languages.
@MainActor
final class SyncHistoryScreenTests: XCTestCase {
  private var suites: [String] = []

  override func tearDown() async throws {
    for suite in suites { UserDefaults.standard.removePersistentDomain(forName: suite) }
    suites = []
  }

  private func defaults() throws -> UserDefaults {
    let suite = "ohmymoney.tests.synchistory.\(UUID().uuidString)"
    suites.append(suite)
    return try XCTUnwrap(UserDefaults(suiteName: suite))
  }

  private func environment(_ choice: AppLanguage.Choice) -> AppEnvironment {
    let environment = AppEnvironment()
    environment.language.choice = choice
    return environment
  }

  private func at(_ s: Int) -> SyncInstant {
    SyncInstant(String(format: "2026-11-01T12:%02d:%02dZ", s / 60, s % 60))!
  }

  // MARK: - History

  private let visible = UUID()
  private let hidden = UUID()

  private func historyText(_ environment: AppEnvironment, covered: Bool) -> OperationHistoryText {
    var names = OperationHistoryText.Names()
    let accounts = [visible: "Everyday", hidden: "Secret Savings"]
    names.account = { accounts[$0] }
    let language = environment.language
    let money = environment.money
    return OperationHistoryText(
      names: names, hiddenAccounts: covered ? [hidden] : [], ownDeviceId: "mac",
      text: { language($0, table: "SyncHistory") }, money: { money.exact($0, currency: $1) },
      moment: { environment.dates.moment($0) })
  }

  private func events() -> [HistoryEvent] {
    let records = [
      ChangeRecord(
        seq: 1, key: RecordKey(table: "transactions", uuid: "op"), op: .created, at: at(1),
        deviceId: "mac", deviceName: "",
        fields: [
          "note": .string("coffee"), "payment_method_id": .string(visible.uuidString),
          "amount_e4": .int(2_500_000),
        ]),
      ChangeRecord(
        seq: 2, key: RecordKey(table: "transactions", uuid: "op"), op: .updated, at: at(9),
        deviceId: "phone", deviceName: "iPhone",
        fields: [
          "note": .string("latte"), "payment_method_id": .string(hidden.uuidString),
          "amount_e4": .int(3_000_000), "amount_rub_e4": .int(3_000_000),
          "dedup_key": .string("x"), "posted_on": .string("2026-11-01"),
        ]),
    ]
    return ChangeHistory.events(forOperation: "op", records: records)
  }

  func testTheHistoryNamesTheDeviceTheFieldsAndNoHiddenAccount() {
    for choice in [AppLanguage.Choice.russian, .english] {
      let environment = environment(choice)
      let rows = historyText(environment, covered: true).rows(events())
      XCTAssertEqual(rows.count, 2)
      XCTAssertTrue(rows[0].title.contains("iPhone"), rows[0].title)
      XCTAssertTrue(
        rows[1].title.contains(environment.language("history.device.this", table: "SyncHistory")))
      let lines = rows[0].lines.joined(separator: "\n")
      XCTAssertTrue(lines.contains("coffee") && lines.contains("latte"), lines)
      XCTAssertFalse(lines.contains("Secret Savings"), "\(choice): a covered account is not named")
      XCTAssertTrue(
        lines.contains(environment.language("history.hidden.account", table: "SyncHistory")), lines)
      // The rubles follow from the amount and are not said; the other unshown field is counted.
      XCTAssertEqual(rows[0].lines.count, 4, lines)
      XCTAssertFalse(rows[0].when.isEmpty)
      let revealed = historyText(environment, covered: false).rows(events())
      XCTAssertTrue(revealed[0].lines.joined().contains("Secret Savings"))
    }
  }

  func testEveryKeyOfTheNewCatalogIsThereInBothLanguages() {
    let keys =
      [
        "history.tab.details", "history.tab.history", "history.empty", "history.empty.dataSet",
        "history.kind.created", "history.kind.edited", "history.kind.deleted",
        "history.kind.restored", "history.device.this", "history.device.other",
        "history.part.added", "history.part.removed", "history.part.prefix", "history.more",
        "history.gone", "history.hidden.account", "history.hidden.card",
        "cashback.cap.rule", "cashback.cap.account", "cashback.cap.none", "cashback.cap.perMonth",
        "cashback.cap.unreadable", "cashback.choiceDay", "cashback.choiceDay.none",
        "cashback.choiceDay.day", "cashback.choiceDay.last", "cashback.choice.open",
        "cashback.choice.title", "cashback.choice.best", "cashback.choice.mapping",
        "cashback.missed.open", "cashback.missed.title", "cashback.missed.line",
        "recovery.key.header", "recovery.key.hint",
      ] + OperationHistoryText.shownFields.map { "history.field.\($0)" } + CashbackNoteText.keys
    for choice in [AppLanguage.Choice.russian, .english] {
      let environment = environment(choice)
      for key in keys {
        XCTAssertNotEqual(environment.language(key, table: "SyncHistory"), key, "\(choice) \(key)")
      }
    }
  }

  // MARK: - Ceilings and the day of the choice

  func testTheRulesSheetCarriesTheCeilingsAndTheDay() {
    let account = UUID()
    let food = UUID()
    let rule = CashbackRule(
      accountId: account, categoryId: food, percent: CashbackPercent(e4: 50_000)!,
      monthlyCapE4: AmountE4(whole: 500))
    var draft = CashbackRulesDraft(
      holders: [.account(account)], accountId: account, rules: [rule],
      month: MonthKey(year: 2026, month: 11),
      settings: CashbackAccountSettings(monthlyCapE4: AmountE4(whole: 3_000), choiceDay: 5))
    XCTAssertEqual(draft.always.first?.capText, "500")
    XCTAssertEqual(draft.accountCapText, "3000")
    XCTAssertEqual(draft.rules?.first?.monthlyCapE4, AmountE4(whole: 500))
    var row = draft.always[0]
    row.capText = "abc"
    draft.update(row)
    XCTAssertNil(draft.rules, "a ceiling that does not read keeps «Сохранить» off")
    row.capText = ""
    draft.update(row)
    XCTAssertEqual(draft.rules?.first?.monthlyCapE4, AmountE4??.some(nil))
    draft.accountCapText = "1500"
    draft.settings.choiceDay = 31
    let settings = draft.settingsToSave
    XCTAssertEqual(settings?.monthlyCapE4, AmountE4(whole: 1_500))
    XCTAssertEqual(settings?.choiceDay, 31)
    let applied = settings?.applied(to: PaymentMethod(id: account, name: "Card"))
    XCTAssertEqual(applied?.cashbackMonthlyCapE4, AmountE4(whole: 1_500))
    XCTAssertEqual(applied?.cashbackChoiceDay, 31)
    draft.accountCapText = "-"
    XCTAssertNil(draft.settingsToSave)
  }

  func testANewCeilingAloneIsAChangeOfTheRule() {
    let old = CashbackRule(accountId: UUID(), percent: CashbackPercent(e4: 10_000)!)
    var new = old
    new.monthlyCapE4 = AmountE4(whole: 100)
    let diff = CashbackRules.diff(old: [old], new: [new])
    XCTAssertEqual(diff.upserts.first?.monthlyCapE4, AmountE4(whole: 100))
    XCTAssertEqual(diff.upserts.first?.id, old.id)
  }

  // MARK: - The month's choice

  func testTheMonthsChoiceWritesTheBanksTableAndTheRules() throws {
    let bank = UUID()
    let account = UUID()
    let food = UUID()
    let cafes = UUID()
    let november = MonthKey(year: 2026, month: 11)
    var draft = CashbackChoiceDraft(
      accountId: account, bankId: bank, month: november, offers: [],
      mappings: [BankCategoryMapping(bankId: bank, label: "Супермаркеты", categoryId: food)])
    XCTAssertEqual(draft.pick, 3)
    draft.rows = [
      .init(label: "Супермаркеты", percentText: "5"),
      .init(label: "Кафе", percentText: "7"),
      .init(label: "АЗС", percentText: "x"),
    ]
    XCTAssertFalse(draft.canSave)
    draft.rows[2].percentText = "3"
    XCTAssertTrue(draft.canSave)
    draft.mapping[BankCategoryMapping.normalized("Кафе")] = cafes
    draft.pick = 2
    let tree = CategoryTree([
      CoreKit.Category(id: food, kind: .expense, name: "Food"),
      CoreKit.Category(id: cafes, kind: .expense, name: "Cafes"),
    ])
    let spending = [food: AmountE4(whole: 10_000), cafes: AmountE4(whole: 2_000)]
    let best = try XCTUnwrap(draft.best(spending: spending, tree: tree, accountCap: nil).first)
    // 500 + 140 beats anything with the fuel nobody maps.
    XCTAssertEqual(best.expectedRub, AmountE4(whole: 640))
    draft.take(best)
    XCTAssertEqual(draft.offers.filter(\.chosen).map(\.label).sorted(), ["Кафе", "Супермаркеты"])
    XCTAssertEqual(Set(draft.mappings.map(\.label)), ["Супермаркеты", "Кафе"])
    let standing = CashbackRule(accountId: account, percent: CashbackPercent(e4: 10_000)!)
    let old = CashbackRule(
      accountId: account, categoryId: UUID(), month: november, percent: CashbackPercent(e4: 1)!)
    let rules = draft.rules(replacing: [standing, old])
    XCTAssertTrue(rules.contains(standing), "the standing rate stays")
    XCTAssertFalse(rules.contains(old), "the month's earlier choice goes")
    XCTAssertEqual(
      Set(rules.filter { $0.month == november }.compactMap(\.categoryId)), [food, cafes])
    draft.rows[2].chosen = true
    XCTAssertEqual(draft.unmappedChosen, ["АЗС"])
  }

  /// The merchant codes of a label: they read from the bank's table, a list that does not read
  /// stops the save, and they are kept when the sheet maps the label to another category or
  /// saves it unchanged — a save never drops the lists of a row.
  func testTheMonthsChoiceKeepsAndEditsTheMerchantCodesOfALabel() throws {
    let bank = UUID()
    let account = UUID()
    let cafes = UUID()
    let fastFood = UUID()
    let november = MonthKey(year: 2026, month: 11)
    let stored = BankCategoryMapping(
      bankId: bank, label: "Рестораны", categoryId: cafes,
      includeCodes: try XCTUnwrap(MerchantCodeList(parsing: "5811-5814")),
      excludeCodes: try XCTUnwrap(MerchantCodeList(parsing: "5813")))
    let other = BankCategoryMapping(
      bankId: bank, label: "Аптеки", categoryId: cafes,
      excludeCodes: try XCTUnwrap(MerchantCodeList(parsing: "5122")))
    var draft = CashbackChoiceDraft(
      accountId: account, bankId: bank, month: november, offers: [], mappings: [stored, other])
    let key = BankCategoryMapping.normalized("Рестораны")
    XCTAssertEqual(draft.includeText[key], "5811-5814")
    XCTAssertEqual(draft.excludeText[key], "5813")
    draft.rows = [.init(label: "Рестораны", percentText: "5")]
    // Saved unchanged: the row keeps its id and lists; a label not on the sheet is untouched.
    XCTAssertEqual(Set(draft.mappings), [stored, other])
    // A list that does not read stops the save and names the label.
    draft.includeText[key] = "58x1"
    XCTAssertEqual(draft.codeProblems, [key])
    XCTAssertFalse(draft.canSave)
    draft.includeText[key] = "5814, 5811–5812"
    XCTAssertTrue(draft.canSave)
    let edited = try XCTUnwrap(draft.mappings.first { $0.id == stored.id })
    XCTAssertEqual(edited.includeCodes.text, "5811-5812, 5814")
    XCTAssertEqual(edited.excludeCodes.text, "5813")
    // Mapped to another category: the same row, the lists go with it.
    draft.mapping[key] = fastFood
    let moved = try XCTUnwrap(draft.mappings.first { $0.id == stored.id })
    XCTAssertEqual(moved.categoryId, fastFood)
    XCTAssertEqual(moved.includeCodes.text, "5811-5812, 5814")
    XCTAssertEqual(moved.excludeCodes.text, "5813")
    // Emptied: no list, by category again.
    draft.includeText[key] = ""
    draft.excludeText[key] = " "
    XCTAssertFalse(try XCTUnwrap(draft.mappings.first { $0.id == stored.id }).hasCodes)
    // The best choice counts the codes: 5812 in Fast food is the label's after the move.
    draft.includeText[key] = "5812"
    draft.rows[0].chosen = false
    let tree = CategoryTree([
      CoreKit.Category(id: cafes, kind: .expense, name: "Cafes"),
      CoreKit.Category(id: fastFood, kind: .expense, name: "Fast food"),
    ])
    let coded = CashbackChoiceAdvisor.CodedSpending(
      plain: [cafes: AmountE4(whole: 1_000)],
      buckets: [.init(categoryId: cafes, mcc: "5812"): AmountE4(whole: 1_000)])
    let best = try XCTUnwrap(draft.best(coded: coded, tree: tree, accountCap: nil).first)
    XCTAssertEqual(best.expectedRub, AmountE4(whole: 50))
  }

  func testTheLinesOfCashbackInBothLanguages() {
    let account = UUID()
    let card = UUID()
    let place = UUID()
    let category = UUID()
    let notes: [CashbackNote] = [
      .choose(CashbackChoiceDue(accountId: account, month: MonthKey(year: 2026, month: 11))),
      .payHere(
        PayHereHint(
          month: MonthKey(year: 2026, month: 11), placeId: place, categoryId: category,
          best: CashbackCandidate(holder: .card(card), accountId: account),
          bestPercent: CashbackPercent(e4: 50_000)!, usual: nil, usualPercent: .zero,
          gainRub: AmountE4(whole: 240))),
      .trap(
        CashbackTrap(
          month: MonthKey(year: 2026, month: 11), categoryId: category,
          spentRub: AmountE4(whole: 3_000), cashbackRub: AmountE4(whole: 150),
          usualRub: AmountE4(whole: 1_000))),
    ]
    for choice in [AppLanguage.Choice.russian, .english] {
      let environment = environment(choice)
      let names = [account: "T-Bank", card: "Black"]
      let labels = [place: "Corner shop", category: "Pharmacy"]
      for note in notes {
        let text = CashbackNoteText.text(note, accounts: names, labels: labels, environment)
        XCTAssertFalse(text.contains("%@"), text)
        switch note {
        case .choose: XCTAssertTrue(text.contains("T-Bank"), text)
        case .payHere: XCTAssertTrue(text.contains("Corner shop") && text.contains("Black"), text)
        case .trap: XCTAssertTrue(text.contains("Pharmacy"), text)
        }
        XCTAssertFalse(CashbackNoteText.symbol(note).isEmpty)
      }
      XCTAssertEqual(WorthALookNoteText.actions(.cashback(notes[0])), [.chooseCashback, .done])
      XCTAssertEqual(WorthALookNoteText.actions(.cashback(notes[2])), [.done])
      XCTAssertNotEqual(
        environment.language(
          WorthALookNoteText.Action.chooseCashback.key,
          table: WorthALookNoteText.Action.chooseCashback.table),
        WorthALookNoteText.Action.chooseCashback.key)
    }
  }

  func testACoveredAccountTakesItsCashbackLinesAway() {
    let secret = UUID()
    var account = PaymentMethod(id: secret, name: "Secret Savings")
    account.hidden = true
    let ledger = Ledger(dataset: Dataset(paymentMethods: [account]), calendar: .utc)
    let hiddenOps = HiddenOperations(accounts: HiddenAccounts(ids: [secret]), cards: [])
    let note = WorthALookNote.cashback(
      .choose(CashbackChoiceDue(accountId: secret, month: MonthKey(year: 2026, month: 11))))
    XCTAssertTrue(WorthALookCover.hides(note, hidden: hiddenOps, ledger: ledger))
    let trap = WorthALookNote.cashback(
      .trap(
        CashbackTrap(
          month: MonthKey(year: 2026, month: 11), categoryId: UUID(), spentRub: .zero,
          cashbackRub: .zero, usualRub: .zero)))
    XCTAssertFalse(WorthALookCover.hides(trap, hidden: hiddenOps, ledger: ledger))
  }

  func testMissedCashbackOfAnEmptyBookSaysNothingIsMissed() {
    let ledger = Ledger(dataset: Dataset(), calendar: .utc)
    let model = MissedCashbackModel.build(
      ledger: ledger, today: DateOnly(year: 2026, month: 11, day: 2), hidden: [])
    XCTAssertTrue(model.rows.isEmpty)
    XCTAssertEqual(model.totalRub, .zero)
  }

  // MARK: - The sync key

  func testTheKeyIsMadeOnce() throws {
    let store = InMemorySyncKeyStore()
    let (key, created) = try store.keyCreatingIfNeeded()
    XCTAssertTrue(created)
    XCTAssertEqual(try store.keyCreatingIfNeeded().key, key)
    XCTAssertFalse(try store.keyCreatingIfNeeded().created)
  }

  /// 0715: a key an older version kept on this device moves to iCloud Keychain when it is read,
  /// and the device's own item goes only after that.
  func testAKeyOnTheDeviceMovesToICloudKeychain() throws {
    let key = SyncKey.generate()
    let synced = InMemorySyncKeyStore()
    let local = InMemorySyncKeyStore(key)
    let store = MovingSyncKeyStore(synced: synced, local: local)
    XCTAssertEqual(try store.read(), key)
    XCTAssertEqual(synced.load(), key)
    XCTAssertNil(local.load())
    XCTAssertEqual(try store.read(), key)
    XCTAssertFalse(try store.keyCreatingIfNeeded().created)
  }

  /// A key that cannot be written to iCloud Keychain yet stays on the device, and is read.
  func testAKeyStaysOnTheDeviceUntilICloudKeychainTakesIt() throws {
    let key = SyncKey.generate()
    let local = InMemorySyncKeyStore(key)
    let store = MovingSyncKeyStore(synced: RefusingKeyStore(), local: local)
    XCTAssertEqual(try store.read(), key)
    XCTAssertEqual(local.load(), key)
  }

  /// A build that may not use iCloud Keychain keeps a new key on the device, as before.
  func testABuildWithoutICloudKeychainKeepsTheKeyOnTheDevice() throws {
    let local = InMemorySyncKeyStore()
    let store = MovingSyncKeyStore(synced: UnsupportedKeyStore(), local: local)
    let (key, created) = try store.keyCreatingIfNeeded()
    XCTAssertTrue(created)
    XCTAssertEqual(local.load(), key)
    XCTAssertEqual(try store.read(), key)
  }

  /// A key another device put in iCloud Keychain a moment ago wins over a new one: two devices
  /// never end up with different keys by overwriting each other.
  func testAKeyThatJustArrivedIsNotOverwritten() throws {
    let theirs = SyncKey.generate()
    let local = InMemorySyncKeyStore()
    let store = MovingSyncKeyStore(synced: ArrivingKeyStore(arrived: theirs), local: local)
    let (key, created) = try store.keyCreatingIfNeeded()
    XCTAssertEqual(key, theirs)
    XCTAssertFalse(created)
    XCTAssertNil(local.load())
  }

  /// A key that came through iCloud Keychain is the one read, with nothing on the device.
  func testAKeyFromICloudKeychainIsReadAsItIs() throws {
    let key = SyncKey.generate()
    let store = MovingSyncKeyStore(
      synced: InMemorySyncKeyStore(key), local: InMemorySyncKeyStore())
    XCTAssertEqual(try store.read(), key)
    XCTAssertFalse(try store.keyCreatingIfNeeded().created)
  }
}

/// iCloud Keychain where another device's key has just arrived: not seen by the read, but the
/// add finds it.
private struct ArrivingKeyStore: SyncKeyStoring {
  let arrived: SyncKey
  func load() -> SyncKey? { nil }
  func save(_ key: SyncKey) throws {}
  func adding(_ key: SyncKey) throws -> SyncKey { arrived }
}

/// iCloud Keychain that refuses a write (locked, not signed in yet).
private struct RefusingKeyStore: SyncKeyStoring {
  func load() -> SyncKey? { nil }
  func save(_ key: SyncKey) throws { throw KeychainSyncKeyStore.Failure.status(-25308) }
}

/// A build without the entitlement for iCloud Keychain.
private struct UnsupportedKeyStore: SyncKeyStoring {
  func load() -> SyncKey? { nil }
  func read() throws -> SyncKey? { throw KeychainSyncKeyStore.Failure.unsupported }
  func save(_ key: SyncKey) throws { throw KeychainSyncKeyStore.Failure.unsupported }

}
