import AppCore
import AppDatabase
import Foundation

/// The actions of the Planning section, the reconciliation and the reminders. Each one asks
/// the rules of the core what to write, turns the drafts into operations with the rate of
/// their day, and hands everything to the store as one `PlanningChange`: one write, one step
/// of ⌘Z. Nothing here counts money by itself.
@MainActor
struct PlanningActions {
  let environment: AppEnvironment
  let store: TransactionsStore
  /// The whole books, hidden accounts and their cards included: a write looks an account or a
  /// card up by id here, so a payment, a debt or a goal on a hidden account is written on it,
  /// not on the main account a covered list would fall back to.
  let snapshot: DataSnapshot?

  init(_ deps: AppDependencies) {
    environment = deps.environment
    store = deps.store
    snapshot = deps.compute.wholeSnapshot
  }

  var tree: CategoryTree? { snapshot?.ledger.tree }
  var rubPerUnit: [CurrencyCode: Decimal] { snapshot?.context.rubPerUnit ?? [:] }

  /// A draft of the core made into an operation: the rate of its day from the cache (the
  /// pipeline refines a provisional one later), the rubles of every part, and the link to
  /// what made it.
  func operation(_ draft: TransactionDraft, link: OperationLink?) throws -> TransactionEntry {
    var draft = draft
    environment.applyRate(to: &draft)
    let convert = environment.rublesConverter(for: draft)
    var entry = try draft.materialize(rublesConverter: convert)
    entry.transaction.externalId = link?.externalId
    return entry
  }

  /// One write of planning, and the names the entry line learns from it. Debts go through
  /// here too (`DebtActions`).
  @discardableResult
  func apply(_ change: PlanningChange) -> Bool {
    guard store.apply(change) else { return false }
    // New goals, debts and categories are names the entry line should know at once.
    if !change.upsert.goals.isEmpty || !change.upsert.debts.isEmpty
      || !change.upsert.categories.isEmpty
    {
      environment.refreshVocabulary()
    }
    return true
  }

  /// The goals in the order the owner dragged them to: one write, one step of ⌘Z.
  @discardableResult
  func reorderGoals(_ ids: [UUID]) -> Bool {
    guard let change = try? environment.scenarios?.reorderingGoals(ids) else { return false }
    return apply(change)
  }

  /// A name as the forms save it: a space typed at either end is not part of it — the entry
  /// line matches names as written, and a goal's subcategory is named after the goal.
  static func trimmed(_ name: String) -> String {
    name.trimmingCharacters(in: .whitespacesAndNewlines)
  }

  /// My own ratings by description (rule 2 of the qualities), read fresh.
  private func qualityHistory() -> ManualQualityHistory {
    ManualQualityHistory(entries: (try? environment.transactions?.entriesRatedByHand()) ?? [])
  }

  // MARK: Scheduled payments

  /// Where a failed action is told about: each place gets the advice it can act on.
  enum FailurePlace: String {
    /// The «Провести» form, which has a field for a rate by hand.
    case form
    /// A row of the reminders sheet, which pays without a form.
    case reminder
    /// The sheet of a debt payment, which has no rate field.
    case debt
  }

  /// Why an action that writes an operation in `currency` on `day` did not: no rate to count
  /// it in rubles, or anything else. A key of the Planning table.
  func failureKey(currency: CurrencyCode, on day: Date, at place: FailurePlace = .form) -> String {
    guard !environment.knowsRate(currency, on: day) else { return "form.notSaved" }
    return place == .form ? "form.rateMissing" : "form.rateMissing.\(place.rawValue)"
  }

  /// «Mark as paid» without a form: on the payment's account (the main one when it has none
  /// or it is archived), with «Списано со счёта» prefilled when that account does not hold the
  /// payment's currency — the form's `markAsPaid(…account:charged:…)` with nothing typed.
  /// `rate` is one typed by hand, for a currency the cache has no rate for.
  @discardableResult
  func markAsPaid(
    _ payment: ScheduledPayment, due: DateOnly, amount: AmountE4, on day: Date,
    paymentMethodId: UUID?, updatePrice: Bool, rate: Decimal? = nil
  ) -> Bool {
    markAsPaid(
      payment, due: due, amount: amount, on: day, account: paymentMethodId, charged: nil,
      updatePrice: updatePrice, rate: rate)
  }

