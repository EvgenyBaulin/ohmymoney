import AppCore
import SwiftUI

/// An account as the editor holds it until «Сохранить»: its name and kind, the bank it is under,
/// its currencies in order — the first is the main one —, its group, whether it is main, its
/// other names and the balances typed for currencies never counted.
struct AccountDraft: Equatable {
  var id: UUID
  var name: String
  var kind: PaymentMethodKind
  /// The first is the main currency: an operation in a currency the account does not hold is
  /// charged in it.
  var currencies: [CurrencyCode]
  var groupId: UUID?
  /// The bank the account is under; `nil`: a bank of its own, a new one named `newBankName` —
  /// like the account when that is empty — or the live bank of that name.
  var bankId: UUID?
  var newBankName = ""
  var isMain: Bool
  var aliases: [String]
  /// «Остаток сейчас», as typed, by currency; an empty field counts nothing.
  var openings: [CurrencyCode: String] = [:]
  /// «Проценты»: the interest the balance earns, as typed.
  var interest = InterestDraft(nil)
  /// «Деньги подушки безопасности»: the money of the account, every currency of it, is the
  /// owner's safety cushion.
  var cushion = false
  /// «Кредитная карта»: the terms of a credit card, as typed.
  var credit = CreditDraft(nil)
  /// «Основная карта»: the card a purchase on the account is made with unless it says
  /// otherwise; `nil` — none chosen.
  var mainCardId: UUID?
  /// «Название карты»: the first card of a credit card that has none yet, as typed; empty — the
  /// card is named like the account.
  var firstCardName = ""
  /// «Цвет счёта»: the key of a colour of the palette (`AccountAccent`); `nil` — none.
  var accent: String?
  /// «Скрытый счёт»: kept out of the lists while the hidden accounts are covered.
  var isHidden = false
  /// «Чужая карта»: someone else's money (`BorrowedCardTerms`), with whose it is and the income
  /// category of a transfer from it to an account of the owner; `nil` — the default one.
  var isBorrowed = false
  var borrowedPersonId: UUID?
  var borrowedIncomeCategoryId: UUID?
  /// «Копилка»: an account the owner puts money aside to, with interest or not.
  var piggy = false
  /// «ИИС»: an individual investment account — the transfers into it count towards the deduction.
  var iis = false
  /// «Цифровой рубль»: a wallet of the digital ruble — rubles only, no interest, no cashback.
  var digitalRuble = false
  /// «Баллы сгорают»: the day the nearest points burn and how many, as typed (empty — all).
  var pointsBurnOn: DateOnly?
  var pointsBurnText = ""
  /// «Только в категории» and «Только в месте»: where the points of a shop or an app are earned
  /// and spent; `nil` — anywhere.
  var pointsScopeCategoryId: UUID?
  var pointsScopePlaceId: UUID?

  /// The fields of an account there is.
  init(_ account: PaymentMethod) {
    id = account.id
    name = account.name
    kind = account.kind
    currencies = account.currencies
    groupId = account.groupId
    bankId = account.bankId
    isMain = account.isDefault
    aliases = account.aliases
    interest = InterestDraft(account.interest)
    cushion = account.cushion
    credit = CreditDraft(account.credit)
    mainCardId = account.mainCardId
    accent = account.accent
    isHidden = account.hidden
    isBorrowed = account.isBorrowed
    borrowedPersonId = account.borrowed?.personId
    borrowedIncomeCategoryId = account.borrowed?.incomeCategoryId
    piggy = account.piggy
    iis = account.taxDeduction == .iis
    digitalRuble = account.digitalRuble
    pointsBurnOn = account.pointsBurn?.on
    pointsBurnText =
      account.pointsBurn?.amountE4.map { NumberText.decimal($0.decimal, fractionDigits: 0...2) }
      ?? ""
    pointsScopeCategoryId = account.pointsScope?.categoryId
    pointsScopePlaceId = account.pointsScope?.placeId
  }

  /// The points are tied to a place or a category.
  var hasPointsScope: Bool { pointsScopeCategoryId != nil || pointsScopePlaceId != nil }

