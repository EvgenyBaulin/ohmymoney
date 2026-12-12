import AppCore
import SwiftUI

// The blocks of the Planning section below the payments. Content, never glass; states in
// words and symbols, never colour alone.

/// One-off and recurring income I expect: received of all, parts, what is left and when. An
/// income that came in whole offers «Закрыть полностью»; a closed one waits in «Архив» below the
/// list, collapsed, with «Вернуть»; «Удалить…» asks first. Each is one step of ⌘Z. Below them,
/// grey and read only, the interest deposits are expected to pay (`DepositPayoutRows`).
struct ExpectedIncomeBlock: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.compute) private var compute
  @Environment(\.dependencies) private var dependencies
  @Environment(\.appTheme) private var theme
  @Environment(\.planningCardHosted) private var hosted
  @Binding var sheet: PlanningSheet?
  var macCompact = false
  /// How many of the nearest incomes show before «Показать все».
  var length: PlanningListLength = .all
  /// The income «Удалить…» asks about.
  @State private var deleting: ExpectedIncome?
  @State private var showsArchive = false
  @State private var showsAll = false
  /// The missed due of a recurring income being moved, and the day chosen so far.
  @State private var movingDue: MovingDue?
  @State private var movedDay = Date()

  /// «Перенести этот срок…»: the due of a recurring income the owner moves to another day.
  struct MovingDue: Identifiable {
    var income: ExpectedIncome
    /// The day the recurrence puts the due on.
    var due: DateOnly
    var id: String { "\(income.id.uuidString):\(due.iso)" }
  }

  var body: some View {
    ComputedBlock(
      title: hosted ? nil : t("expected.title"), state: compute.states.data,
      style: hosted ? .plain : .card, fillsHeight: !hosted,
      retry: { compute.retry(ComputeStep.data) }
    ) { snapshot in
      VStack(alignment: .leading, spacing: 8) {
        // The block hands over the whole snapshot; what is covered is the presented one's.
        let presented = compute.snapshot ?? snapshot
        let hidden = HiddenPlans(snapshot: presented)
        let statuses = Self.listed(snapshot.planning.expected, hiding: hidden)
        let shown = PlanningShortListView.shown(
          statuses, length: length, expanded: showsAll,
          date: { Self.nextDue(of: $0) })
        let payouts = Self.payouts(snapshot.planning.deposits, hiding: presented.hiding)
        let deposits = DepositPayoutRows.shown(payouts, today: environment.today)
        if statuses.count != snapshot.planning.expected.count
          || payouts.count != snapshot.planning.deposits.count
        {
          PartHiddenNote()
        }
        if statuses.isEmpty, deposits.isEmpty {
          if hosted {
            PlanningEmptyHint(block: .expectedIncome) { sheet = .expected(nil) }
          } else {
            Text(verbatim: t("expected.none")).secondaryInk()
          }
        }
        ForEach(shown.items) { status in
          VStack(alignment: .leading, spacing: 2) {
            HStack(
              alignment: .firstTextBaseline,
              spacing: macCompact ? PlanningPhoneMetrics.statusIconGap : nil
            ) {
              if macCompact {
                let due = Self.nextDue(of: status)
                let date =
                  due.map {
                    $0.year == environment.today.year
                      ? environment.dates.dayAndMonth($0) : environment.dates.longDay($0)
                  } ?? ""
                Text(verbatim: status.income.name + (date.isEmpty ? "" : " · " + date))
                  .lineLimit(1)
                if status.isOverdue {
                  Image(systemName: "exclamationmark.triangle.fill")
                    .foregroundStyle(theme.statusNegative)
                    .accessibilityLabel(Text(verbatim: t("planning.overdue")))
                }
              } else {
                Text(verbatim: status.income.name).lineLimit(1)
                if let kind = status.income.payoutKind {
                  Text(verbatim: DepositText.payoutTag(kind, environment))
                    .appFont(.caption)
                    .secondaryInk()
                    .accessibilityIdentifier("expected.payoutTag")
                }
                if status.isOverdue {
                  Image(systemName: "exclamationmark.circle")
                    .accessibilityLabel(Text(verbatim: t("planning.overdue")))
                }
              }
              Spacer(minLength: 6)
              // A regular income shows this month's term, not everything since it began.
              let term = shownTerm(status)
              if macCompact {
                Text(
                  verbatim: environment.money.rounded(
                    term.remaining, currency: status.currency)
                )
                .monospacedDigit()
              } else {
                Text(
                  verbatim: String(
                    format: t("planning.spentOf"), locale: environment.language.locale,
                    environment.money.rounded(term.received, currency: status.currency),
                    environment.money.rounded(term.total, currency: status.currency))
                )
                .monospacedDigit()
              }
            }
            if !macCompact {
              Text(verbatim: detail(status))
                .appFont(.caption)
                .secondaryInk()
              HStack(spacing: 8) {
                Button(t("expected.link")) { sheet = .linkIncome(status) }
                Button(t("expected.edit")) { sheet = .expected(status.income) }
                Button(t("expected.archiveAction")) { archiveIncome(status.income) }
                  .accessibilityIdentifier("expected.archiveAction")
                if ExpectedIncomeRules.offersClosing(status) {
                  Button(t("expected.closeFully")) { close(status.income) }
                    .help(t("expected.closeFully.help"))
                    .accessibilityIdentifier("expected.closeFully")
                }
                // A recurring income whose due passed without the money: that due alone is
                // closed or moved; «Изменить» edits the recurrence itself.
                if let missed = ExpectedIncomeRules.missedDue(
                  of: status, today: environment.today)
                {
                  Button(t("expected.due.skip")) { skip(status.income, due: missed.scheduled) }
                    .accessibilityIdentifier("expected.due.skip")
                  Button(t("expected.due.move")) {
                    startMoving(status.income, due: missed.scheduled)
                  }
                  .accessibilityIdentifier("expected.due.move")
                }
              }
              .buttonStyle(.link)
              .appFont(.caption)
            }
          }
          .contextMenu {
            Button(t("expected.edit")) { sheet = .expected(status.income) }
            Button(t("expected.link")) { sheet = .linkIncome(status) }
            Button(t("expected.archiveAction")) { archiveIncome(status.income) }
            if ExpectedIncomeRules.offersClosing(status) {
              Button(t("expected.closeFully")) { close(status.income) }
            }
            if let missed = ExpectedIncomeRules.missedDue(of: status, today: environment.today) {
              Button(t("expected.due.skip")) { skip(status.income, due: missed.scheduled) }
              Button(t("expected.due.move")) { startMoving(status.income, due: missed.scheduled) }
            }
            Divider()
            Button(t("expected.delete")) { deleting = status.income }
              .requiresWritableBook()
          }
        }
        PlanningShowAllButton(
          block: .expectedIncome, total: statuses.count, hidden: shown.hidden,
          expanded: $showsAll)
        DepositPayoutRows(payouts: payouts, accounts: presented.dataset.paymentMethods)
        if !macCompact && !(hosted && statuses.isEmpty && deposits.isEmpty) {
          Button(t("expected.add")) { sheet = .expected(nil) }
            .requiresWritableBook()
            .buttonStyle(.bordered)
            .controlSize(.small)
        }
        archive(
          Self.archived(snapshot.dataset.planning.expected).filter {
            !hidden.hides(expected: $0.id)
          })
      }
    }
    .confirmationDialog(
      environment.format("expected.deleteTitle", table: "Planning", deleting?.name ?? ""),
      isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }),
      titleVisibility: .visible
    ) {
      Button(environment.language("action.delete"), role: .destructive) {
        if let deleting, let dependencies { PlanningActions(dependencies).delete(deleting) }
        deleting = nil
      }
      Button(environment.language("action.cancel"), role: .cancel) { deleting = nil }
    } message: {
      Text(verbatim: t("expected.deleteMessage"))
    }
    .sheet(item: $movingDue) { moving in moveSheet(moving) }
  }

  /// The incomes the block lists: covered, not those that come to a hidden account.
  static func listed(
    _ statuses: [ExpectedIncomeStatus], hiding: HiddenPlans
  ) -> [ExpectedIncomeStatus] {
    statuses.filter { !hiding.hides(expected: $0.id) }
  }

  /// The interest the deposits are to pay, without that of a hidden deposit: its line names it.
  static func payouts(_ payouts: [DepositPayout], hiding: HiddenAccounts) -> [DepositPayout] {
    payouts.filter { !hiding.isHidden($0.accountId) }
  }

  /// The day an income is nearest by: the first of its dues with money still to come, else its
  /// latest due, else the day it was set for; nothing for an income with no day at all.
  static func nextDue(of status: ExpectedIncomeStatus) -> DateOnly? {
    status.occurrences.first { !$0.isFulfilled }?.due ?? status.current?.due
      ?? status.income.dueDate
  }

  /// The closed incomes, the archive of the block, in the order of the book.
  static func archived(_ incomes: [ExpectedIncome]) -> [ExpectedIncome] {
    incomes.filter(\.closed)
  }

  /// «Архив»: the closed incomes, collapsed until opened, each with «Вернуть» — open again, one
  /// step of ⌘Z — and «Удалить…» in its menu.
  @ViewBuilder
  private func archive(_ closed: [ExpectedIncome]) -> some View {
    if !closed.isEmpty {
      DisclosureGroup(isExpanded: $showsArchive) {
        ForEach(closed) { income in
          HStack(spacing: 6) {
            Image(systemName: "archivebox")
              .secondaryInk()
              .accessibilityLabel(Text(verbatim: t("expected.closed")))
            Text(verbatim: income.name)
              .secondaryInk()
              .lineLimit(1)
            Spacer(minLength: 6)
            Text(verbatim: environment.money.rounded(income.totalE4, currency: income.currency))
              .monospacedDigit()
              .secondaryInk()
            Button(t("expected.restore")) {
              if let dependencies { PlanningActions(dependencies).reopen(income) }
            }
            .buttonStyle(.bordered)
            .controlSize(.small)
          }
          .contextMenu {
            Button(t("expected.restore")) {
              if let dependencies { PlanningActions(dependencies).reopen(income) }
            }
            Divider()
            Button(t("expected.delete")) { deleting = income }
              .requiresWritableBook()
          }
        }
      } label: {
        Text(
          verbatim: environment.format("expected.archive", table: "Planning", counts: closed.count))
      }
      .appFont(.callout)
      .accessibilityIdentifier("expected.archive")
    }
  }

  private func close(_ income: ExpectedIncome) {
    guard let dependencies else { return }
    PlanningActions(dependencies).close(income)
  }

  /// «Закрыть только этот срок»: one step of ⌘Z.
  private func skip(_ income: ExpectedIncome, due: DateOnly) {
    guard let dependencies else { return }
    PlanningActions(dependencies).skip(income, due: due)
  }

  private func startMoving(_ income: ExpectedIncome, due: DateOnly) {
    movedDay = environment.calendar.noon(of: environment.today)
    movingDue = MovingDue(income: income, due: due)
  }

  /// The day a missed due is moved to: one step of ⌘Z on «Сохранить».
  private func moveSheet(_ moving: MovingDue) -> some View {
    VStack(spacing: 16) {
      Text(verbatim: t("expected.due.move")).appFont(.headline)
      DatePicker("", selection: $movedDay, displayedComponents: .date)
        .datePickerStyle(.graphical)
        .labelsHidden()
      HStack {
        Button(environment.language("action.cancel")) { movingDue = nil }
          .keyboardShortcut(.cancelAction)
        Button(environment.language("action.save")) {
          if let dependencies {
            PlanningActions(dependencies).move(
              moving.income, due: moving.due, to: environment.calendar.day(of: movedDay))
          }
          movingDue = nil
        }
        .keyboardShortcut(.defaultAction)
      }
    }
    .padding(20)
    .presentationDetents([.medium])
    .handingOver(dependencies)
  }

  private func archiveIncome(_ income: ExpectedIncome) {
    guard let dependencies else { return }
    PlanningActions(dependencies).archive(income)
  }

  /// A one-off income as a whole; a regular one by the term of this month, or its latest.
  private func shownTerm(
    _ status: ExpectedIncomeStatus
  )
    -> (received: AmountE4, total: AmountE4, remaining: AmountE4, parts: Int)
  {
    guard status.income.kind == .recurring else {
      return (
        status.received, status.received + status.remaining, status.remaining, status.partsReceived
      )
    }
    let term = Self.shownOccurrence(status.occurrences, today: environment.today)
    guard let term else { return (.zero, status.income.totalE4, status.income.totalE4, 0) }
    return (term.received, term.total, term.remaining, term.partsReceived)
  }

  /// The term of a recurring income the row stands for: the latest of this month that has
  /// come — a weekly one has later weeks still ahead — else the month's first, else the last
  /// known (third review, 19.09).
  static func shownOccurrence(
    _ occurrences: [ExpectedOccurrence], today: DateOnly
  ) -> ExpectedOccurrence? {
    let month = occurrences.filter { $0.due.monthKey == today.monthKey }
    return month.last { $0.due <= today } ?? month.first ?? occurrences.last
  }

  private func detail(_ status: ExpectedIncomeStatus) -> String {
    let term = shownTerm(status)
    let expectedParts =
      status.income.kind == .recurring ? status.income.partsExpected : status.partsExpected
    var pieces = [
      environment.language.format(
        "expected.parts", table: "Planning", term.parts, expectedParts)
    ]
    if !term.remaining.isZero {
      pieces.append(
        environment.format(
          "expected.left", table: "Planning",
          environment.money.rounded(term.remaining, currency: status.currency)))
    }
    let shownDue =
      status.income.kind == .recurring
      ? Self.shownOccurrence(status.occurrences, today: environment.today)?.due
      : status.current?.due
    if let due = shownDue ?? status.income.dueDate {
      pieces.append(environment.dates.dayAndMonth(due))
    }
    if let holding = status.income.assetId,
      let asset = compute.snapshot?.dataset.assets.first(where: { $0.id == holding })
    {
      pieces.append(asset.name)
    }
    return pieces.joined(separator: " · ")
  }

  private func t(_ key: String) -> String { environment.language(key, table: "Planning") }
}

