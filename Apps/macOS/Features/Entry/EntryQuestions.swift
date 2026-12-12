import AppCore
import AppDatabase
import Foundation
import SwiftUI

// Reviewing an already saved duplicate keeps dismissal from losing the new record.
struct RepeatQuestion: Identifiable {
  let entry: TransactionEntry
  var id: UUID { entry.id }

  /// The amount, what it was called, and when it was written.
  @MainActor func message(_ environment: AppEnvironment) -> String {
    let written = entry.transaction
    let money = environment.money.exact(written.amountE4, currency: written.currency)
    let note = written.note?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
    return environment.language.format(
      "entry.repeat.recorded", table: "Entry", note.isEmpty ? money : "\(money) · \(note)",
      environment.dates.time(written.createdAt))
  }
}

// A saved future operation can keep its date or become a plan without another entry.
struct AheadQuestion: Identifiable {
  let plan: OperationAhead.Plan
  let day: DateOnly
  /// The operation may become the plan; a far date of a refund or of a saved operation is asked
  /// about only as a possible typo of the year.
  var canPlan = true
  var id: String { "\(plan)-\(day.iso)" }

  @MainActor func title(_ environment: AppEnvironment) -> String {
    // A date far ahead names the distance too: a typo in the year must not pass for a plan.
    if let months = OperationAhead.monthsAhead(of: day, today: environment.today) {
      if months == 12 {
        return environment.language.format(
          "entry.ahead.titleYear", table: "Entry", environment.dates.longDay(day))
      }
      return environment.language.format(
        "entry.ahead.titleFar", table: "Entry", environment.dates.longDay(day), months)
    }
    return environment.language.format(
      "entry.ahead.title", table: "Entry", environment.dates.longDay(day))
  }

  /// A date so far ahead that it may be a typo of the year: «Да, оставить дату» or «Сегодня».
  @MainActor func isFar(_ environment: AppEnvironment) -> Bool {
    OperationAhead.requiresDateConfirmation(on: day, today: environment.today)
  }

  @MainActor func recordKey(_ environment: AppEnvironment) -> String {
    OperationAhead.monthsAhead(of: day, today: environment.today) == 12
      ? "entry.ahead.keepYear" : "entry.dateConfirm.record"
  }

  /// The key of the button that makes the plan.
  var planKey: String {
    plan == .payment ? "entry.ahead.planPayment" : "entry.ahead.planIncome"
  }
}

/// What a new operation does to the money that the owner should know of, and is not asked
/// about: it is written at once, and the line says it under itself (`EntryLineMessage.spendNotes`).
/// Spending that takes a credit card past its limit — the bank may charge a fee — and spending
/// that takes an account below the balance its bank asks to keep — the bank may take back a rate
/// for the month.
struct SpendNotes: Equatable {
  struct OverLimit: Hashable {
    let over: AmountE4
    let currency: CurrencyCode
  }

  /// How far past the card's limit the spending goes, with the currency of the card.
  var overLimit: OverLimit?
  /// The balance the account falls to and the balance to keep.
  var belowMinimum: MinBalanceWarning?

  var isEmpty: Bool { overLimit == nil && belowMinimum == nil }

  /// The notes the draft as it stands has: read before it is written, as the draft starts over
  /// once it is.
  @MainActor
  static func of(_ model: EntryDraftModel, money: EntrySaveQuestions.Money) -> SpendNotes {
    var notes = SpendNotes()
    if let warning = model.creditLimitWarning(cards: money.cards) {
      notes.overLimit = OverLimit(over: warning.over, currency: warning.currency)
    }
    if let known = money.balances {
      notes.belowMinimum = model.minBalanceWarning(accounts: known.accounts, bank: known.bank)
    }
    return notes
  }

  /// The lines on screen, the limit first.
  @MainActor func lines(_ environment: AppEnvironment) -> [String] {
    var lines: [String] = []
    if let overLimit {
      lines.append(
        environment.language.format(
          "entry.overLimit.note", table: "Entry",
          environment.money.exact(overLimit.over, currency: overLimit.currency)))
    }
    if let belowMinimum {
      lines.append(
        environment.language.format(
          "entry.minBalance.note", table: "Entry",
          environment.money.rounded(belowMinimum.afterE4, currency: belowMinimum.currency),
          environment.money.rounded(belowMinimum.minimumE4, currency: belowMinimum.currency)))
    }
    return lines
  }
}