  /// The account holds points, so the editor shows «Баллы»: another account pays its cashback as
  /// points to it, its points burn or are tied to a place or a category, or its main currency is
  /// one of the owner's own that is no coin (the points of a shop or an app that no card names;
  /// a coin priced from the network is money, not points).
  static func holdsPoints(
    _ draft: AccountDraft, accounts: [PaymentMethod], catalog: CurrencyCatalog
  ) -> Bool {
    if CashbackPoints.owners(among: accounts)[draft.id] != nil || draft.pointsBurnOn != nil
      || draft.hasPointsScope
    {
      return true
    }
    guard let own = catalog.currency(draft.currencies.first ?? .rub) else { return false }
    return own.coinId == nil && own.rateSource != .coingecko
  }

  /// A new account: a bank account in the default currency, in no group, under a bank — `bank`
  /// when it is given (an account added from a bank), else a new one.
  init(newIn currency: CurrencyCode, kind: PaymentMethodKind = .card, bank: UUID? = nil) {
    id = UUID()
    name = ""
    self.kind = kind
    currencies = [currency]
    groupId = nil
    bankId = bank
    isMain = false
    aliases = []
  }

  /// The account the draft saves, over `previous` so what the editor does not show — the
  /// place in the list, the archive — stays as it was. The interest is laid on it apart, once
  /// it reads (`InterestDraft.terms(accountId:)`).
  func account(over previous: PaymentMethod?) -> PaymentMethod {
    var account =
      previous ?? PaymentMethod(id: id, name: name)
    account.name = name
    account.kind = kind
    account.currency = currencies.first
    account.otherCurrencies = Array(currencies.dropFirst())
    account.groupId = groupId
    account.bankId = bankId
    account.isDefault = isMain
    account.aliases = aliases
    account.cushion = cushion
    account.mainCardId = mainCardId
    account.accent = accent
    account.hidden = isHidden
    account.piggy = piggy
    account.taxDeduction = iis ? .iis : nil
    account.pointsBurn = pointsBurn
    account.pointsScope =
      PointsScope(placeId: pointsScopePlaceId, categoryId: pointsScopeCategoryId).nonEmpty
    account.borrowed =
      isBorrowed
      ? BorrowedCardTerms(personId: borrowedPersonId, incomeCategoryId: borrowedIncomeCategoryId)
      : nil
    if isBorrowed {
      // Someone else's money is none of the owner's: not his main account, in no group (no
      // total of a group holds it), not his cushion.
      account.isDefault = false
      account.groupId = nil
      account.cushion = false
      account.piggy = false
      account.taxDeduction = nil
    }
    // A wallet of the digital ruble: rubles alone, no interest, no cashback.
    account.digitalRuble = false
    return digitalRuble && !isBorrowed ? DigitalRuble.made(from: account) : account
  }

  /// The points that burn, as typed: a day, and how many unless the field is empty or does not
  /// read as a sum above zero (then all of them).
  var pointsBurn: PointsBurn? {
    guard let day = pointsBurnOn else { return nil }
    let typed = DecimalMath.parse(pointsBurnText)
    let amount = typed.flatMap { $0 > 0 ? try? AmountE4(decimal: $0) : nil }
    return PointsBurn(on: day, amountE4: amount)
  }

  mutating func add(_ currency: CurrencyCode) {
    guard !currencies.contains(currency) else { return }
    currencies.append(currency)
  }

  /// Takes a currency off; the last one stays — an account holds at least its main currency.
  mutating func remove(_ currency: CurrencyCode) {
    guard currencies.count > 1 else { return }
    currencies.removeAll { $0 == currency }
    openings[currency] = nil
  }

  /// The currency becomes the first, the main one; the others keep their order.
  mutating func makeMain(_ currency: CurrencyCode) {
    guard let index = currencies.firstIndex(of: currency), index > 0 else { return }
    currencies.insert(currencies.remove(at: index), at: 0)
  }

