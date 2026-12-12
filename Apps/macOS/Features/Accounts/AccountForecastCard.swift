import AppCore
import Charts
import SwiftUI

/// An account's balance after known future movements and payments, in each held currency.
/// The data step owns these figures; spending patterns belong to the combined forecast.
struct AccountForecastCard: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.compute) private var compute

  let accountId: UUID
  var showsChart = false
  var isBanner = false

  private func t(_ key: String) -> String { environment.language(key, table: AccountText.table) }

  var body: some View {
    ComputedBlock(
      title: isBanner || showsChart
        ? nil : AccountForecastText.title(through: through, environment),
      state: state, emptyReason: t("account.forecast.notCounted"),
      retry: { compute.retry(ComputeStep.data) }
    ) { model in
      if isBanner {
        AccountForecastBanner(model: model)
      } else if showsChart {
        AccountProjectionLines(model: model)
      } else {
        AccountForecastLines(model: model)
      }
    }
    .accessibilityIdentifier("account.forecast")
  }

  /// The last day of the month the data was built for.
  private var through: DateOnly {
    compute.snapshot?.accountPlan.through ?? environment.today.monthKey.lastDay
  }

  /// Known balances need no spending forecast or history window.
  private var state: BlockState<AccountForecastModel> {
    compute.states.data.flatMap { snapshot, at in
      let model = AccountForecastModel(
        forecast: snapshot.accountPlan.knownBalances(), accountId: accountId)
      return model.hasForecast ? .ready(model, at: at) : .notEnoughData
    }
  }
}

/// The lines of one account in a forecast, as the card shows them.
struct AccountForecastModel: Hashable, Sendable {
  var lines: [AccountForecast.Line]
  var lowData: Bool
  var through: DateOnly

  init(forecast: AccountForecast, accountId: UUID) {
    lines = forecast.lines(of: accountId)
    lowData = forecast.lowData
    through = forecast.through
  }

  /// Some currency of the account was counted: there is a figure or a reason to show.
  var hasForecast: Bool { lines.contains { $0.status != .notCounted } }
}

private struct AccountForecastLines: View {
  @Dependency(\.environment) private var environment
  let model: AccountForecastModel

  var body: some View {
    let pairs = AccountForecastText.pairs(model.lines, environment)
    VStack(alignment: .leading, spacing: 10) {
      ForEach(pairs, id: \.id) { pair in
        PairView(pair: pair)
      }
      if model.lowData {
        NoteView(note: AccountForecastText.lowDataNote(environment))
      }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
  }

  private struct PairView: View {
    let pair: AccountForecastText.Pair

    var body: some View {
      VStack(alignment: .leading, spacing: 4) {
        if let header = pair.header {
          Text(verbatim: header)
            .appFont(.caption)
            .secondaryInk()
        }
        if let middle = pair.middle {
          VStack(alignment: .leading, spacing: 2) {
            Text(verbatim: middle)
              .appFont(.title3.monospacedDigit())
            if let range = pair.range {
              Text(verbatim: range)
                .appFont(.caption.monospacedDigit())
                .secondaryInk()
            }
          }
          .accessibilityElement(children: .ignore)
          .accessibilityLabel(Text(verbatim: pair.spoken))
        }
        ForEach(pair.breakdown, id: \.label) { row in
          HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(verbatim: row.label)
            Spacer(minLength: 8)
            Text(verbatim: row.value)
              .monospacedDigit()
          }
          .appFont(.callout)
          .foregroundStyle(row.isEstimate ? .secondary : .primary)
          .accessibilityElement(children: .combine)
        }
        ForEach(Array(pair.notes.enumerated()), id: \.offset) { _, note in
          NoteView(note: note)
        }
      }
    }
  }

  /// A remark with its symbol: never a colour alone.
  private struct NoteView: View {
    let note: AccountForecastText.Note

    var body: some View {
      Label {
        Text(verbatim: note.text)
      } icon: {
        Image(systemName: note.symbol)
      }
      .appFont(.caption)
      .secondaryInk()
    }
  }
}