/// Suggestions built by rules on my data, each with its formula and numbers, «Мало данных»
/// where there is too little, and the permanent line that this is not financial advice.
struct AdviceBlock: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.compute) private var compute
  @Environment(\.planningCardHosted) private var hosted

  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      // In every state of the block, even while it counts or failed («постоянная
      // пометка»).
      Label {
        Text(verbatim: t(AdviceBook.disclaimerKey))
      } icon: {
        Image(systemName: "info.circle")
      }
      .appFont(.caption)
      .secondaryInk()
      ComputedBlock(
        title: hosted ? nil : t("advice.title"), state: compute.states.advice,
        style: hosted ? .plain : .card, asOf: compute.states.asOf(ComputeStep.advice),
        retry: { compute.retry(ComputeStep.advice) }
      ) { report in
        VStack(alignment: .leading, spacing: 12) {
          ForEach(report.items) { advice in
            AdviceRow(advice: advice)
          }
        }
      }
    }
  }

  private func t(_ key: String) -> String { environment.language(key, table: "Planning") }
}

private struct AdviceRow: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.compute) private var compute
  let advice: Advice

  var body: some View {
    VStack(alignment: .leading, spacing: 3) {
      Text(verbatim: AdviceText.title(advice, environment, tree: compute.snapshot?.ledger.tree))
        .appFont(.callout.weight(.medium))
      switch advice.status {
      case .ready:
        if let result = advice.result {
          Text(verbatim: AdviceText.line(result, environment, tree: compute.snapshot?.ledger.tree))
            .appFont(.callout.monospacedDigit())
        }
        ForEach(Array(advice.terms.enumerated()), id: \.offset) { _, term in
          Text(verbatim: AdviceText.line(term, environment, tree: compute.snapshot?.ledger.tree))
            .appFont(.caption.monospacedDigit())
            .secondaryInk()
        }
        ForEach(Array(advice.notes.enumerated()), id: \.offset) { _, note in
          Text(verbatim: AdviceText.line(note, environment, tree: compute.snapshot?.ledger.tree))
            .appFont(.caption)
            .foregroundStyle(.tertiary)
        }
        if advice.kind == .debtLoad, let history = compute.snapshot?.planning.debtLoadHistory {
          DebtLoadHistoryView(history: history)
        }
        if advice.kind == .debtLoad, let pdn = compute.snapshot?.planning.bankPdn {
          BankPdnView(pdn: pdn)
        }
      case .notEnoughData(let reason):
        Label {
          Text(
            verbatim: environment.language("common.noData") + " — "
              + environment.language(reason, table: "Planning"))
        } icon: {
          Image(systemName: "hourglass")
        }
        .appFont(.caption)
        .secondaryInk()
      }
    }
    .accessibilityElement(children: .combine)
  }
}