  /// One place up (`by: -1`) or down (`by: 1`).
  mutating func move(_ currency: CurrencyCode, by step: Int) {
    guard let index = currencies.firstIndex(of: currency) else { return }
    let target = index + step
    guard currencies.indices.contains(target) else { return }
    currencies.swapAt(index, target)
  }

  /// The balances typed, read as amounts: an empty field is left out, a field that does not
  /// read is refused by its currency.
  func typedOpenings() -> Result<[CurrencyCode: AmountE4], AccountRefusal> {
    var result: [CurrencyCode: AmountE4] = [:]
    for currency in currencies {
      let text = (openings[currency] ?? "").trimmingCharacters(in: .whitespaces)
      guard !text.isEmpty else { continue }
      // Read by the rule of every amount field: «1,500» is 1 500, «1,5» is 1.5, a formula
      // counts.
      guard let value = try? ExpressionEvaluator.evaluate(text),
        let amount = try? AmountE4(decimal: value)
      else {
        return .failure(.unreadableBalance(currency))
      }
      result[currency] = amount
    }
    return .success(result)
  }

  /// Enter writes the balance back the way the app writes amounts. A zero typed stays «0»: an
  /// empty field is «не знаю» and counts nothing, so zero must not be written back as empty.
  @MainActor mutating func settleOpening(_ currency: CurrencyCode) {
    guard let text = openings[currency], let settled = BalanceField.settledText(text)
    else { return }
    openings[currency] = settled
  }
}