/// The words of the forecast card, built without a view so they can be checked in both
/// languages.
@MainActor
enum AccountForecastText {
  /// One line of the breakdown: what it is and its signed amount.
  struct Row: Hashable, Sendable {
    var label: String
    var value: String
    /// Only expected, never money yet — the interest of a deposit: shown grey, with «≈».
    var isEstimate = false
  }

  /// A remark under a figure, with the symbol that tells it apart.
  struct Note: Hashable, Sendable {
    var symbol: String
    var text: String
  }

  /// One currency of the account.
  struct Pair: Hashable, Sendable {
    var id: String
    /// The currency's code, when the account has more than one currency.
    var header: String?
    /// «≈ 132,900 ₽»; `nil` without a forecast.
    var middle: String?
    /// «от 129,300 ₽ до 135,300 ₽»; `nil` when the three figures are one.
    var range: String?
    var breakdown: [Row]
    var notes: [Note]
    /// What VoiceOver says of the figure: «RUB, примерно 132,900 ₽, от 129,300 ₽ до 135,300 ₽»,
    /// or «RUB, примерно 132,900 ₽» when there is no interval.
    var spoken: String
  }

  static let table = "Accounts"

  static func title(through: DateOnly, _ environment: AppEnvironment) -> String {
    environment.format(
      "account.forecast.title", table: table, environment.dates.dayAndMonth(through))
  }

  static func lowDataNote(_ environment: AppEnvironment) -> Note {
    Note(symbol: "hourglass", text: environment.language("account.forecast.lowData", table: table))
  }

  /// Every currency of the account, in its own order: the currencies it holds, and one it does
  /// not hold only when money moved in it and it was counted.
  static func pairs(_ lines: [AccountForecast.Line], _ environment: AppEnvironment) -> [Pair] {
    let shown = lines.filter { $0.flows.isHeld || $0.status != .notCounted }
    return shown.map { pair($0, showsCurrency: shown.count > 1, environment) }
  }

