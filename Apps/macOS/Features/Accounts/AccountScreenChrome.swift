import AppCore
import SwiftUI

/// The words of the hero card at the top of an account's screen: «Т-Банк Black · карта», the
/// balance big, and when it was counted and what the account is. Built without a view so both
/// languages are checked in a test.
struct AccountHero: Equatable {
  var caption: String
  var figure: String
  var lines: [String]

  /// The words of `AccountText` the card needs, in the language of the interface.
  struct Words {
    var kind: String
    var countedAt: (Date) -> String
    var notCounted: String
    var main: String
    var cushion: String
  }

  /// One currency holds its exact balance — it is compared with the bank —; several show what
  /// they come to in rubles with «≈»; an account never counted shows a dash and says so.
  static func make(
    line: AccountsSnapshot.AccountLine, words: Words, money: MoneyFormatter
  ) -> AccountHero {
    let counted = line.keys.filter { $0.balance != nil }
    var figure = "\u{2014}"
    var lines: [String] = []
    if counted.count == 1, let key = counted.first, let balance = key.balance {
      figure = money.exact(balance, currency: key.key.currency)
      if let at = key.anchorAt { lines.append(words.countedAt(at)) }
    } else if counted.count > 1, let total = line.totalRub {
      figure = "\u{2248}\u{00A0}\(money.rounded(total))"
    }
    if counted.isEmpty { lines.append(words.notCounted) }
    var marks: [String] = []
    if line.account.isDefault { marks.append(words.main) }
    if line.account.cushion { marks.append(words.cushion) }
    if !marks.isEmpty { lines.append(marks.joined(separator: " \u{00B7} ")) }
    return AccountHero(
      caption: "\(line.account.name) \u{00B7} \(words.kind)", figure: figure, lines: lines)
  }
}

/// Two columns of cards on a wide screen, one on a narrow one: `leading` and `trailing` side by
/// side, or `stacked` — the order a narrow screen reads them in, which is not always the two
/// columns one after the other. The break is the one Planning, Capital and a trip use.
struct AccountColumns<Leading: View, Trailing: View, Stacked: View>: View {
  @ViewBuilder var leading: Leading
  @ViewBuilder var trailing: Trailing
  @ViewBuilder var stacked: Stacked
  @State private var width: CGFloat = 0

  var body: some View {
    Group {
      if ScreenColumns.count(forWidth: width) == 2 {
        HStack(alignment: .top, spacing: AccountsMetrics.columnGap) {
          VStack(alignment: .leading, spacing: AccountsMetrics.cardGap) { leading }
            .frame(maxWidth: .infinity, alignment: .topLeading)
          VStack(alignment: .leading, spacing: AccountsMetrics.cardGap) { trailing }
            .frame(maxWidth: .infinity, alignment: .topLeading)
        }
      } else {
        VStack(alignment: .leading, spacing: AccountsMetrics.cardGap) { stacked }
      }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .measuredWidth($width)
  }
}

/// Intrinsic header buttons keep secondary actions quiet and transfers in the accent colour.
struct AccountActionRow: View {
  struct Action: Identifiable {
    var id: String
    var title: String
    var symbol: String
    var run: () -> Void
  }

  let actions: [Action]

  var body: some View {
    HStack(spacing: StyleMetrics.headerButtonGap) {
      ForEach(actions) { action in
        let button = Button(action: action.run) {
          Label {
            Text(verbatim: action.title)
          } icon: {
            Image(systemName: action.symbol)
          }
          .labelStyle(.titleOnly)
          .lineLimit(1)
        }
        .fixedSize()
        .accessibilityIdentifier(action.id)
        if action.id.hasSuffix("transfer") {
          button.buttonStyle(.primaryAction)
        } else {
          button.buttonStyle(.quietAction)
        }
      }
    }
  }
}

// Figma 5:36393, 5:36534, 5:36698.
struct AccountBalanceHero: View {
  @Environment(\.appTheme) private var theme
  let caption: String
  let figure: String
  var lines: [String] = []
  var figureIdentifier: String