/// The form of one account, new or there already: name, kind, currencies in order, group,
/// «Основной счёт», other names and, for a currency never counted, «Остаток сейчас». Shown
/// as a sheet from the settings and from the sidebar; «Сохранить» is one step of ⌘Z.
struct AccountEditor: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.store) private var store

  /// `nil` for a new account.
  let previous: PaymentMethod?
  /// Called once the sheet is done with: the id of the account saved or brought back from the
  /// archive, `nil` when nothing was written.
  let finish: (UUID?) -> Void

  @State private var draft: AccountDraft
  @State private var newBankId = UUID()
  @State private var firstCardId = UUID()
  @State private var books: AccountBooks?
  @State private var groups: [AccountGroup] = []
  @State private var banks: [Bank] = []
  /// Every account, for «Куда» of the interest.
  @State private var accounts: [PaymentMethod] = []
  @State private var enabled: [CurrencyCode] = []
  /// The live cards of the account, for «Основная карта».
  @State private var cards: [PaymentCard] = []
  @State private var refusal: AccountRefusal?
  @State private var failed = false
  /// «Условия банка», as typed.
  @State private var conditions = BankConditionsDraft()

  /// `bank`: the bank a new account is added to, from the menu of a bank.
  init(
    previous: PaymentMethod?, defaultCurrency: CurrencyCode, bank: UUID? = nil,
    finish: @escaping (UUID?) -> Void
  ) {
    self.previous = previous
    self.finish = finish
    _draft = State(
      initialValue: previous.map(AccountDraft.init)
        ?? AccountDraft(newIn: defaultCurrency, bank: bank))
  }

  private var actions: AccountActions { AccountActions(environment: environment, store: store) }

  private func t(_ key: String) -> String { environment.language(key, table: "Accounts") }

  var body: some View {
    VStack(alignment: .leading, spacing: 12) {
      Text(verbatim: t(previous == nil ? "account.editor.newTitle" : "account.editor.title"))
        .appFont(.headline)
      Form {
        NameField(
          title: t("account.editor.name"), text: $draft.name, identifier: "account.editor.name")
        PlanningNamesakeNotice(
          kind: .account, id: draft.id, name: $draft.name,
          otherNames: $draft.aliases, didRestore: { finish($0.id) })
        Picker(selection: $draft.kind) {
          ForEach(PaymentMethodKind.allCases, id: \.self) { kind in
            Text(verbatim: t(AccountText.kindKey(kind))).tag(kind)
          }
        } label: {
          Text(verbatim: t("account.editor.kind"))
        }
        BorrowedCardSection(draft: $draft, wasMain: wasMain)
        bankSection
        currenciesSection
        Section {
          AccountAccentPicker(
            selection: $draft.accent, name: { t($0.nameKey) },
            noneTitle: t("account.editor.accent.none"))
        } header: {
          Text(verbatim: t("account.editor.accent"))
        } footer: {
          Text(verbatim: t("account.editor.accentHint"))
            .secondaryInk()
        }
        if !draft.isBorrowed { groupAndMainSection }
        Section {
          Toggle(isOn: $draft.isHidden) {
            Text(verbatim: environment.language("account.editor.hidden", table: "PrivacyScreens"))
          }
          .accessibilityIdentifier("account.editor.hidden")
        } footer: {
          Text(
            verbatim: environment.language("account.editor.hiddenHint", table: "PrivacyScreens")
          )
          .secondaryInk()
        }
        if !cards.isEmpty {
          AccountMainCardPicker(selection: $draft.mainCardId, cards: cards)
        }
        if !draft.isBorrowed {
          AccountCreditSection(
            draft: $draft.credit, currency: draft.currencies.first ?? .rub)
        }
        if !draft.isBorrowed, draft.credit.isOn, cards.isEmpty {
          Section {
            NameField(
              title: t("account.credit.firstCard"), text: $draft.firstCardName,
              prompt: draft.name.isEmpty ? nil : draft.name,
              identifier: "account.editor.firstCard")
            PlanningNamesakeNotice(
              kind: .card, id: firstCardId,
              name: Binding(
                get: { draft.firstCardName.isEmpty ? draft.name : draft.firstCardName },
                set: { draft.firstCardName = $0 }), accountId: draft.id,
              didRestore: { finish($0.id) })
          } footer: {
            Text(verbatim: t("account.credit.firstCardHint"))
              .secondaryInk()
          }
        }
        if !draft.isBorrowed, !draft.digitalRuble {
          AccountInterestSection(draft: $draft.interest, payoutChoices: payoutChoices)
        }
        BankConditionsSection(
          draft: $conditions, currency: draft.currencies.first ?? .rub, isAccount: true)
        if !draft.isBorrowed {
          Section {
            Toggle(isOn: $draft.cushion) {
              Text(verbatim: t("account.editor.cushion"))
            }
            .accessibilityIdentifier("account.editor.cushion")
            Toggle(isOn: $draft.piggy) {
              Text(verbatim: t("account.editor.piggy"))
            }
            .accessibilityIdentifier("account.editor.piggy")
            Toggle(isOn: $draft.iis) {
              Text(verbatim: DeductionsText.t("deductions.account.field", environment))
            }
            .accessibilityIdentifier("account.editor.iis")
            Toggle(isOn: digitalRuble) {
              Text(verbatim: t("account.editor.digitalRuble"))
            }
            .accessibilityIdentifier("account.editor.digitalRuble")
          } footer: {
            Text(verbatim: t("account.editor.cushionHint") + "\n" + t("account.editor.piggyHint"))
              .secondaryInk()
            if draft.digitalRuble {
              Text(verbatim: t("account.editor.digitalRubleHint"))
                .secondaryInk()
            }
          }
        }
        if holdsPoints { pointsBurnSection }
        Section {
          AccountOtherNames(names: $draft.aliases)
        } header: {
          Text(verbatim: t("account.editor.otherNames"))
        } footer: {
          Text(verbatim: t("account.editor.otherNamesHint"))
            .secondaryInk()
        }
      }
      .formStyle(.grouped)

      if let refusal {
        AccountRefusalNote(refusal: refusal, restore: restoreFromArchive)
      }
      HStack {
        Spacer()
        Button(environment.language("action.cancel"), role: .cancel) { finish(nil) }
          .keyboardShortcut(.cancelAction)
        Button(environment.language("action.save"), action: save)
          .keyboardShortcut(.defaultAction)
          .buttonStyle(.borderedProminent)
          .disabled(books == nil || store.isWritingInBackground || !conditions.isValid)
      }
    }
    .padding(20)
    // No taller than the settings window it hangs from (620 points as it opens): a sheet taller
    // than that went past the bottom of the window, and of a smaller screen, with the fields
    // below. The form scrolls inside instead.
    .sheetFrame(width: 480)
    .frame(minHeight: 420, idealHeight: 600, maxHeight: 700)
    .task {
      groups = actions.groups
      banks = actions.banks
      accounts = actions.all
      enabled = actions.enabledCurrencies
      cards = CardRules.ordered(
        actions.cards.filter { !$0.archived }, of: draft.id, locale: environment.language.locale)
      if draft.mainCardId != nil, !cards.contains(where: { $0.id == draft.mainCardId }) {
        draft.mainCardId = nil
      }
      if let previous {
        conditions = BankConditionsDraft(
          BankConditionsStore.read(account: previous.id, environment))
      }
      books = await actions.books()
      // Without the books nothing can be checked or saved: said, not a greyed button alone.
      if books == nil { failed = true }
    }
    .onChange(of: draft) { _, _ in refusal = nil }
    .refusedWriteAlert($failed, environment)
  }

  /// The group to file it under and «Основной счёт»; someone else's card has neither.
  private var groupAndMainSection: some View {
    Section {
      Picker(selection: $draft.groupId) {
        Text(verbatim: t("account.editor.noGroup")).tag(UUID?.none)
        ForEach(groupChoices, id: \.id) { group in
          Text(verbatim: AccountText.groupTitle(group, environment)).tag(UUID?.some(group.id))
        }
      } label: {
        Text(verbatim: t("account.editor.group"))
      }
      Toggle(isOn: $draft.isMain) {
        Text(verbatim: t("account.editor.main"))
      }
      .disabled(wasMain || previous?.archived == true)
    } footer: {
      Text(verbatim: t(wasMain ? "account.editor.mainStays" : "account.editor.mainHint"))
        .secondaryInk()
    }
  }

  // MARK: The bank

  /// The bank the account is under: one of the live banks, or a new one, called like the account
  /// unless the owner names it. The bank the account is in is offered even from the archive.
  private var bankSection: some View {
    Section {
      Picker(selection: $draft.bankId) {
        Text(verbatim: t("account.editor.bank.new")).tag(UUID?.none)
        ForEach(bankChoices, id: \.id) { bank in
          Text(verbatim: bank.name).tag(UUID?.some(bank.id))
        }
      } label: {
        Text(verbatim: t("account.editor.bank"))
      }
      .accessibilityIdentifier("account.editor.bank")
      if draft.bankId == nil {
        NameField(
          title: t("account.editor.bank.newName"), text: $draft.newBankName,
          prompt: draft.name.trimmingCharacters(in: .whitespaces),
          identifier: "account.editor.newBankName")
        PlanningNamesakeNotice(
          kind: .bank, id: newBankId,
          name: Binding(
            get: { draft.newBankName.isEmpty ? draft.name : draft.newBankName },
            set: { draft.newBankName = $0 }),
          didRestore: { draft.bankId = $0.id }, onChange: { banks = actions.banks },
          dismissesOnRestore: false)
      }
    } footer: {
      Text(
        verbatim: t(
          draft.bankId == nil ? "account.editor.bank.newHint" : "account.editor.bank.hint")
      )
      .foregroundStyle(.secondary)
    }
  }

  /// The live banks, and the one the account is in even when it is in the archive.
  private var bankChoices: [Bank] {
    banks.filter { !$0.archived || $0.id == draft.bankId }
      .sorted { BankRules.precedes($0, $1, locale: environment.language.locale) }
  }

  // MARK: Currencies

  private var currenciesSection: some View {
    Section {
      ForEach(Array(draft.currencies.enumerated()), id: \.element) { index, currency in
        currencyRow(currency, isMain: index == 0, index: index)
        if countsOpening(currency) {
          LabeledContent {
            TextField(
              text: Binding(
                get: { draft.openings[currency] ?? "" },
                set: { draft.openings[currency] = $0 })
            ) {
              // Empty means not counted — no starting point —, which is not a zero balance.
              Text(verbatim: t("account.editor.notCounted"))
            }
            .appFont(.body.monospacedDigit())
            .multilineTextAlignment(.trailing)
            .frame(width: 140)
            .onSubmit { draft.settleOpening(currency) }
          } label: {
            Text(
              verbatim: environment.format(
                "account.editor.balanceNow", table: "Accounts", currency.code))
          }
        }
      }
      // A balance may be below zero: a credit card owes the bank.
      if draft.currencies.contains(where: countsOpening) {
        Text(verbatim: t("account.balance.creditHint"))
          .appFont(.caption)
          .secondaryInk()
          .fixedSize(horizontal: false, vertical: true)
      }
      Menu {
        ForEach(addable, id: \.code) { currency in
          Button(currency.code) { draft.add(currency) }
        }
      } label: {
        Label {
          Text(verbatim: t("account.editor.addCurrency"))
        } icon: {
          Image(systemName: "plus")
        }
      }
      .disabled(addable.isEmpty)
    } header: {
      Text(verbatim: t("account.editor.currencies"))
    } footer: {
      Text(verbatim: t("account.editor.currenciesHint"))
        .secondaryInk()
    }
  }

  private func currencyRow(_ currency: CurrencyCode, isMain: Bool, index: Int) -> some View {
    let locked = hasMoney(currency)
    let unknown = locked && books?.isUnknown(key(currency)) == true
    return HStack(spacing: 8) {
      Text(verbatim: currency.code)
        .appFont(.body.monospaced())
      Text(verbatim: environment.money.symbol(for: currency))
        .secondaryInk()
      if isMain {
        Text(verbatim: t("account.editor.mainCurrency"))
          .appFont(.caption)
          .secondaryInk()
      }
      Spacer()
      if locked {
        // Said in words, not only by a greyed button: money in this currency keeps it here —
        // or a balance nobody knows yet, which is not called money.
        Label {
          Text(
            verbatim: t(
              unknown ? "account.editor.currencyBalanceUnknown" : "account.editor.currencyHasMoney"
            ))
        } icon: {
          Image(systemName: "lock")
        }
        .appFont(.caption)
        .secondaryInk()
      }
      Menu {
        if !isMain {
          Button(t("account.editor.makeMainCurrency")) { draft.makeMain(currency) }
        }
        Button(t("account.editor.up")) { draft.move(currency, by: -1) }
          .disabled(index == 0)
        Button(t("account.editor.down")) { draft.move(currency, by: 1) }
          .disabled(index == draft.currencies.count - 1)
        Divider()
        Button(t("account.editor.removeCurrency"), role: .destructive) { draft.remove(currency) }
          .disabled(locked || draft.currencies.count == 1)
      } label: {
        Image(systemName: "ellipsis.circle")
          .accessibilityLabel(Text(verbatim: t("account.editor.currencyMenu")))
      }
      .menuStyle(.borderlessButton)
      .menuIndicator(.hidden)
      .fixedSize()
    }
  }

  /// Currencies switched on that the account does not hold yet.
  private var addable: [CurrencyCode] {
    enabled.filter { !draft.currencies.contains($0) }
  }

  /// The wallet of the digital ruble switch: on, the account takes rubles alone and leaves its
  /// interest behind.
  private var digitalRuble: Binding<Bool> {
    Binding(
      get: { draft.digitalRuble },
      set: { on in
        draft.digitalRuble = on
        guard on else { return }
        draft.currencies = [.rub]
        draft.interest = InterestDraft(nil)
        draft.credit = CreditDraft(nil)
      })
  }

  private var holdsPoints: Bool {
    AccountDraft.holdsPoints(draft, accounts: accounts, catalog: environment.currencyCatalog)
  }

  /// «Баллы сгорают»: the day and how many; the rate of a point is the rate of the currency of
  /// this account.
  private var pointsBurnSection: some View {
    Section {
      Toggle(isOn: pointsBurnSaid) {
        Text(verbatim: t("account.editor.pointsBurn"))
      }
      .accessibilityIdentifier("account.editor.pointsBurn")
      if draft.pointsBurnOn != nil {
        DatePicker(selection: pointsBurnDay, displayedComponents: .date) {
          Text(verbatim: t("account.editor.pointsBurnOn"))
        }
        LabeledContent {
          TextField(
            text: $draft.pointsBurnText, prompt: Text(verbatim: t("account.editor.pointsBurnAll"))
          ) {
            Text(verbatim: t("account.editor.pointsBurnAmount"))
          }
          .labelsHidden()
          .multilineTextAlignment(.trailing)
          .appFont(.body.monospacedDigit())
          .frame(width: 120)
          .accessibilityIdentifier("account.editor.pointsBurnAmount")
        } label: {
          Text(verbatim: t("account.editor.pointsBurnAmount"))
        }
      }
      PointsScopeFields(draft: $draft)
    } header: {
      Text(verbatim: t("account.editor.pointsTitle"))
    } footer: {
      Text(verbatim: t("account.editor.pointsHint")).secondaryInk()
      Text(verbatim: t("account.editor.pointsScopeHint")).secondaryInk()
    }
  }

  private var pointsBurnSaid: Binding<Bool> {
    Binding(
      get: { draft.pointsBurnOn != nil },
      set: { on in
        draft.pointsBurnOn = on ? (draft.pointsBurnOn ?? environment.today.adding(days: 30)) : nil
        if !on { draft.pointsBurnText = "" }
      })
  }

  private var pointsBurnDay: Binding<Date> {
    Binding(
      get: {
        environment.calendar.startOfDay(draft.pointsBurnOn ?? environment.today)
      },
      set: { draft.pointsBurnOn = environment.calendar.day(of: $0) })
  }

  /// Where the interest may go besides this account: the other live accounts, and the one it
  /// goes to now even from the archive or a hidden one, named as every list names them. The
  /// other hidden accounts are not offered while covered.
  private var payoutChoices: [AccountCardChoices.Item] {
    let shown = environment.shield.offered(accounts, keeping: draft.interest.payoutAccountId)
    let offered = AccountRules.ordered(
      shown.filter {
        $0.id != draft.id
          && ((!$0.archived && $0.hasBalance) || $0.id == draft.interest.payoutAccountId)
      }, locale: environment.language.locale, includeArchived: true)
    return AccountCardChoices.accountItems(
      accounts: offered, banks: banks, among: shown.filter { !$0.archived },
      locale: environment.language.locale)
  }

  /// The groups to file it under: the live ones, and the one it is in even when archived.
  private var groupChoices: [AccountGroup] {
    groups.filter { !$0.archived || $0.id == draft.groupId }
  }

  private var wasMain: Bool { previous?.isDefault == true && previous?.archived == false }

  private func key(_ currency: CurrencyCode) -> BalanceKey {
    BalanceKey(accountId: draft.id, currency: currency)
  }

  /// Money on the account in this currency: it cannot be taken off.
  private func hasMoney(_ currency: CurrencyCode) -> Bool {
    guard previous != nil, let books else { return false }
    return books.hasMoney(key(currency))
  }

  /// A currency never counted and never moved asks for its balance now.
  private func countsOpening(_ currency: CurrencyCode) -> Bool {
    // Someone else's card has no balance to type.
    guard !draft.isBorrowed, let books else { return false }
    return !books.balances.hasHistory(key(currency))
  }

  // MARK: Saving

  private func save() {
    guard let books else { return }
    guard !draft.currencies.isEmpty else {
      refusal = .noCurrency
      return
    }
    let openings: [CurrencyCode: AmountE4]
    switch draft.typedOpenings() {
    case .success(let typed): openings = typed
    case .failure(let reason):
      refusal = reason
      return
    }
    var account = draft.account(over: previous)
    if draft.isBorrowed || draft.digitalRuble {
      // Someone else's money earns the owner no interest and is no debt of his to a bank, and a
      // wallet of the digital ruble earns none either.
      account.interest = nil
      account.credit = nil
    } else {
      switch draft.interest.terms(accountId: draft.id) {
      case .success(let terms): account.interest = terms
      case .failure(let issue):
        refusal = .interest(issue)
        return
      }
      switch draft.credit.terms() {
      case .success(let terms): account.credit = terms
      case .failure(let issue):
        refusal = .credit(issue)
        return
      }
    }
    switch actions.save(
      account, previous: previous, openings: draft.isBorrowed ? [:] : openings, books: books,
      newBankNamed: draft.bankId == nil ? draft.newBankName : nil,
      firstCardNamed: draft.firstCardName, newBankId: newBankId,
      firstCardId: firstCardId)
    {
    case .done:
      Self.logCushion(of: account, previous: previous)
      if case .success(let typed) = conditions.conditions(
        accountId: account.id, cardId: nil, currency: account.mainCurrency)
      {
        if !BankConditionsStore.write(typed, environment) { failed = true }
      }
      finish(account.id)
    case .refused(let reason): refusal = reason
    case .failed: failed = true
    }
  }

  /// A saved account that became or stopped being money of the cushion is said in the journal,
  /// by count only.
  static func logCushion(of account: PaymentMethod, previous: PaymentMethod?) {
    guard account.cushion != (previous?.cushion ?? false) else { return }
    AppLog.info(
      "cushion.accounts.changed", .db, "an account of the safety cushion changed",
      [LogPair("accounts", .count(1)), LogPair("cushion", .flag(account.cushion))])
  }

  /// A new account named like one in the archive: that one comes back instead of a second
  /// account with the same name.
  private func restoreFromArchive(_ id: UUID) {
    switch actions.restore(id) {
    case .done: finish(id)
    case .refused(let reason): refusal = reason
    case .failed: failed = true
    }
  }
}