/// The debt load month by month, the last twelve months, under its suggestion: each month's
/// share of income, and a symbol with a word where the Bank of Russia calls a load high (from
/// 50 %) or very high (from 80 %) — said in words, never in colour; then those thresholds and
/// that a bank counts a credit card stricter, by its limit.
struct DebtLoadHistoryView: View {
  @Dependency(\.environment) private var environment
  let history: [DebtLoadMonth]

  var body: some View {
    let rows = Self.rows(history)
    VStack(alignment: .leading, spacing: 4) {
      if !rows.isEmpty {
        Text(verbatim: t("advice.load.history"))
          .appFont(.caption.weight(.semibold))
          .secondaryInk()
        Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 2) {
          ForEach(rows, id: \.month) { row in
            GridRow {
              Text(verbatim: environment.dates.shortMonthAndYear(row.month))
                .secondaryInk()
              Text(
                verbatim: row.loadBp.map { environment.money.percent(basisPoints: $0) } ?? "—"
              )
              .monospacedDigit()
              .gridColumnAlignment(.trailing)
              if let level = Self.level(row.loadBp) {
                Label {
                  Text(verbatim: t(level.key))
                } icon: {
                  Image(systemName: level.symbol)
                }
              } else {
                Text(verbatim: "")
              }
            }
            .accessibilityElement(children: .combine)
          }
        }
        .appFont(.caption)
      }
      Text(verbatim: t("advice.load.thresholds"))
        .appFont(.caption)
        .foregroundStyle(.tertiary)
        .fixedSize(horizontal: false, vertical: true)
      Text(verbatim: t("advice.load.bank"))
        .appFont(.caption)
        .foregroundStyle(.tertiary)
        .fixedSize(horizontal: false, vertical: true)
    }
    .accessibilityIdentifier("advice.load.history")
  }

  /// A month of the history and its load; `nil` where it could not be counted.
  struct Row: Hashable {
    var month: MonthKey
    var loadBp: Int?
  }

  /// The months, newest first.
  static func rows(_ history: [DebtLoadMonth]) -> [Row] {
    history.map { Row(month: $0.month, loadBp: $0.load.loadBp) }.sorted { $0.month > $1.month }
  }

  /// How the Bank of Russia would call the load: high from 50 %, very high from 80 %
  /// (`DebtLoad.highBp`, `veryHighBp`); below that, nothing is said.
  enum Level: Hashable {
    case high
    case veryHigh

    var key: String { self == .high ? "advice.load.high" : "advice.load.veryHigh" }
    var symbol: String { self == .high ? "exclamationmark.circle" : "exclamationmark.triangle" }
  }

  static func level(_ loadBp: Int?) -> Level? {
    guard let loadBp else { return nil }
    if loadBp >= DebtLoad.veryHighBp { return .veryHigh }
    if loadBp >= DebtLoad.highBp { return .high }
    return nil
  }

  static let keys = [
    "advice.load.history", "advice.load.thresholds", "advice.load.bank", "advice.load.high",
    "advice.load.veryHigh",
  ]

  private func t(_ key: String) -> String { environment.language(key, table: "Planning") }
}