  static func pair(
    _ line: AccountForecast.Line, showsCurrency: Bool, _ environment: AppEnvironment
  ) -> Pair {
    let money = environment.money
    let currency = line.key.currency
    let flows = line.flows
    func t(_ key: String) -> String { environment.language(key, table: table) }
    func whole(_ amount: AmountE4) -> String { money.rounded(amount, currency: currency) }
    func signed(_ amount: AmountE4) -> String { money.signedRounded(amount, currency: currency) }

    var notes: [Note] = []
    var middle: String?
    var range: String?
    var breakdown: [Row] = []
    var spoken = currency.code
    switch line.status {
    case .notCounted:
      notes.append(Note(symbol: "hourglass", text: t("account.forecast.notCounted")))
    case .noRate(let code):
      notes.append(
        Note(
          symbol: "exclamationmark.octagon",
          text: environment.format("account.forecast.noRate", table: table, code.code)))
    case .ready:
      if let balance = line.balance {
        middle = "≈\u{00A0}\(whole(balance.middle))"
        let rounded = [balance.low, balance.middle, balance.high].map {
          DecimalMath.round($0.decimal, scale: 0)
        }
        if rounded[0] != rounded[2] {
          range = environment.format(
            "account.forecast.range", table: table, whole(balance.low), whole(balance.high))
        }
        // One figure for the whole range is said once, not a second time as its interval.
        spoken =
          range.map {
            environment.format(
              "account.forecast.spoken", table: table, currency.code, whole(balance.middle), $0)
          }
          ?? environment.format(
            "account.forecast.spokenFlat", table: table, currency.code, whole(balance.middle))
      }
    }

    if let now = flows.now {
      breakdown.append(Row(label: t("account.forecast.now"), value: whole(now)))
      // The interest of a deposit right after the income: money expected in, an estimate —
      // grey, with «≈» —, never income until it is recorded.
      let parts: [(label: String, amount: AmountE4, isEstimate: Bool)] = [
        (t("account.forecast.ahead"), flows.writtenAhead, false),
        (t("account.forecast.income"), flows.income, false),
        (t("account.forecast.interest"), flows.interest, true),
        (t("account.forecast.scheduled"), -flows.scheduled, false),
        (t("account.forecast.debts"), -flows.debts, false),
      ]
      for part in parts where !isWholeZero(part.amount) {
        let value = signed(part.amount)
        breakdown.append(
          Row(
            label: part.label, value: part.isEstimate ? "≈\u{00A0}\(value)" : value,
            isEstimate: part.isEstimate))
      }
      // Money that leaves without being my spending goes on at the pace of the window: an
      // estimate, marked as the spending is.
      let paced: [(label: String, amount: AmountE4)] = [
        (t("account.forecast.countLosses"), -flows.reconcileLoss),
        (t("account.forecast.forOthers"), -flows.othersSpending),
      ]
      for part in paced where !isWholeZero(part.amount) {
        breakdown.append(Row(label: part.label, value: "≈\u{00A0}\(signed(part.amount))"))
      }
      if let spending = line.spending, !isWholeZero(spending.middle) {
        let share = line.shareBp.map { money.percent(basisPoints: $0, fractionDigits: 0) } ?? "—"
        breakdown.append(
          Row(
            label: environment.format("account.forecast.spending", table: table, share),
            value: "≈\u{00A0}\(signed(-spending.middle))"))
      }
    }

    if !flows.withoutRate.isEmpty {
      notes.append(
        Note(
          symbol: "exclamationmark.circle",
          text: environment.format(
            "account.forecast.leftOut", table: table,
            flows.withoutRate.map(\.code).joined(separator: ", "))))
    }
    // The remark names only the day: two expectations missed on one day are asked about once.
    var askedDays: Set<DateOnly> = []
    for overdue in flows.overdueIncome where askedDays.insert(overdue.due).inserted {
      notes.append(
        Note(
          symbol: "questionmark.circle",
          text: environment.format(
            "account.forecast.overdueIncome", table: table,
            environment.dates.dayAndMonth(overdue.due))))
    }
    if line.mayGoNegative {
      notes.append(
        Note(symbol: "exclamationmark.triangle", text: t("account.forecast.negative")))
    }

    return Pair(
      id: "\(line.key.accountId.uuidString).\(currency.code)",
      header: showsCurrency ? currency.code : nil, middle: middle, range: range,
      breakdown: breakdown, notes: notes, spoken: spoken)
  }

  /// Rounds to no whole unit: a line of «0 ₽» says nothing and is left out.
  private static func isWholeZero(_ amount: AmountE4) -> Bool {
    DecimalMath.round(amount.decimal, scale: 0) == 0
  }
}

// Figma 5:36589 and 5:36593.
private struct AccountProjectionLines: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.compute) private var compute
  @Environment(\.appTheme) private var theme
  let model: AccountForecastModel

  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      ForEach(model.lines.filter { $0.status == .ready }, id: \.key) { line in
        if let end = line.balance, let snapshot = compute.snapshot {
          HStack {
            Text(
              verbatim: environment.language("accounts.forecast.monthEnd", table: AccountText.table)
            )
            .appFont(.system(size: 14, weight: .semibold))
            Spacer()
            Text(
              verbatim: "≈ " + environment.money.rounded(end.middle, currency: line.key.currency)
            )
            .appFont(.system(size: 12)).monospacedDigit().foregroundStyle(theme.contentSecondary)
          }
          AccountBalancePlot(
            model: AccountBalanceChart.build(
              balances: snapshot.planning.accounts.balances,
              forecast: snapshot.accountPlan.knownBalances(), accountIds: [line.key.accountId],
              rates: snapshot.planning.rubPerUnit, calendar: environment.calendar,
              currency: line.key.currency), compact: true)
          Text(
            verbatim: AccountForecastText.pair(line, showsCurrency: false, environment).range
              ?? environment.language("accounts.forecast.known", table: AccountText.table)
          )
          .appFont(.system(size: 11)).monospacedDigit().foregroundStyle(theme.contentSecondary)
        }
      }
    }
  }
}