  /// The moment «Провести» dates a payment of `due` with: an overdue one on its due day, at
  /// noon — it was debited then, and the month it belongs to must be right (review of the
  /// app, 19.09); one due today or ahead is dated now, as the entry line dates today's
  /// operations. Noon of today is hours ahead of the clock in the morning, and a
  /// reconciliation opened then counts nothing dated after its moment.
  static func paidAt(
    due: DateOnly, today: DateOnly, calendar: CalendarContext, now: Date = Date()
  ) -> Date {
    guard due < today else { return now }
    return calendar.startOfDay(due).addingTimeInterval(12 * 3600)
  }

  @discardableResult
  func skip(_ payment: ScheduledPayment, due: DateOnly) -> Bool {
    var rows = PlanningRows.empty
    rows.scheduled = [ScheduledRules.skip(payment, due: due)]
    return apply(
      PlanningChange(upsert: rows, rewritten: matchedOperations(of: payment, before: due)))
  }

  /// «Уже списано до сверки»: the bank took the money of `due` before a count, so the count
  /// holds it gone and the due closes without an operation — `next_date` moves past it as
  /// «Пропустить» moves it, the ordinary operations that paid the dates before it keyed to
  /// them. One write, one step of ⌘Z.
  @discardableResult
  func settle(payment: ScheduledPayment, due: DateOnly) -> Bool {
    var rows = PlanningRows.empty
    rows.scheduled = [ScheduledRules.settledByCount(payment, due: due)]
    let pairs = [LogPair("kind", .token("scheduled")), LogPair("payment", .id(payment.id))]
    guard
      apply(
        PlanningChange(upsert: rows, rewritten: matchedOperations(of: payment, before: due)))
    else {
      AppLog.error("planning.due.notSettled", .db, "a due date was not closed", pairs)
      return false
    }
    AppLog.info("planning.due.settled", .db, "a due date was closed as taken before a count", pairs)
    return true
  }

  /// The event a due date of `payment` belongs to (`ScheduledRules.event(of:due:events:)`):
  /// the operation that pays it carries the event.
  func event(of payment: ScheduledPayment, due: DateOnly) -> UUID? {
    ScheduledRules.event(of: payment, due: due, events: snapshot?.dataset.events ?? [])
  }

  /// What «Провести» of a due date pays.
  enum DuePayer {
    /// A scheduled payment, for `amount` in its currency.
    case scheduled(ScheduledPayment, amount: AmountE4)
    /// The monthly payment of a debt.
    case debt(Debt)
  }

  /// Which question «Провести» of `due` asks before it writes at `moment`, saved at
  /// `savedAt`: «Деньги за «X» ушли до сверки …?» when the moment falls before a later count
  /// of the balance it moves — for a scheduled payment the balances its operation moves, for a
  /// debt the one of its last payment (`DueKeys`) —, else «Это было до сверки в 14:05?» about
  /// the counts of its own day, the answers remembered for them applied.
  func countQuestion(
    paying payer: DuePayer, due: DateOnly, on moment: Date, savedAt: Date = Date()
  ) -> DueCountAsk {
    guard let snapshot else { return .none }
    let mainId = snapshot.dataset.paymentMethods.first { $0.isDefault && !$0.archived }?.id
    let keys: [BalanceKey]
    switch payer {
    case .scheduled(let payment, let amount):
      guard
        let entry = try? markAsPaidEntry(
          payment, due: due, amount: amount, on: moment, account: payment.paymentMethodId,
          charged: nil, updatePrice: false, rate: nil
        ).entry
      else { return .none }
      keys = AccountReconciliation.movedKeys(of: entry, mainId: mainId, tree: snapshot.ledger.tree)
    case .debt(let debt):
      keys =
        DueKeys.key(
          of: debt, ledger: snapshot.ledger, journal: snapshot.dataset.planning.debtEntries,
          mainId: mainId
        ).map { [$0] } ?? []
    }
    return AccountReconciliation.dueQuestion(
      due: due, occurredAt: moment, savedAt: savedAt, keys: keys,
      balances: snapshot.planning.accounts.balances, calendar: environment.calendar,
      remembered: environment.rememberedCountAnswers())
  }