/// The compact ladder reuses the debts page model and preference so both screens show the same
/// plan.
struct PlanningPhoneLadderCard: View {
  @Dependency(\.environment) private var environment
  @Environment(\.appTheme) private var theme
  @AppStorage(LadderSection.methodKey) private var methodRaw = LadderMethod.avalanche.rawValue
  let snapshot: DataSnapshot
  var macWide = false

  var body: some View {
    if let ladder = DebtsLadderCard(
      candidates: LadderSection.candidates(snapshot),
      extra: snapshot.dataset.debtSettings.ladderExtraE4 ?? .zero,
      method: LadderMethod(rawValue: methodRaw) ?? .avalanche, start: snapshot.today.monthKey)
    {
      if macWide {
        VStack(alignment: .leading, spacing: PlanningMetrics.cardGap) {
          PlanningPhoneCardHeader(
            icon: "PlanIconLadder", title: t("ladder.title"),
            link: environment.language("layout.phone.open", table: "Planning"),
            identifier: "planning.card.ladder", open: openDebts)
          ladderContents(ladder)
        }
        .padding(PlanningMetrics.cardInset + PlanningMetrics.cardEdge)
        .planningCardSurface()
        .accessibilityElement(children: .contain)
        .accessibilityLabel(t("ladder.title"))
        .accessibilityIdentifier("planning.card.ladder")
      } else {
        PlanningPhoneCard(
          icon: "PlanIconLadder", title: t("ladder.title"),
          link: environment.language("layout.phone.open", table: "Planning"),
          identifier: "planning.card.ladder", open: openDebts
        ) {
          ladderContents(ladder)
        }
      }
    }
  }