/// «Подождать?»: asked once before a purchase above the owner's share of the free sum is
/// written, with the pause switched on in «Покупки». «Записать» writes it, «Отмена» leaves it.
struct PauseQuestion: Identifiable, Equatable {
  let amountRubE4: AmountE4
  /// The purchase in percent of the free sum; `nil` when there is none to compare with.
  let sharePercent: Decimal?
  var id: String { "\(amountRubE4.raw)" }

  @MainActor func message(_ environment: AppEnvironment) -> String {
    let money = environment.money.rounded(amountRubE4)
    guard let sharePercent else {
      return PurchaseHookText.f("purchase.pause.messageNoShare", environment, money)
    }
    return PurchaseHookText.f(
      "purchase.pause.message", environment, money, NumberText.plain(sharePercent))
  }
}

/// «Сколько проехали с прошлой заправки?»: asked once after the words of a fill-up, to know the
/// mileage. `previous` is the fill-up before, if there is one: the answer is the kilometres since
/// it; without one the answer is the mileage on the dashboard.
struct MileageQuestion: Identifiable, Equatable {
  let previous: FuelFill?
  var id: String { previous?.transactionId.uuidString ?? "first" }
}

/// The questions asked before a new operation is written, in the order they are asked: a date
/// after today, a repeat of the last minutes, a pause before a big purchase, the mileage of a
/// fill-up. The line at the bottom and the form at the side both save through `EntryBar.commit`,
/// which asks this and nothing else, so the two can not drift apart. A card past its limit and
/// an account below the balance its bank asks to keep are not asked about: the operation is
/// written, and `SpendNotes` says it afterwards. A saved operation being edited is asked only
/// the pause (`TransactionEditorModel.save`, which asks this too); the date and the repeat are
/// for a new operation (the models answer `nil` for an edit).
@MainActor
enum EntrySaveQuestions {
  /// Which question it is, for logs and tests.
  enum Kind: String, CaseIterable {
    case ahead, repeated, pause, mileage
  }

  enum Question {
    case ahead(AheadQuestion)
    case repeated(RepeatQuestion)
    case pause(PauseQuestion)
    case mileage(MileageQuestion)

    var kind: Kind {
      switch self {
      case .ahead: .ahead
      case .repeated: .repeated
      case .pause: .pause
      case .mileage: .mileage
      }
    }
  }

  /// What the screens know about the money: the credit cards today and the balances with the
  /// conditions of the banks. Empty while nothing was read: no limit and no minimum is known.
  struct Money {
    var cards: [UUID: CreditCardNow] = [:]
    var balances: (accounts: AccountsSnapshot, bank: BankData)?
    /// The settings of the purchases, the free sum now and the rubles per unit of a currency: what
    /// the pause compares with. The pause is off by default, so nothing is asked without them.
    var purchase = PurchaseSettings()
    var freeRubE4: AmountE4?
    var usualDailyRubE4: AmountE4?
    var rubPerUnit: [CurrencyCode: Decimal] = [:]
    /// The latest fill-up recorded, to count the mileage from.
    var lastFill: FuelFill?

    init(cards: [UUID: CreditCardNow] = [:], balances: (AccountsSnapshot, BankData)? = nil) {
      self.cards = cards
      self.balances = balances.map { (accounts: $0.0, bank: $0.1) }
    }

    init(_ snapshot: DataSnapshot?) {
      self.init(
        cards: snapshot?.planning.creditCards ?? [:],
        balances: snapshot.map { ($0.planning.accounts, $0.dataset.bankData) })
      guard let snapshot else { return }
      purchase = snapshot.dataset.purchaseSettings
      freeRubE4 = snapshot.planning.freeMoney.main
      usualDailyRubE4 = UsualDailySpending(ledger: snapshot.ledger, today: snapshot.today).median
      rubPerUnit = snapshot.planning.rubPerUnit
      // Only when the question can be asked: the fill-ups are read from every operation.
      if purchase.fuelAskMileage {
        lastFill = FuelEconomy.fills(
          entries: snapshot.dataset.entries, calendar: snapshot.ledger.calendar
        ).max { ($0.day, $0.odometerKm) < ($1.day, $1.odometerKm) }
      }
    }
  }