/// A name field of a grouped form: its label on the left as before, its text read from the left.
/// The form puts the text of a labelled field on the right, where a space typed last — «Сбер. » —
/// shows only once the next letter comes, as if it had not been typed; the alignment of the text
/// is taken back only from a field whose own label is hidden, so the label is drawn beside it.
/// VoiceOver still hears the field by `title`. Amounts stay on the right, under each other.
struct NameField: View {
  let title: String
  @Binding var text: String
  /// The grey text of an empty field.
  var prompt: String? = nil
  /// How a UI test finds the field.
  let identifier: String

  var body: some View {
    LabeledContent {
      TextField(text: $text, prompt: prompt.map { Text(verbatim: $0) }) {
        Text(verbatim: title)
      }
      .labelsHidden()
      .multilineTextAlignment(.leading)
      .accessibilityIdentifier(identifier)
    } label: {
      Text(verbatim: title)
    }
  }
}

/// The other names of an account or of a card, one row each with ×, and a field to add one: the
/// entry line knows the account by any of them («Т-Банк» — «тинькофф», «тинек»), and a card too,
/// putting the operation on the card's account («кофе 300 виртуалка»).
struct AccountOtherNames: View {
  @Dependency(\.environment) private var environment
  @Binding var names: [String]
  @State private var typed = ""

  var body: some View {
    ForEach(Array(names.enumerated()), id: \.offset) { index, name in
      HStack {
        Text(verbatim: name)
        Spacer()
        Button {
          names.remove(at: index)
        } label: {
          Image(systemName: "xmark.circle.fill")
            .secondaryInk()
            .accessibilityLabel(
              Text(verbatim: environment.language("account.editor.removeName", table: "Accounts")))
        }
        .buttonStyle(.borderless)
      }
    }
    HStack {
      NameField(
        title: environment.language("account.editor.newName", table: "Accounts"), text: $typed,
        identifier: "account.editor.newOtherName"
      )
      .onSubmit(add)
      Button(environment.language("action.add"), action: add)
        .disabled(typed.trimmingCharacters(in: .whitespaces).isEmpty)
    }
  }

  private func add() {
    let name = typed.trimmingCharacters(in: .whitespaces)
    guard !name.isEmpty else { return }
    let key = AccountActions.folded(name)
    if !names.contains(where: { AccountActions.folded($0) == key }) { names.append(name) }
    typed = ""
  }
}