  var body: some View {
    VStack(alignment: .leading, spacing: AccountsMetrics.heroGap) {
      Text(verbatim: caption)
        .appFont(.system(size: 12, weight: .medium))
        .foregroundStyle(theme.contentSecondary)
      Text(verbatim: figure)
        .appFont(.system(size: AccountsMetrics.balanceSize, weight: .semibold))
        .monospacedDigit()
        .accessibilityIdentifier(figureIdentifier)
      ForEach(Array(lines.enumerated()), id: \.offset) { index, line in
        Text(verbatim: line)
          .appFont(.system(size: index == 0 ? 12 : 11))
          .monospacedDigit()
          .foregroundStyle(theme.contentSecondary)
      }
    }
    .foregroundStyle(theme.contentPrimary)
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(AccountsMetrics.heroPadding)
    .background(theme.surfaceCard, in: .rect(cornerRadius: StyleMetrics.cardRadius))
    .overlay {
      RoundedRectangle(cornerRadius: StyleMetrics.cardRadius).strokeBorder(
        theme.borderCard, lineWidth: StyleMetrics.cardBorder)
    }
  }
}

enum AccountsMetrics {
  static let columnGap: CGFloat = 16  // Figma 5:36391.
  static let cardGap: CGFloat = 14  // Figma 5:36392.
  static let heroGap: CGFloat = 5  // Figma 5:36393.
  static let heroPadding: CGFloat = 18  // Figma 5:36393.
  static let balanceSize: CGFloat = 34  // Figma 5:36395.
  static let chartHeight: CGFloat = 90  // Figma 5:36593.
  static let summaryChartWidth: CGFloat = 600  // Figma 350:118802.
  static let summaryChartGap: CGFloat = 24  // Figma 350:118801.
  static let summaryPadding: CGFloat = 16  // Figma 132:141484.
  static let summaryPlotHeight: CGFloat = 192  // Figma I350:118802;30:3508.
  static let plotPadding: CGFloat = 19.2  // Figma 350:118802.
  static let plotGap: CGFloat = 14.4  // Figma 350:118802.
  static let plotCaption: CGFloat = 10.8  // Figma I350:118802;30:3516.
  static let plotCaptionHeight: CGFloat = 13.5  // Figma I350:118802;30:3516.
  static let plotLegendGap: CGFloat = 19.2  // Figma I350:118802;30:3524.
  static let plotLegendWordGap: CGFloat = 4.8  // Figma I350:118802;30:3525.
}

// Figma 5:36557 and 5:36703.
struct AccountRecentOperations: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.compute) private var compute
  @Dependency(\.store) private var store
  @Environment(\.appTheme) private var theme
  let history: AccountHistory?
  let accountIds: Set<UUID>
  let actions: OperationActions
  var single = false
  var editTransfer: (Transfer, TransactionEntry?) -> Void

  var body: some View {
    VStack(alignment: .leading, spacing: 10) {
      HStack {
        Text(
          verbatim: environment.language(
            single ? "accounts.recent.last" : "accounts.recent.title", table: AccountText.table)
        )
        .appFont(.system(size: 14, weight: .semibold))
        .accessibilityAddTraits(.isHeader)
        Spacer()
        if single, let recorded = history?.lastRecordedAt {
          Text(
            verbatim: environment.format(
              "accounts.recent.added", table: AccountText.table,
              environment.dates.dayAndMonth(environment.calendar.day(of: recorded)))
          )
          .appFont(.system(size: 12)).foregroundStyle(theme.contentSecondary)
        }
      }
      let historyItems = history?.days.flatMap(\.items) ?? []
      let ordered =
        single
        ? historyItems.sorted {
          $0.createdAt == $1.createdAt ? DayItem.newestFirst($0, $1) : $0.createdAt > $1.createdAt
        } : historyItems
      let items = Array(ordered.prefix(single ? 1 : 3))
      if items.isEmpty {
        Text(verbatim: environment.language("account.screen.empty", table: AccountText.table))
          .foregroundStyle(theme.contentSecondary)
      }
      ForEach(items) { item in
        Button {
          open(item)
        } label: {
          row(item)
        }
        .buttonStyle(.plain)
        .accessibilityIdentifier("account.recent." + item.id)
      }
    }
    .contentCard()
    // A group of its own: an identifier set on a bare stack is handed to every row inside and
    // would hide the rows' own.
    .accessibilityElement(children: .contain)
    .accessibilityIdentifier(single ? "group.recent" : "account.recent")
  }

  private func open(_ item: DayItem) {
    switch item {
    case .operation(let entry): actions.edit([entry.id], store: store)
    case .transfer(let transfer): editTransfer(transfer, history?.fees[transfer.id])
    }
  }

  private func row(_ item: DayItem) -> some View {
    let entry = item.entry
    let tree = compute.snapshot?.ledger.tree ?? CategoryTree()
    let mark = entry.flatMap { CategoryMark.of($0.parts.map(\.categoryId), tree: tree) }
    let incoming =
      entry.map { $0.transaction.kind != .expense }
      ?? item.movedBetweenAccounts.map {
        accountIds.contains($0.toAccountId) && !accountIds.contains($0.fromAccountId)
      } ?? false
    return HStack(spacing: 10) {
      Image(
        systemName: item.movedBetweenAccounts != nil
          ? "arrow.left.arrow.right" : (mark?.icon ?? (incoming ? "plus" : "arrow.down"))
      )
      .appFont(.system(size: 16))
      .frame(width: 32, height: 32)
      .foregroundStyle(incoming ? theme.statusPositive : theme.accentDefault)
      .background(incoming ? theme.statusPositiveTint : theme.accentTint, in: Circle())
      .accessibilityHidden(true)
      VStack(alignment: .leading, spacing: 1) {
        Text(verbatim: title(item, tree: tree)).appFont(.system(size: 13, weight: .medium))
        Text(verbatim: caption(item, tree: tree)).appFont(.system(size: 11))
          .foregroundStyle(theme.contentSecondary)
      }
      Spacer(minLength: 10)
      Text(verbatim: amount(item)).appFont(.system(size: 13, weight: .semibold))
        .monospacedDigit().foregroundStyle(incoming ? theme.statusPositive : theme.contentPrimary)
    }
    .contentShape(Rectangle())
  }

  private func title(_ item: DayItem, tree: CategoryTree) -> String {
    if let entry = item.entry {
      return RowTitle.of(entry, tree: tree).text(language: environment.language)
    }
    guard let transfer = item.movedBetweenAccounts else { return "" }
    let names = Dictionary(
      (compute.snapshot?.dataset.paymentMethods ?? []).map { ($0.id, $0.name) },
      uniquingKeysWith: { first, _ in first })
    return AccountTransferRow.title(
      transfer, names: names,
      unknown: environment.language("transfer.unknownAccount", table: AccountText.table),
      language: environment.language)
  }

  private func caption(_ item: DayItem, tree: CategoryTree) -> String {
    guard let entry = item.entry else {
      return environment.dates.dayAndMonth(environment.calendar.day(of: item.occurredAt))
    }
    if let place = compute.snapshot?.dataset.places.first(where: {
      $0.id == entry.transaction.placeId
    }) {
      return place.name
    }
    return entry.parts.compactMap { CategoryPath($0.categoryId, tree: tree)?.text }.first ?? ""
  }

  private func amount(_ item: DayItem) -> String {
    if let entry = item.entry {
      let transaction = entry.transaction
      return OperationAmountSign.prefix(kind: transaction.kind, isTransfer: false, isPart: false)
        + environment.money.rounded(transaction.amountE4, currency: transaction.currency)
    }
    guard let transfer = item.movedBetweenAccounts else { return "" }
    return AccountHistory.amountText(transfer, accountIds: accountIds, money: environment.money)
  }
}