  /// The first question the operation as it stands has to answer, or `nil` when it can be
  /// written.
  static func next(
    for model: EntryDraftModel, environment: AppEnvironment, money: Money, now: Date,
    includeRecordReviews: Bool = true
  ) -> Question? {
    let day = environment.calendar.day(of: model.draft.occurredAt)
    // A date after today asks once whether it is a record or a plan (0290), and every date
    // further than `OperationAhead.farDays` asks, even where no plan is possible, as it may be
    // a typo of the year.
    if includeRecordReviews, let plan = model.planAhead(today: environment.today) {
      return .ahead(AheadQuestion(plan: plan, day: day))
    }
    if includeRecordReviews, !model.aheadAnswered,
      OperationAhead.requiresDateConfirmation(on: day, today: environment.today)
    {
      let plan: OperationAhead.Plan = model.draft.kind == .income ? .income : .payment
      return .ahead(AheadQuestion(plan: plan, day: day, canPlan: false))
    }
    if includeRecordReviews, let same = model.repeatedOperation(now: now) {
      return .repeated(RepeatQuestion(entry: same))
    }
    if model.billPayerId == nil, let pause = model.pauseQuestion(money: money) {
      return .pause(pause)
    }
    if let mileage = model.mileageQuestion(money: money) { return .mileage(mileage) }
    return nil
  }
}

// The saved entry stays intact when the owner dismisses an informational question.
@MainActor
struct RecordedInputReview {
  var entry: TransactionEntry
  var draft: TransactionDraft
  var tree: CategoryTree
  var name: String? = nil

  func planChange(_ question: AheadQuestion, environment: AppEnvironment) -> PlanningChange {
    var rows = PlanningRows.empty
    let name = self.name ?? draft.note?.trimmingCharacters(in: .whitespacesAndNewlines)
    switch question.plan {
    case .payment:
      rows.scheduled = [
        OperationAhead.scheduledPayment(
          from: draft,
          named: name.flatMap { $0.isEmpty ? nil : $0 }
            ?? environment.language("entry.ahead.payment", table: "Entry"),
          calendar: environment.calendar, tree: tree)
      ]
    case .income:
      rows.expected = [
        OperationAhead.expectedIncome(
          from: draft,
          named: name.flatMap { $0.isEmpty ? nil : $0 }
            ?? environment.language("entry.ahead.income", table: "Entry"),
          calendar: environment.calendar)
      ]
    }
    return PlanningChange(upsert: rows, softDeleted: [entry.id])
  }

  func todayChange(environment: AppEnvironment) throws -> PlanningChange {
    let changed = try entryToday(environment: environment)
    var rows = PlanningRows.empty
    let debtIds = Set([entry.transaction.debtId, entry.transaction.creditDebtId].compactMap { $0 })
    for id in debtIds {
      let journal = try environment.references?.debtEntries(debtId: id) ?? []
      rows.debtEntries += journal.filter { $0.transactionId == entry.id }.map { original in
        var line = original
        line.date = environment.calendar.day(of: changed.transaction)
        if line.occurredAt != nil { line.occurredAt = changed.transaction.occurredAt }
        return line
      }
    }
    return PlanningChange(upsert: rows, rewritten: [changed])
  }

  func entryToday(environment: AppEnvironment) throws -> TransactionEntry {
    var changed = TransactionDraft(entry: entry)
    changed.occurredAt = environment.calendar.noon(of: environment.today)
    environment.applyRate(to: &changed)
    let accounts = try environment.references?.paymentMethods(includeArchived: true) ?? []
    if let account = accounts.first(where: { $0.id == changed.paymentMethodId }) {
      let table = (try? environment.rates?.table()) ?? RateTable()
      let leg = AccountRules.legAfterEdit(
        before: entry, after: changed, account: account, rates: FormAccounts.dayRates(table),
        calendar: environment.calendar)
      changed.accountCurrency = leg.currency
      changed.accountAmount = leg.amount
    }
    return try changed.materialize(
      updating: entry, rublesConverter: environment.rublesConverter(for: changed))
  }
}

/// «Дата далеко впереди» over the editor of a saved operation (window, inspector and form
/// alike): «Записать всё равно» calls `answered`, which saves again; «Сегодня» (where the
/// editor offers it) moves the date to today; «Отмена» leaves the edit as typed. A limit or a
/// minimum balance is not asked about: the edit is saved and the line says so (0685).
private struct EditSaveQuestionDialog: ViewModifier {
  @Dependency(\.environment) private var environment
  @Binding var question: EntrySaveQuestions.Question?
  let answered: () -> Void
  let today: (() -> Void)?

  private var ahead: AheadQuestion? {
    if case .ahead(let ahead) = question { return ahead }
    return nil
  }

  func body(content: Content) -> some View {
    content.confirmationDialog(
      ahead?.title(environment) ?? "",
      isPresented: Binding(
        get: { ahead != nil }, set: { if !$0 && ahead != nil { question = nil } }),
      titleVisibility: .visible
    ) {
      Button(environment.language("entry.dateConfirm.record", table: "Entry")) { answered() }
      if let today {
        Button(environment.language("entry.ahead.today", table: "Entry")) { today() }
      }
      Button(environment.language("action.cancel"), role: .cancel) {}
    } message: {
      Text(verbatim: environment.language("entry.dateConfirm.message", table: "Entry"))
    }
  }
}