  /// The ordinary operations that pay the due dates of `payment` from its `next_date` up to
  /// `due` by matching them — whole before `due`, in parts through `due` itself —, each keyed
  /// to its due date — as «Привязать» would — in the write that moves the payment past `due`
  /// (`ScheduledMatches.toKey`). Once `next_date` is past them nothing matches them any more:
  /// unkeyed, what they paid would drop out of the month's funding, «проведено».
  func matchedOperations(
    of payment: ScheduledPayment, before due: DateOnly
  )
    -> [TransactionEntry]
  {
    guard let snapshot, let next = payment.nextDate else { return [] }
    return snapshot.planning.matches.toKey(payment.id, from: next, through: due)
      .compactMap { paid in
        guard let entry = snapshot.ledger.entry(paid.operation) else { return nil }
        let isPart =
          snapshot.planning.matches.partDues(of: payment.id)[paid.due]?.operations
          .contains(paid.operation) == true
        return ScheduledMatching.bind(
          entry, to: payment, due: paid.due, eventId: event(of: payment, due: paid.due),
          asPart: isPart
        ).operation
      }
  }

  /// «Привязать»: the ordinary operation that pays `due` of `payment` by matching it is keyed
  /// to that due date for good (`sched:<payment>:<due>`), as «Провести» would have written it;
  /// the payment moves past the due date when it was its next one (`ScheduledMatching.bind`);
  /// a due that belongs to an event puts the event on the parts that carry none. One write,
  /// one step of ⌘Z.
  @discardableResult
  func bind(_ operationId: UUID, to payment: ScheduledPayment, due: DateOnly) -> Bool {
    guard let snapshot, let entry = snapshot.ledger.entry(operationId) else { return false }
    let bound = ScheduledMatching.bind(
      entry, to: payment, due: due, matches: snapshot.planning.matches,
      eventId: event(of: payment, due: due))
    var rows = PlanningRows.empty
    if bound.payment != payment { rows.scheduled = [bound.payment] }
    return apply(PlanningChange(upsert: rows, rewritten: [bound.operation]))
  }

  /// «Это другое»: the operation does not pay `due` of `payment`; the due date waits for its
  /// payment again. Kept in the settings of planning, the ones more than 400 days old let go,
  /// and — unlike a reminder put off — one step of ⌘Z: it changes what the plan counts.
  @discardableResult
  func reject(_ operationId: UUID, for payment: ScheduledPayment, due: DateOnly) -> Bool {
    // What is stored now, not the snapshot: two in a row must both stay.
    let key = PlanningSettings.scheduledMatchRejectionsKey
    let text = (try? environment.settings?.string(key)) ?? nil
    let stored = Set((text ?? "").split(whereSeparator: \.isNewline).map(String.init))
    let kept = ScheduledMatching.rejections(
      adding: ScheduledMatching.rejectionKey(operation: operationId, payment: payment.id, due: due),
      to: stored, today: environment.today)
    return apply(PlanningChange(settings: [key: kept.sorted().joined(separator: "\n")]))
  }