// Figma 59:27651 and 59:27681.
struct BankColumnsLayout: Layout {
  static let gap: CGFloat = 24  // Figma 59:27681.
  static let leadingWidth: CGFloat = 560  // Figma 59:27651.
  static let trailingWidth: CGFloat = 568  // Figma 59:27681.

  func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
    let width = proposal.width ?? (Self.leadingWidth + Self.trailingWidth + Self.gap)
    let sizes = measurements(width: width, subviews: subviews)
    let height =
      width >= ScreenColumns.twoFrom
      ? sizes.map(\.height).max() ?? 0
      : sizes.reduce(0) { $0 + $1.height } + AccountsMetrics.cardGap
    return CGSize(width: width, height: height)
  }

  func placeSubviews(
    in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()
  ) {
    let sizes = measurements(width: bounds.width, subviews: subviews)
    var x = bounds.minX
    var y = bounds.minY
    for (index, view) in subviews.enumerated() {
      view.place(
        at: CGPoint(x: x, y: y), anchor: .topLeading,
        proposal: ProposedViewSize(sizes[index]))
      if bounds.width >= ScreenColumns.twoFrom {
        x += sizes[index].width + Self.gap
      } else {
        y += sizes[index].height + AccountsMetrics.cardGap
      }
    }
  }

  private func measurements(width: CGFloat, subviews: Subviews) -> [CGSize] {
    let left = (width - Self.gap) * Self.leadingWidth / (Self.leadingWidth + Self.trailingWidth)
    return subviews.enumerated().map { index, view in
      let proposed =
        width >= ScreenColumns.twoFrom ? (index == 0 ? left : width - Self.gap - left) : width
      let height = view.sizeThatFits(ProposedViewSize(width: proposed, height: nil)).height
      return CGSize(width: proposed, height: height)
    }
  }
}