// Figma 132:141484 and 350:118802.
struct AccountsSummaryProjection: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.compute) private var compute
  @Environment(\.appTheme) private var theme
  let accountIds: Set<UUID>

  var body: some View {
    ComputedBlock(
      title: nil, state: state, style: .plain,
      retry: { compute.retry(ComputeStep.forecast) }
    ) { model in
      VStack(alignment: .leading, spacing: 6) {
        HStack {
          Text(
            verbatim: environment.format(
              "accounts.forecast.remaining", table: AccountText.table,
              environment.dates.dayAndMonth(model.through))
          )
          .appFont(.system(size: 13, weight: .semibold))
          Spacer()
          Text(verbatim: environment.language("accounts.forecast.basis", table: AccountText.table))
            .appFont(.system(size: 11)).foregroundStyle(theme.contentSecondary)
        }
        ForEach(model.totals, id: \.currency) { total in
          Text(verbatim: "≈ " + environment.money.rounded(total.middle, currency: total.currency))
            .appFont(.system(size: 24, weight: .bold)).monospacedDigit()
        }
        Text(
          verbatim: environment.format(
            "accounts.forecast.current", table: AccountText.table,
            environment.money.rounded(model.moneyNow))
        )
        .appFont(.system(size: 11)).foregroundStyle(theme.contentSecondary).monospacedDigit()
        ViewThatFits(in: .horizontal) {
          HStack(alignment: .top, spacing: AccountsMetrics.summaryChartGap) {
            plot.frame(width: AccountsMetrics.summaryChartWidth)
            accountRows.frame(maxWidth: .infinity)
          }
          VStack(alignment: .leading, spacing: AccountsMetrics.summaryChartGap) {
            plot
            accountRows
          }
        }
      }
    }
    .padding(AccountsMetrics.summaryPadding)
    .padding(StyleMetrics.cardBorder)
    .background(theme.surfaceCard, in: .rect(cornerRadius: StyleMetrics.cardRadius))
    .overlay {
      RoundedRectangle(cornerRadius: StyleMetrics.cardRadius).strokeBorder(
        theme.borderCard, lineWidth: StyleMetrics.cardBorder)
    }
    .accessibilityIdentifier("accounts.summary.forecast")
  }

  @ViewBuilder private var plot: some View {
    if let snapshot = compute.snapshot, let remainder = compute.states.forecast.value {
      AccountBalancePlot(
        model: AccountBalanceChart.build(
          balances: snapshot.planning.accounts.balances,
          forecast: snapshot.accountPlan.forecast(remainder: remainder), accountIds: accountIds,
          rates: snapshot.planning.rubPerUnit, calendar: environment.calendar, combined: true))
    }
  }

  private var accountRows: some View {
    VStack(alignment: .leading, spacing: 12) {
      ForEach(Array(knownLines.enumerated()), id: \.offset) { _, line in
        HStack(spacing: 8) {
          Text(verbatim: line.name)
          Spacer()
          Text(verbatim: environment.money.rounded(line.now, currency: line.currency))
            .foregroundStyle(theme.contentSecondary)
          Text(verbatim: "→ ≈ " + environment.money.rounded(line.middle, currency: line.currency))
            .appFont(.system(size: 12, weight: .semibold))
            .foregroundStyle(
              line.middle < .zero
                ? theme.statusNegative
                : line.middle > line.now ? theme.statusPositive : theme.contentPrimary)
        }.appFont(.system(size: 12)).monospacedDigit()
      }
    }
  }

  private var knownLines: [BalanceForecastModel.Line] {
    guard let snapshot = compute.snapshot else { return [] }
    return BalanceForecastModel(
      forecast: snapshot.accountPlan.knownBalances(), accountIds: Array(accountIds)
    ).lines
  }

  private var state: BlockState<BalanceForecastModel> {
    compute.states.forecast.flatMap { remainder, at in
      guard let snapshot = compute.snapshot else { return .calculating }
      let model = BalanceForecastModel(
        forecast: snapshot.accountPlan.forecast(remainder: remainder), accountIds: Array(accountIds)
      )
      return model.totals.isEmpty ? .notEnoughData : .ready(model, at: at)
    }
  }
}