  /// «К другому сроку»: the part `operationId` pays `due` of the payment instead of the earliest
  /// open one. One write of the planning setting, so one step of ⌘Z.
  @discardableResult
  func moveToDue(_ operationId: UUID, for payment: ScheduledPayment, due: DateOnly) -> Bool {
    let key = PlanningSettings.scheduledMatchRejectionsKey
    let text = (try? environment.settings?.string(key)) ?? nil
    let stored = Set((text ?? "").split(whereSeparator: \.isNewline).map(String.init))
    let moved = ScheduledMatching.partMoves(
      adding: operationId, payment: payment.id, due: due, to: stored, today: environment.today)
    return apply(PlanningChange(settings: [key: moved.sorted().joined(separator: "\n")]))
  }

  /// Save whether the owner chose to close or leave a due date whose parts are within 10 % of
  /// its price. It shares the existing planning setting and the same 400-day retention.
  @discardableResult
  func answerRemainder(
    _ answer: ScheduledPartAnswer, for payment: ScheduledPayment, due: DateOnly
  ) -> Bool {
    let key = PlanningSettings.scheduledMatchRejectionsKey
    let text = (try? environment.settings?.string(key)) ?? nil
    let stored = Set((text ?? "").split(whereSeparator: \.isNewline).map(String.init))
    let answered = ScheduledMatching.partAnswers(
      adding: answer, payment: payment.id, due: due, to: stored, today: environment.today)
    return apply(PlanningChange(settings: [key: answered.sorted().joined(separator: "\n")]))
  }

  /// A new or edited payment. One whose price changed today gets rows of its price history,
  /// so the history shows when it changed and the past keeps its price
  /// (`SubscriptionMath.priceEdit`).
  @discardableResult
  func save(_ payment: ScheduledPayment, previous: ScheduledPayment?) -> Bool {
    var rows = PlanningRows.empty
    var payment = payment
    payment.name = Self.trimmed(payment.name)
    if payment.nextDate == nil {
      payment.nextDate = Recurrence.firstOnOrAfter(
        environment.today, rule: RecurrenceRule(payment: payment))
    }
    rows.scheduled = [payment]
    var removed = PlanningRowIDs.empty
    if let previous {
      // The earliest day still priced: the last charge, or a due that is overdue.
      let lastCharge = snapshot?.planning.scheduled.first { $0.payment.id == payment.id }?
        .lastCharge?.due
      let since = [lastCharge, previous.nextDate].compactMap { $0 }.min()
      let edit = SubscriptionMath.priceEdit(
        previous: previous, updated: payment, prices: prices(of: payment),
        today: environment.today, since: since, charged: lastCharge)
      rows.prices = edit.rows
      removed.prices = edit.removed
    }
    return apply(PlanningChange(upsert: rows, delete: removed))
  }

  /// The price history of a payment as the database has it now: the screen may not have
  /// caught up with the last edit.
  private func prices(of payment: ScheduledPayment) -> [SubscriptionPrice] {
    let stored = try? environment.planning?.book().prices
    return (stored ?? snapshot?.dataset.planning.prices ?? []).filter { $0.paymentId == payment.id }
  }

  @discardableResult
  func delete(_ payment: ScheduledPayment) -> Bool {
    var ids = PlanningRowIDs.empty
    ids.scheduled = [payment.id]
    return apply(PlanningChange(delete: ids))
  }

  // MARK: Events

  /// Why an event cannot be saved: a key of the Planning table under `events.issue.`.
  enum EventIssue: String {
    case emptyName
  }

  static func issue(of event: Event, among events: [Event]) -> EventIssue? {
    event.name.isEmpty ? .emptyName : nil
  }

  /// A new or edited event with its budget, one write and one step of ⌘Z. A name another event
  /// has, live or archived, never stops the write or brings the old event back: the form
  /// advises and the owner chooses.
  @discardableResult
  func save(_ event: Event) -> Bool {
    var event = event
    event.name = Self.trimmed(event.name)
    guard Self.issue(of: event, among: []) == nil else { return false }
    var rows = PlanningRows.empty
    rows.events = [event]
    guard apply(PlanningChange(upsert: rows)) else { return false }
    environment.refreshVocabulary()
    return true
  }

  // MARK: Goals