  @ViewBuilder
  private func ladderContents(_ ladder: DebtsLadderCard) -> some View {
    segments
    if macWide {
      ForEach(Array(ladder.steps.enumerated()), id: \.element.id) { index, step in
        HStack(spacing: PlanningMetrics.cardGap) {
          Text(verbatim: String(index + 1))
            .appFont(DebtsType.stepNumber)
            .foregroundStyle(theme.contentOnAccent)
            .padding(.horizontal, DebtsMetrics.macStepHorizontal)
            .padding(.vertical, DebtsMetrics.macStepVertical)
            .background(theme.accentDefault, in: Capsule())
          Text(verbatim: step.name)
            .appFont(PlanningPhoneMetrics.row)
            .foregroundStyle(theme.contentPrimary)
            .lineLimit(1)
          Spacer(minLength: 0)
          Text(
            verbatim: environment.format(
              "debts.rate.row", table: "Debts", environment.money.rate(step.ratePercent))
          )
          .appFont(PlanningPhoneMetrics.amount)
          .secondaryInk()
          .fixedSize()
        }
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier(
          index == 0 ? "planning.ladder.first" : "planning.ladder.step.\(index + 1)")
      }
    } else if let first = ladder.steps.first {
      HStack(spacing: PlanningPhoneMetrics.cardGap) {
        Text(verbatim: "1  " + first.name)
          .appFont(PlanningPhoneMetrics.row)
          .lineLimit(1)
        Spacer(minLength: 0)
        Text(
          verbatim: environment.format(
            "debts.rate.row", table: "Debts", environment.money.rate(first.ratePercent))
        )
        .appFont(PlanningPhoneMetrics.amount)
        .fixedSize()
      }
      .foregroundStyle(theme.contentPrimary)
      .accessibilityElement(children: .combine)
      .accessibilityIdentifier("planning.ladder.first")
    }
    Text(verbatim: freeText(ladder))
      .appFont(PlanningPhoneMetrics.caption)
      .foregroundStyle(theme.contentSecondary)
      .fixedSize(horizontal: false, vertical: true)
      .accessibilityIdentifier("planning.ladder.free")
  }