// Figma 5:36593 and I350:118802;30:3508.
struct AccountBalancePlot: View {
  @Dependency(\.environment) private var environment
  @Environment(\.appTheme) private var theme
  let model: AccountBalanceChart
  var compact = false

  var body: some View {
    VStack(alignment: .leading, spacing: AccountsMetrics.plotGap) {
      Chart {
        if !compact {
          ForEach(model.projection, id: \.day) { point in
            AreaMark(
              x: .value("Day", point.day), yStart: .value("Low", point.low.raw),
              yEnd: .value("High", point.high.raw)
            )
            .foregroundStyle(theme.accentTintStrong)
          }
        }
        if compact {
          ForEach(model.actual + model.projection.dropFirst(), id: \.day) { point in
            AreaMark(
              x: .value("Day", point.day), yStart: .value("Baseline", baseline),
              yEnd: .value("Balance", point.middle.raw)
            )
            .foregroundStyle(theme.accentTint)
          }
        }
        ForEach(model.actual, id: \.day) { point in
          LineMark(
            x: .value("Day", point.day), y: .value("Balance", point.middle.raw),
            series: .value("Series", "actual")
          )
          .foregroundStyle(theme.accentDefault).lineStyle(StrokeStyle(lineWidth: compact ? 2 : 3))
        }
        ForEach(model.projection, id: \.day) { point in
          LineMark(
            x: .value("Day", point.day), y: .value("Balance", point.middle.raw),
            series: .value("Series", "projection")
          )
          .foregroundStyle(theme.accentDefault)
          .lineStyle(
            StrokeStyle(
              lineWidth: compact ? 2 : 3, dash: compact ? [] : ChartSeriesStyle.projection.dash))
          if !compact && (point.day % 5 == 1 || point.day == model.dayCount) {
            PointMark(x: .value("Day", point.day), y: .value("Balance", point.middle.raw))
              .symbol(.diamond).symbolSize(50).foregroundStyle(theme.accentDefault)
            PointMark(x: .value("Day", point.day), y: .value("Balance", point.middle.raw))
              .symbol(.diamond).symbolSize(16).foregroundStyle(theme.surfaceCard)
          }
        }
        if compact, let point = model.projection.last ?? model.actual.last {
          PointMark(x: .value("Day", point.day), y: .value("Balance", point.middle.raw))
            .symbolSize(90).foregroundStyle(theme.accentDefault)
          PointMark(x: .value("Day", point.day), y: .value("Balance", point.middle.raw))
            .symbolSize(45).foregroundStyle(theme.surfaceCard)
        }
      }
      .chartXScale(domain: 1...max(2, model.dayCount))
      .chartYScale(domain: baseline...ceiling)
      .chartXAxis(.hidden).chartYAxis(.hidden)
      .chartPlotStyle { plot in
        plot.background {
          if compact {
            VStack {
              ForEach(0..<4) { index in
                Rectangle().fill(theme.borderHairline).frame(height: 1)
                if index != 3 { Spacer(minLength: 0) }
              }
            }.padding(.vertical, 6)
          } else {
            VStack {
              Spacer(); Rectangle().fill(theme.borderHairline).frame(height: 1)
            }
          }
        }
      }
      .frame(height: compact ? AccountsMetrics.chartHeight : AccountsMetrics.summaryPlotHeight)
      .accessibilityIdentifier(compact ? "account.forecast.plot" : "accounts.summary.plot")
      if !compact {
        HStack(spacing: 0) {
          ForEach([1, 6, 11, 16, 21, 26, model.dayCount], id: \.self) { day in
            Text(verbatim: String(day)).frame(maxWidth: .infinity)
          }
        }.appFont(.system(size: AccountsMetrics.plotCaption)).foregroundStyle(
          theme.contentSecondary
        )
        .frame(height: AccountsMetrics.plotCaptionHeight)
        HStack(spacing: AccountsMetrics.plotLegendGap) {
          legend("accounts.chart.actual", dashed: false)
          legend("accounts.chart.projection", dashed: true)
          HStack(spacing: AccountsMetrics.plotLegendWordGap) {
            Rectangle().fill(theme.accentTintStrong).frame(width: 14.4, height: 12)
            Text(
              verbatim: environment.language("accounts.chart.interval", table: AccountText.table))
          }
        }.appFont(.system(size: AccountsMetrics.plotCaption)).foregroundStyle(
          theme.contentSecondary
        )
        .frame(height: AccountsMetrics.plotCaptionHeight)
      }
    }
    .padding(compact ? 0 : AccountsMetrics.plotPadding)
  }