extension View {
  func editSaveQuestions(
    _ question: Binding<EntrySaveQuestions.Question?>, today: (() -> Void)? = nil,
    answered: @escaping () -> Void
  ) -> some View {
    modifier(EditSaveQuestionDialog(question: question, answered: answered, today: today))
  }
}

/// «Сверх платежа X — уменьшить срок, платёж или это платёж вперёд?»: asked before a payment of a
/// loan above what its due asks for is written (`DebtPrepayment`). The answer given for the debt
/// the last time comes first, «Это платёж вперёд» too.
struct PrepayQuestion: Identifiable, Equatable {
  let excess: AmountE4
  let currency: CurrencyCode
  let suggested: PrepayChoice
  var id: String { "\(excess.raw)-\(suggested.rawValue)" }

  @MainActor func title(_ environment: AppEnvironment) -> String {
    environment.language.format(
      "entry.prepay.title", table: "Entry", environment.money.exact(excess, currency: currency))
  }

  /// The three answers, the suggested one first.
  var choices: [PrepayChoice] {
    [suggested] + PrepayChoice.allCases.filter { $0 != suggested }
  }

  static func key(of choice: PrepayChoice) -> String {
    switch choice {
    case .term: "entry.prepay.term"
    case .payment: "entry.prepay.payment"
    case .forward: "entry.prepay.forward"
    }
  }
}

/// A refund of a thing bought in instalments, waiting for `InstalmentReturnSheet` to write it.
struct InstalmentReturnRequest: Identifiable {
  let refund: TransactionEntry
  let debt: Debt
  var id: UUID { refund.id }
}

/// What the line says under itself once an operation is written: an offer to allocate an income
/// in «Заработок» (`Allocation.offers`), or — after «смз» with self-employment off and never
/// offered — the one offer to count its tax.
enum EntryAfterSaving {
  @MainActor static func notice(
    for entry: TransactionEntry, saidSelfEmployed: Bool, tree: CategoryTree,
    selfEmployment: SelfEmploymentSettings, allocation: AllocationSettings,
    money: MoneyFormatter
  ) -> EntryLineMessage? {
    guard entry.transaction.kind == .income else { return nil }
    if saidSelfEmployed, !selfEmployment.enabled, !selfEmployment.offered {
      return .offerSelfEmployment
    }
    guard Allocation.offers(entry: entry, tree: tree, settings: allocation) else { return nil }
    return .allocate(
      entry.id, money.rounded(entry.transaction.amountE4, currency: entry.transaction.currency))
  }
}

/// An unnamed return is already in the book as a refund. Its answer changes that record;
/// dismissing the question leaves the safe default and never prevents saving (0560, 0699).
struct ReturnQuestion: Identifiable {
  let entry: TransactionEntry
  var id: UUID { entry.id }

  static func afterSaving(_ entry: TransactionEntry, unclearReturn: Bool) -> ReturnQuestion? {
    guard unclearReturn, entry.transaction.kind == .refund else { return nil }
    return ReturnQuestion(entry: entry)
  }
}

private struct ReturnQuestionSheet: View {
  @Dependency(\.environment) private var environment
  @Environment(\.dismiss) private var dismiss
  let question: ReturnQuestion
  let fromPerson: (TransactionEntry) -> Void

  var body: some View {
    VStack(alignment: .leading, spacing: 16) {
      Text(verbatim: environment.language("entry.return.question", table: "Entry"))
        .appFont(.headline)
      if let note = question.entry.transaction.note, !note.isEmpty {
        Text(verbatim: note).appFont(.body)
      }
      Button(environment.language("entry.return.purchase", table: "Entry")) { dismiss() }
        .accessibilityIdentifier("entry.return.purchase")
      Button(environment.language("entry.return.person", table: "Entry")) {
        fromPerson(question.entry)
        dismiss()
      }
      .accessibilityIdentifier("entry.return.person")
    }
    .padding(24)
    .accessibilityIdentifier("entry.return.question")
  }
}

extension View {
  func returnQuestion(
    _ question: Binding<ReturnQuestion?>, onDismiss: @escaping () -> Void,
    fromPerson: @escaping (TransactionEntry) -> Void
  ) -> some View {
    sheet(item: question, onDismiss: onDismiss) { question in
      ReturnQuestionSheet(question: question, fromPerson: fromPerson)
    }
  }
}