  /// A goal gets its subcategory under Goals when it has none yet («у каждой цели своя
  /// подкатегория, она создаётся автоматически»); the category and the goal land together.
  private func withSubcategory(_ goal: Goal, rows: inout PlanningRows) -> Goal {
    // Once, never twice: a goal that has one keeps it even while the data on screen has not
    // caught up with the write that made it.
    // The goal as the database has it now: a second click before the screen caught up must
    // not make a second subcategory.
    var goal = goal
    if goal.subcategoryId == nil {
      goal.subcategoryId =
        (try? environment.references?.goals(includeArchived: true))?
        .first { $0.id == goal.id }?.subcategoryId
    }
    guard goal.subcategoryId == nil, let tree,
      let made = SystemSubcategories.goalSubcategory(for: goal, tree: tree)
    else {
      return goal
    }
    goal.subcategoryId = made.id
    rows.categories.append(made)
    return goal
  }

  /// The goal's own subcategory is named after it, so the name loses its spaces first. A name
  /// another goal has, live or archived, never stops the write: the form only advises, and the
  /// new goal gets a subcategory of its own, so it starts from zero.
  @discardableResult
  func save(_ goal: Goal) -> Bool {
    var goal = goal
    goal.name = Self.trimmed(goal.name)
    var rows = PlanningRows.empty
    rows.goals = [withSubcategory(goal, rows: &rows)]
    return apply(PlanningChange(upsert: rows))
  }

  @discardableResult
  func archive(_ goal: Goal) -> Bool {
    var goal = goal
    goal.archived = true
    var rows = PlanningRows.empty
    rows.goals = [goal]
    return apply(PlanningChange(upsert: rows))
  }

  /// «Contribute» — a good expense in the goal's subcategory; «Withdraw» — a refund in it,
  /// which lowers the progress.
  @discardableResult
  func move(
    _ goal: Goal, amount: AmountE4, on day: Date, paymentMethodId: UUID?, withdraw: Bool
  ) -> Bool {
    var rows = PlanningRows.empty
    let goal = withSubcategory(goal, rows: &rows)
    if !rows.categories.isEmpty { rows.goals = [goal] }
    guard let subcategoryId = goal.subcategoryId else { return false }
    let draft =
      withdraw
      ? GoalRules.withdrawalDraft(
        goal: goal, subcategoryId: subcategoryId, amount: amount, occurredAt: day,
        paymentMethodId: paymentMethodId)
      : GoalRules.contributionDraft(
        goal: goal, subcategoryId: subcategoryId, amount: amount, occurredAt: day,
        paymentMethodId: paymentMethodId)
    guard let entry = try? operation(draft, link: nil) else { return false }
    return apply(PlanningChange(created: [entry], upsert: rows))
  }

  // MARK: Expected income

  @discardableResult
  func save(_ income: ExpectedIncome) -> Bool {
    save([income])
  }

  /// Incomes written in one change — the terms of one form — and so one step of ⌘Z.
  @discardableResult
  func save(_ incomes: [ExpectedIncome]) -> Bool {
    var rows = PlanningRows.empty
    rows.expected = incomes.map { income in
      var income = income
      income.name = Self.trimmed(income.name)
      return income
    }
    return apply(PlanningChange(upsert: rows))
  }

  @discardableResult
  func close(_ income: ExpectedIncome) -> Bool {
    archive(income)
  }

  /// «Закрыть» of «не пришёл?» for one due of a recurring income: only that due is skipped,
  /// the recurrence and every other due stay. `due` is the day the recurrence puts it on.
  /// One step of ⌘Z. A one-off or closed income has no due of its own to skip.
  @discardableResult
  func skip(_ income: ExpectedIncome, due: DateOnly) -> Bool {
    guard let mark = ExpectedIncomeRules.skipped(income, due: due) else { return false }
    return answer(mark)
  }