  private func legend(_ key: String, dashed: Bool) -> some View {
    HStack(spacing: AccountsMetrics.plotLegendWordGap) {
      ChartSampleLine().stroke(
        theme.accentDefault,
        style: StrokeStyle(lineWidth: 3, dash: dashed ? ChartSeriesStyle.projection.dash : [])
      )
      .frame(width: dashed ? 36 : 31.2, height: 12)
      .overlay {
        if dashed {
          Image(systemName: "diamond").appFont(.system(size: 10)).foregroundStyle(
            theme.accentDefault)
        }
      }
      Text(verbatim: environment.language(key, table: AccountText.table))
    }
  }

  private var baseline: Int64 { bounds.lowerBound }
  private var ceiling: Int64 { bounds.upperBound }
  // chart-only
  private var bounds: ClosedRange<Int64> {
    let points = model.actual + model.projection
    let low = points.map(\.low.raw).min() ?? 0
    let high = points.map(\.high.raw).max() ?? 1
    let padding = max(1, (Decimal(high) - Decimal(low)) / 2)
    let bottom = (try? DecimalMath.int64(rounding: Decimal(low) - padding)) ?? low
    let top = (try? DecimalMath.int64(rounding: Decimal(high) + padding)) ?? high
    return bottom...max(bottom + 1, top)
  }
}

// Figma 5:36457.
private struct AccountForecastBanner: View {
  @Dependency(\.environment) private var environment
  @Environment(\.appTheme) private var theme
  let model: AccountForecastModel

  var body: some View {
    HStack(alignment: .top, spacing: StyleMetrics.mainCardGap) {
      RoundedRectangle(cornerRadius: StyleMetrics.stripeRadius)
        .fill(theme.statusPositive)
        .frame(width: StyleMetrics.stripeWidth, height: StyleMetrics.stripeHeight)
        .accessibilityHidden(true)
      VStack(alignment: .leading, spacing: StyleMetrics.mainCardLineGap) {
        Text(verbatim: model.lines.first?.flows.account.name ?? "")
          .appFont(.system(size: 12)).foregroundStyle(theme.contentSecondary)
        ForEach(AccountForecastText.pairs(model.lines, environment), id: \.id) { pair in
          if let middle = pair.middle {
            Text(
              verbatim: environment.format(
                "accounts.forecast.remaining", table: AccountText.table,
                environment.dates.dayAndMonth(model.through)) + " " + middle
            )
            .appFont(.system(size: 24, weight: .bold)).monospacedDigit()
          }
        }
      }
      Spacer(minLength: 0)
    }
    .accessibilityIdentifier("account.forecast.banner")
  }
}

private struct ChartSampleLine: Shape {
  func path(in rect: CGRect) -> Path {
    Path { path in
      path.move(to: CGPoint(x: rect.minX, y: rect.midY))
      path.addLine(to: CGPoint(x: rect.maxX, y: rect.midY))
    }
  }
}