  private var segments: some View {
    HStack(spacing: PlanningPhoneMetrics.segmentGap) {
      ForEach(LadderMethod.allCases, id: \.self) { method in
        let chosen =
          method.rawValue == methodRaw
          || (LadderMethod(rawValue: methodRaw) == nil && method == .avalanche)
        Button {
          methodRaw = method.rawValue
        } label: {
          Text(verbatim: t("ladder.\(method.rawValue)"))
            .appFont(chosen ? PlanningPhoneMetrics.selectedSegment : PlanningPhoneMetrics.row)
            .foregroundStyle(chosen ? theme.contentPrimary : theme.contentSecondary)
            .padding(.vertical, PlanningPhoneMetrics.segmentVertical)
            .padding(.horizontal, PlanningPhoneMetrics.segmentHorizontal)
            .frame(maxWidth: .infinity, minHeight: PlanningPhoneMetrics.segmentHeight)
            .background(
              chosen ? theme.surfaceCard : theme.surfaceSegmented,
              in: .rect(cornerRadius: PlanningPhoneMetrics.segmentItemRadius)
            )
            .phoneTouchLabel(height: PlanningPhoneMetrics.segmentHeight)
        }
        .buttonStyle(.plain)
        .phoneTouchLayout(height: PlanningPhoneMetrics.segmentHeight)
        .accessibilityAddTraits(chosen ? .isSelected : [])
        .accessibilityIdentifier("planning.ladder.method.\(method.rawValue)")
      }
    }
    .padding(PlanningPhoneMetrics.segmentPadding)
    .frame(
      maxWidth: macWide ? PlanningMetrics.macLadderSegmentWidth : PlanningPhoneMetrics.segmentWidth,
      alignment: macWide ? .leading : .center
    )
    .background(theme.surfaceSegmented, in: .rect(cornerRadius: PlanningPhoneMetrics.segmentRadius))
    .accessibilityElement(children: .contain)
    .accessibilityLabel(t("ladder.method"))
    .accessibilityIdentifier("planning.ladder.method")
  }

  private func freeText(_ ladder: DebtsLadderCard) -> String {
    guard let month = ladder.freeFrom else { return t("ladder.card.never") }
    return t("ladder.free.label") + ": "
      + DebtsLadderCardView.month(month, genitive: false, locale: environment.language.locale)
  }

  private func openDebts() {
    NotificationCenter.default.post(
      name: .selectSection, object: MainWindow.Section.debts.shortcutIndex)
  }

  private func t(_ key: String) -> String { environment.language(key, table: "Debts") }
}