  /// «Перенести» of «не пришёл?» for one due of a recurring income: only that due is expected
  /// on `day`. One step of ⌘Z.
  @discardableResult
  func move(_ income: ExpectedIncome, due: DateOnly, to day: DateOnly) -> Bool {
    guard let mark = ExpectedIncomeRules.moved(income, due: due, to: day) else { return false }
    return answer(mark)
  }

  /// Writes the answer for a due over the one the books hold for it, under that row's id: a row
  /// another build wrote with an id of its own is rewritten, never met by a second row of the
  /// same due.
  private func answer(_ mark: ExpectedIncomeDue) -> Bool {
    var mark = mark
    if let held = snapshot?.dataset.planning.expectedDues.first(where: {
      $0.expectedIncomeId == mark.expectedIncomeId && $0.due == mark.due
    }) {
      mark.id = held.id
    }
    var rows = PlanningRows.empty
    rows.expectedDues = [mark]
    return apply(PlanningChange(upsert: rows))
  }

  /// The existing `closed` flag is the archive state: all expectations may be archived,
  /// regardless of whether they have been fulfilled. Links and operations are kept.
  @discardableResult
  func archive(_ income: ExpectedIncome) -> Bool {
    let stored = (try? environment.planning?.expected())?.first { $0.id == income.id }
    var income = stored ?? income
    income.closed = true
    return save(income)
  }

  /// «Вернуть» from the archive: the income open again, as the database holds it now — not as
  /// the screen last saw it. One step of ⌘Z, as closing was.
  @discardableResult
  func reopen(_ income: ExpectedIncome) -> Bool {
    let stored = (try? environment.planning?.expected())?.first { $0.id == income.id }
    var income = stored ?? income
    guard income.closed else { return false }
    income.closed = false
    return save(income)
  }

  /// «Удалить…»: the income goes, and its links to the income received with it; the operations
  /// stay as they were. One write, one step of ⌘Z, which brings the links back too.
  @discardableResult
  func delete(_ income: ExpectedIncome) -> Bool {
    var ids = PlanningRowIDs.empty
    ids.expected = [income.id]
    return apply(PlanningChange(delete: ids))
  }

  @discardableResult
  func link(income transactionId: UUID, to expectation: ExpectedIncome) -> Bool {
    var rows = PlanningRows.empty
    rows.expectedLinks = [
      ExpectedIncomeLink(expectedIncomeId: expectation.id, transactionId: transactionId)
    ]
    return apply(PlanningChange(upsert: rows))
  }

  // MARK: Reminders

  /// Puts a reminder off until it changes: its id carries its date or price. Not undone by
  /// ⌘Z: the reminder is not a record of the books.
  @discardableResult
  func dismiss(_ reminder: Reminder) -> Bool {
    // What is stored now, not the snapshot: two × in a row must both stay.
    let text = (try? environment.settings?.string(PlanningSettings.dismissedRemindersKey)) ?? nil
    let stored = Set((text ?? "").split(whereSeparator: \.isNewline).map(String.init))
    // Forgotten are only the ids that no longer remind of anything (ReminderRules.dismissed).
    let active = snapshot.map { snapshot in
      Set(
        ReminderRules.all(
          book: snapshot.planning.book, debts: snapshot.ledger.dataset.debts,
          ledger: snapshot.ledger, today: environment.today
        ).map(\.id))
    }
    let kept = ReminderRules.dismissed(adding: reminder.id, to: stored, active: active)
    // A preference of the reminders, not a change of the books: written as a setting, with
    // no step of ⌘Z — one would take the ⌘Z the owner meant for the operation he had just
    // written and bring the reminder back instead. The observation of the database carries
    // it to the pipeline, as it does every setting.
    guard let settings = environment.settings else { return false }
    do {
      try settings.set(
        PlanningSettings.dismissedRemindersKey, to: kept.sorted().joined(separator: "\n"))
    } catch {
      AppLog.error(
        "reminder.dismissFailed", .db, "a reminder was not put off",
        [LogPair("error", .error(error))])
      return false
    }
    environment.scheduleBackup()
    return true
  }
}
