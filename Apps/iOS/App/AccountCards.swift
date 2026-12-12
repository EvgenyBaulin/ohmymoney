import AppCore
import SwiftUI

/// Compact group cards keep the phone's account hierarchy visible without repeating the hero.
enum AccountCardsMetrics {
  static let cardGap: CGFloat = 14  // Figma 5:7268
  static let subtitleGap: CGFloat = 8  // Figma 5:7265
  static let captionSize: CGFloat = 12  // Figma 5:7265
  static let heroRadius: CGFloat = 26  // Figma 5:7269
  static let heroPadding: CGFloat = 18  // Figma 5:7269
  static let heroGap: CGFloat = 5  // Figma 5:7269
  static let heroSize: CGFloat = 32  // Figma 5:7269
  static let heroLabelOpacity = 0.8  // Figma 5:7269
  static let heroCaptionOpacity = 0.85  // Figma 5:7269
  static let groupRadius: CGFloat = 22  // Figma 5:7274
  static let groupPadding: CGFloat = 14  // Figma 5:7274
  static let borderWidth: CGFloat = 1  // Figma 5:7274
  static let rowGap: CGFloat = 10  // Figma 5:7274
  static let groupSize: CGFloat = 14  // Figma 5:7275
  static let headerGap: CGFloat = 8  // Figma 5:7275
  static let tileSize: CGFloat = 34  // Figma 5:7278
  static let tileRadius: CGFloat = 10  // Figma 5:7278
  static let markSize: CGFloat = 12  // Figma 5:7278
  static let markRadius: CGFloat = 6  // Figma 5:7278
  static let nameSize: CGFloat = 13  // Figma 5:7278
  static let detailSize: CGFloat = 11  // Figma 5:7278
  static let detailGap: CGFloat = 1  // Figma 5:7278
  static let touchHeight: CGFloat = 44  // Figma 5:7278, expanded hit area

  // The tablet's two columns of cards (Figma 5:77074).
  static let padHeroSize: CGFloat = 34  // Figma 5:77084
  static let padHeroFreeOpacity = 0.75  // Figma 5:77086
  /// The weight of the hero card against a row of a group card, to share the cards between the
  /// columns: the hero is about as tall as three rows.
  static let padHeroRows = 3  // Figma 5:77082
  /// The «+» of the header: 34 tall as the header's button row, 44 to touch.
  static let padMenuSize: CGFloat = 34  // Figma 5:77076
}

/// Which cards stand in which column of the tablet's page: the hero opens the left column, and
/// every next card goes under the shorter column (a row counts one, a heading one), the left one
/// when they are level — as the design lays «Накопления» under the hero and «Основные» and
/// «Не в сводке» in the right column.
enum PadAccountColumns {
  /// `rows` is the number of accounts of each group card, in order; the result holds the indexes
  /// of the cards of the left and the right column.
  static func deal(
    rows: [Int], heroRows: Int = AccountCardsMetrics.padHeroRows
  ) -> (
    left: [Int], right: [Int]
  ) {
    var left: [Int] = []
    var right: [Int] = []
    var leftHeight = heroRows
    var rightHeight = 0
    for (index, count) in rows.enumerated() {
      if leftHeight <= rightHeight {
        left.append(index)
        leftHeight += count + 1
      } else {
        right.append(index)
        rightHeight += count + 1
      }
    }
    return (left, right)
  }
}

/// The ordered snapshot is retained so grouping cannot reorder accounts.
enum AccountCardsOrder {
  static func accounts(in sections: [AccountsSnapshot.Section]) -> [AccountsSnapshot.AccountLine] {
    sections.flatMap(\.accounts)
  }
}

struct AccountCardsSection: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.store) private var store
  @Dependency(\.compute) private var compute
  @Environment(\.appTheme) private var theme
  let model: AccountsSidebarModel
  @Binding var selection: SidebarItem
  /// The tablet's page: the cards of the design on a page of their own, not rows of a list.
  var pad = false

  @State private var banks: [UUID: String] = [:]
  @State private var width: CGFloat = 0

  private func t(_ key: String) -> String { environment.language(key, table: AccountText.table) }
  private var actions: AccountActions { AccountActions(environment: environment, store: store) }

  private func withoutRate(_ codes: String) -> String {
    environment.format("sidebar.withoutRate", table: AccountText.table, codes)
  }

  private var snapshot: AccountsSnapshot? {
    compute.snapshot?.planning.accounts.ordered(locale: environment.language.locale)
  }

  var body: some View {
    let snapshot = self.snapshot
    let live = AccountRules.ordered(
      snapshot?.sections.flatMap(\.accounts).map(\.account) ?? [],
      locale: environment.language.locale)
    Group {
      if pad {
        padPage(snapshot, live: live)
      } else {
        Group {
          addRow(live: live)
          if let snapshot, !snapshot.sections.isEmpty {
            totalCard(snapshot)
            ForEach(snapshot.sections.filter(\.inSummary), id: \.sidebarId) { section in
              groupCard([section], live: live, snapshot: snapshot)
            }
            if !snapshot.excluded.isEmpty {
              groupCard(snapshot.excluded, live: live, snapshot: snapshot)
            }
          }
          HiddenAccountsRow()
        }
        .listRowBackground(Color.clear)
        .listRowSeparator(.hidden)
        .listRowInsets(
          EdgeInsets(
            top: AccountCardsMetrics.cardGap / 2, leading: PhoneMetrics.screenMargin,
            bottom: AccountCardsMetrics.cardGap / 2, trailing: PhoneMetrics.screenMargin)
        )
      }
    }
    .task(id: compute.generation) {
      banks = Dictionary(
        actions.banks.map { ($0.id, $0.name) }, uniquingKeysWith: { first, _ in first })
    }
  }

  // MARK: The tablet's page

  private func padPage(_ snapshot: AccountsSnapshot?, live: [PaymentMethod]) -> some View {
    SectionPage {
      VStack(alignment: .leading, spacing: SectionMetrics.headerToContent) {
        SectionHeader(
          title: t("accounts.section.accounts") + " \u{00B7} " + t("sidebar.total"),
          identifier: "accounts.title",
          primary: (
            environment.language("operations.new", table: "Transactions"),
            "accounts.newOperation",
            { NotificationCenter.default.post(name: .focusEntryLine, object: nil) }
          ),
          trailing: AnyView(addMenu(live: live, size: AccountCardsMetrics.padMenuSize)))
        if let snapshot, !snapshot.sections.isEmpty {
          padColumns(snapshot, live: live)
        }
        HiddenAccountsRow()
      }
      .measuredWidth($width)
    }
    .accessibilityIdentifier("accounts.pad")
  }

  @ViewBuilder
  private func padColumns(_ snapshot: AccountsSnapshot, live: [PaymentMethod]) -> some View {
    let groups: [[AccountsSnapshot.Section]] =
      snapshot.sections.filter(\.inSummary).map { [$0] }
      + (snapshot.excluded.isEmpty ? [] : [snapshot.excluded])
    let dealt = PadAccountColumns.deal(
      rows: groups.map { AccountCardsOrder.accounts(in: $0).count })
    let hero = padHero(snapshot)
    if CapitalLayout.columns(forContent: width, idiom: .pad) == 2 {
      let widths = CapitalLayout.columnWidths(forContent: width, idiom: .pad)
      HStack(alignment: .top, spacing: SectionMetrics.columnGap(.pad)) {
        VStack(alignment: .leading, spacing: SectionMetrics.stackGap) {
          hero
          padCards(groups, dealt.left, live, snapshot)
        }
        .frame(width: width > 0 ? widths.0 : nil, alignment: .topLeading)
        VStack(alignment: .leading, spacing: SectionMetrics.stackGap) {
          padCards(groups, dealt.right, live, snapshot)
        }
        .frame(width: width > 0 ? widths.1 : nil, alignment: .topLeading)
      }
    } else {
      VStack(alignment: .leading, spacing: SectionMetrics.stackGap) {
        hero
        padCards(groups, Array(groups.indices), live, snapshot)
      }
    }
  }

  private func padCards(
    _ groups: [[AccountsSnapshot.Section]], _ indexes: [Int], _ live: [PaymentMethod],
    _ snapshot: AccountsSnapshot
  ) -> some View {
    ForEach(indexes, id: \.self) { index in
      padGroupCard(groups[index], live: live, snapshot: snapshot)
    }
  }

  /// «Всего на счетах» as the design draws it on a tablet: a card of the page, not a gradient.
  private func padHero(_ snapshot: AccountsSnapshot) -> some View {
    let missing = snapshot.inSummaryWithoutRate
    let free = compute.snapshot.flatMap {
      PlanningView.freeFigures($0, picked: nil, environment)?.main.figure
    }
    let shape = RoundedRectangle(cornerRadius: SectionMetrics.cardRadius)
    return Button {
      selection = .allAccounts
    } label: {
      VStack(alignment: .leading, spacing: AccountCardsMetrics.heroGap) {
        Text(verbatim: t("accounts.summary.total"))
          .appFont(.system(size: AccountCardsMetrics.captionSize, weight: .medium))
          .opacity(AccountCardsMetrics.heroLabelOpacity)
        Text(verbatim: snapshot.inSummaryTotalRub.map { environment.money.rounded($0) } ?? "—")
          .appFont(
            .system(size: AccountCardsMetrics.padHeroSize, weight: .semibold).monospacedDigit()
          )
          .foregroundStyle(theme.contentPrimary)
          .lineLimit(1)
          .minimumScaleFactor(0.6)
        Text(
          verbatim: environment.format(
            "accounts.summary.currencies", table: AccountText.table, summaryCurrencies(snapshot))
        )
        .appFont(.system(size: AccountCardsMetrics.captionSize))
        .opacity(AccountCardsMetrics.heroCaptionOpacity)
        if compute.snapshot?.coveredAccounts?.partHidden == true {
          Text(verbatim: environment.language("privacy.partHidden", table: "PrivacyScreens"))
            .appFont(.system(size: AccountCardsMetrics.captionSize))
            .opacity(AccountCardsMetrics.heroCaptionOpacity)
        }
        if !missing.isEmpty {
          Text(verbatim: withoutRate(missing.map(\.code).joined(separator: ", ")))
            .appFont(.system(size: AccountCardsMetrics.captionSize))
            .opacity(AccountCardsMetrics.heroCaptionOpacity)
        }
        if let free {
          Text(
            verbatim: environment.language("why.free.main", table: "Overview") + " " + free
          )
          .appFont(.system(size: AccountCardsMetrics.detailSize))
          .opacity(AccountCardsMetrics.padHeroFreeOpacity)
        }
      }
      .foregroundStyle(theme.contentSecondary)
      .frame(maxWidth: .infinity, alignment: .leading)
      .padding(AccountCardsMetrics.heroPadding + SectionMetrics.cardEdge)
      .background(theme.surfaceCard, in: shape)
      .overlay {
        shape.strokeBorder(Color(theme.palette.borderCard), lineWidth: SectionMetrics.cardEdge)
      }
      .contentShape(shape)
    }
    .buttonStyle(.plain)
    .accessibilityElement(children: .combine)
    .accessibilityIdentifier("accounts.total")
  }

  /// A group of the page: its name and what it holds over the rows of its accounts, which carry
  /// the badge of their kind (the card, the cash, the account) as the design's rows do.
  private func padGroupCard(
    _ sections: [AccountsSnapshot.Section], live: [PaymentMethod], snapshot: AccountsSnapshot
  ) -> some View {
    let included = sections.first?.inSummary == true
    let lines = AccountCardsOrder.accounts(in: sections)
    let group = included ? sections.first?.group : nil
    let heading = padHeading(sections, included: included, lines: lines)
    return VStack(alignment: .leading, spacing: SectionMetrics.cardGap) {
      if let group {
        Button {
          selection = .group(group.id)
        } label: {
          heading.phoneTouchLabel(height: SectionMetrics.rowHeight(.pad))
        }
        .buttonStyle(.plain)
        .phoneTouchLayout(height: SectionMetrics.rowHeight(.pad))
        .contextMenu { groupMenu(group, holdsMain: lines.contains { $0.account.isDefault }) }
      } else {
        heading
      }
      ForEach(lines, id: \.account.id) { line in
        padRow(line, live: live, snapshot: snapshot)
      }
    }
    .sectionCard()
    .accessibilityIdentifier(
      "accounts.group.\(included ? sections.first?.group?.id.uuidString ?? "ungrouped" : "excluded")"
    )
  }

  private func padHeading(
    _ sections: [AccountsSnapshot.Section], included: Bool, lines: [AccountsSnapshot.AccountLine]
  ) -> some View {
    let section = sections.first
    let name =
      included
      ? (section?.group?.name ?? environment.language("tree.noGroup", table: EntryLinks.table))
      : Self.sentence(t("sidebar.excluded"))
    let total = included ? section?.totalRub.map { environment.money.rounded($0) } : nil
    return SectionCardHeader(
      title: name,
      caption: environment.format("accounts.group.count", table: AccountText.table, lines.count)
        + (total.map { " \u{00B7} \($0)" } ?? ""))
  }

  private func padRow(
    _ line: AccountsSnapshot.AccountLine, live: [PaymentMethod], snapshot: AccountsSnapshot
  ) -> some View {
    let account = line.account
    let figure =
      account.isBorrowed
      ? SidebarFigure.borrowed(account, snapshot: compute.snapshot, environment: environment)
      : SidebarFigure.of(line, money: environment.money, words: t, withoutRate: withoutRate)
    let negative = line.totalRub.map { $0 < .zero } ?? false
    let tint = Self.badgeTint(of: account, negative: negative, theme: theme)
    let design = LayoutIdiom.pad
    return Button {
      selection = .account(account.id)
    } label: {
      SectionRow(
        badge: SectionBadge(
          symbol: Self.badgeSymbol(of: account), tint: tint.ink, fill: tint.fill),
        title: account.name,
        detail: figure.caption
          ?? [account.bankId.flatMap { banks[$0] }, t(AccountText.kindKey(account.kind))]
          .compactMap { $0 }.joined(separator: " \u{00B7} "),
        figure: figure.main,
        figureInk: negative ? theme.statusNegative : theme.contentPrimary
      )
      .phoneTouchLabel(height: SectionMetrics.rowHeight(design))
    }
    .buttonStyle(.plain)
    .phoneTouchLayout(height: SectionMetrics.rowHeight(design))
    .contextMenu { accountMenu(account, live: live, snapshot: snapshot) }
  }

  /// The glyph of a row's badge: the card for a card, the wallet for cash and accounts.
  static func badgeSymbol(of account: PaymentMethod) -> String {
    account.kind == .card ? "creditcard" : "wallet.bifold"
  }

  /// The colours of a badge, by what the account is, never by its name: a debt red, the main
  /// card the accent, a card green, cash grey, an account green.
  static func badgeTint(
    of account: PaymentMethod, negative: Bool, theme: AppThemeColors
  ) -> (ink: Color, fill: Color) {
    if negative { return (theme.statusNegative, theme.statusNegativeTint) }
    if account.isDefault { return (theme.accentDefault, theme.accentTint) }
    switch account.kind {
    case .card: return (theme.chart2, theme.chart2Tint)
    case .cash: return (theme.contentSecondary, theme.contentSecondaryTint)
    case .account, .other: return (theme.statusPositive, theme.statusPositiveTint)
    }
  }

  // MARK: The cards

  private func addRow(live: [PaymentMethod]) -> some View {
    HStack {
      Spacer()
      addMenu(live: live, size: 44)
    }
  }

  private func addMenu(live: [PaymentMethod], size: CGFloat) -> some View {
    Group {
      Menu {
        Button(t("accounts.newAccount")) { model.sheet = .account(nil) }
        Button(t("accounts.newGroup")) { model.sheet = .group(nil) }
        Divider()
        Button(t("accounts.transfer")) { model.sheet = .transfer(newTransfer(from: nil)) }
          .disabled(live.isEmpty)
        Button(t("accounts.reconcile")) { environment.showsReconciliation = true }
      } label: {
        Image(systemName: "plus")
          .appFont(.title3)
          .frame(width: size, height: size)
          .background(Color(theme.palette.surfaceCard), in: .circle)
          .overlay { Circle().strokeBorder(Color(theme.palette.borderCard), lineWidth: 0.5) }
          .phoneTouchLabel(height: size, width: size)
          .accessibilityLabel(Text(verbatim: t("sidebar.add")))
      }
      .phoneTouchLayout(height: size, width: size)
      .accessibilityIdentifier("sidebar.accounts.add")
    }
  }

  /// The sum the book can spend now, as the planning screen figures it (Figma 5:7273).
  private var freeNow: String? {
    compute.snapshot.flatMap {
      PlanningView.freeFigures($0, picked: nil, environment)?.main.figure
    }
  }

  private func totalCard(_ snapshot: AccountsSnapshot) -> some View {
    let missing = snapshot.inSummaryWithoutRate
    return VStack(alignment: .leading, spacing: AccountCardsMetrics.heroGap) {
      Text(verbatim: t("accounts.summary.total"))
        .appFont(.system(size: AccountCardsMetrics.captionSize, weight: .medium))
        .opacity(AccountCardsMetrics.heroLabelOpacity)
      Text(verbatim: snapshot.inSummaryTotalRub.map { environment.money.rounded($0) } ?? "—")
        .appFont(.system(size: AccountCardsMetrics.heroSize, weight: .bold).monospacedDigit())
        .lineLimit(1)
        .minimumScaleFactor(0.6)
      Text(
        verbatim: environment.format(
          "accounts.summary.currencies", table: AccountText.table,
          summaryCurrencies(snapshot))
      )
      .appFont(.system(size: AccountCardsMetrics.captionSize))
      .opacity(AccountCardsMetrics.heroCaptionOpacity)
      if compute.snapshot?.coveredAccounts?.partHidden == true {
        Text(verbatim: environment.language("privacy.partHidden", table: "PrivacyScreens"))
          .appFont(.system(size: AccountCardsMetrics.captionSize))
          .opacity(AccountCardsMetrics.heroCaptionOpacity)
      }
      if !missing.isEmpty {
        Text(verbatim: withoutRate(missing.map(\.code).joined(separator: ", ")))
          .appFont(.system(size: AccountCardsMetrics.captionSize))
          .opacity(AccountCardsMetrics.heroCaptionOpacity)
      }
      if let free = freeNow {
        Text(verbatim: environment.language("why.free.main", table: "Overview") + " " + free)
          .appFont(.system(size: AccountCardsMetrics.detailSize))
          .opacity(AccountCardsMetrics.padHeroFreeOpacity)
      }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .foregroundStyle(Color(theme.palette.heroText))
    .padding(AccountCardsMetrics.heroPadding)
    .background(
      LinearGradient(
        colors: [theme.heroStart, theme.heroEnd], startPoint: .leading, endPoint: .trailing),
      in: .rect(cornerRadius: AccountCardsMetrics.heroRadius)
    )
    .onTapGesture { selection = .allAccounts }
    .tag(SidebarItem.allAccounts)
    .accessibilityElement(children: .combine)
    .accessibilityIdentifier("sidebar.accounts.total")
    .background { Color.clear.accessibilityIdentifier("accounts.total") }
  }

  private func summaryCurrencies(_ snapshot: AccountsSnapshot) -> String {
    var seen = Set<CurrencyCode>()
    return snapshot.sections.filter(\.inSummary).flatMap(\.accounts).flatMap(\.keys)
      .map(\.key.currency).filter { seen.insert($0).inserted }
      .map { environment.money.symbol(for: $0) }.joined(separator: ", ")
  }

  private func groupCard(
    _ sections: [AccountsSnapshot.Section], live: [PaymentMethod], snapshot: AccountsSnapshot
  ) -> some View {
    let lines = AccountCardsOrder.accounts(in: sections)
    let included = sections.first?.inSummary == true
    // A row's 44 pt hit area already holds the design's 34 pt tile and the 10 between rows.
    return VStack(spacing: 0) {
      if !included {
        groupHeading(Self.sentence(t("sidebar.excluded")), count: lines.count, total: nil)
      }
      ForEach(sections, id: \.sidebarId) { section in
        if let group = section.group {
          Button {
            selection = .group(group.id)
          } label: {
            groupHeading(
              group.name, count: section.accounts.count,
              total: included ? section.totalRub.map { environment.money.rounded($0) } : nil)
          }
          .buttonStyle(.plain)
          .tag(SidebarItem.group(group.id))
          .contextMenu {
            groupMenu(group, holdsMain: section.accounts.contains { $0.account.isDefault })
          }
        } else if included {
          groupHeading(
            included
              ? environment.language("tree.noGroup", table: EntryLinks.table)
              : Self.sentence(t("sidebar.excluded")), count: lines.count,
            total: included ? section.totalRub.map { environment.money.rounded($0) } : nil
          )
          .onTapGesture {
            if let group = section.group { selection = .group(group.id) }
          }
          .contextMenu {
            if let group = section.group { groupMenu(group, holdsMain: false) }
          }
        }
        ForEach(AccountCardsOrder.accounts(in: [section]), id: \.account.id) { line in
          accountCard(line, live: live, snapshot: snapshot)
        }
      }
    }
    .padding(.horizontal, AccountCardsMetrics.groupPadding)
    // The rows' hit areas reach half the gap past their tiles: the padding gives that back.
    .padding(
      .vertical,
      AccountCardsMetrics.groupPadding
        - (AccountCardsMetrics.touchHeight - AccountCardsMetrics.tileSize) / 2
    )
    .background(theme.surfaceCard, in: .rect(cornerRadius: AccountCardsMetrics.groupRadius))
    .overlay {
      RoundedRectangle(cornerRadius: AccountCardsMetrics.groupRadius)
        .strokeBorder(Color(theme.palette.borderCard), lineWidth: AccountCardsMetrics.borderWidth)
    }
    .accessibilityIdentifier(
      "accounts.group.\(included ? sections.first?.group?.id.uuidString ?? "ungrouped" : "excluded")"
    )
  }

  /// «не в сводке» as a heading: only the first letter up, as the design writes it.
  private static func sentence(_ text: String) -> String {
    text.prefix(1).localizedUppercase + text.dropFirst()
  }

  private func groupHeading(_ name: String, count: Int, total: String?) -> some View {
    HStack(spacing: AccountCardsMetrics.headerGap) {
      Text(verbatim: name)
        .appFont(.system(size: AccountCardsMetrics.groupSize, weight: .semibold))
        .foregroundStyle(theme.contentPrimary)
      Spacer(minLength: AccountCardsMetrics.headerGap)
      Text(
        verbatim: environment.format("accounts.group.count", table: AccountText.table, count)
          + (total.map { " · \($0)" } ?? "")
      )
      .appFont(.system(size: AccountCardsMetrics.captionSize))
      .foregroundStyle(theme.contentSecondary)
    }
    .frame(minHeight: AccountCardsMetrics.touchHeight)
    .contentShape(Rectangle())
  }

  private func accountCard(
    _ line: AccountsSnapshot.AccountLine, live: [PaymentMethod], snapshot: AccountsSnapshot
  ) -> some View {
    let account = line.account
    let figure =
      account.isBorrowed
      ? SidebarFigure.borrowed(account, snapshot: compute.snapshot, environment: environment)
      : SidebarFigure.of(line, money: environment.money, words: t, withoutRate: withoutRate)
    // A colour the owner chose for the account wins; otherwise the plate follows what the account
    // is, as the design's rows do (Figma 5:7279, 5:7286, 5:7293).
    let kindTint = Self.badgeTint(
      of: account, negative: line.totalRub.map { $0 < .zero } ?? false, theme: theme)
    let chosen = account.accountAccent.map { Color(WindowTint.markColor(for: $0, colors: theme)) }
    let color = chosen ?? kindTint.ink
    let plate = chosen.map { $0.opacity(1 - AccountCardsMetrics.heroLabelOpacity) } ?? kindTint.fill
    return Button {
      selection = .account(account.id)
    } label: {
      HStack(spacing: AccountCardsMetrics.rowGap) {
        RoundedRectangle(cornerRadius: AccountCardsMetrics.markRadius)
          .fill(color)
          .frame(width: AccountCardsMetrics.markSize, height: AccountCardsMetrics.markSize)
          .frame(width: AccountCardsMetrics.tileSize, height: AccountCardsMetrics.tileSize)
          .background(plate, in: .rect(cornerRadius: AccountCardsMetrics.tileRadius))
          .accessibilityHidden(true)
        VStack(alignment: .leading, spacing: AccountCardsMetrics.detailGap) {
          Text(verbatim: account.name)
            .appFont(.system(size: AccountCardsMetrics.nameSize, weight: .medium))
          Text(
            verbatim: figure.caption
              ?? [
                account.bankId.flatMap { banks[$0] },
                t(AccountText.kindKey(account.kind)),
              ].compactMap { $0 }.joined(separator: " · ")
          )
          .appFont(.system(size: AccountCardsMetrics.detailSize))
          .foregroundStyle(theme.contentSecondary)
        }
        Spacer(minLength: AccountCardsMetrics.headerGap)
        Text(verbatim: figure.main)
          .appFont(.system(size: AccountCardsMetrics.nameSize, weight: .semibold).monospacedDigit())
          .foregroundStyle(
            (line.totalRub.map { $0 < .zero } ?? false)
              ? theme.statusNegative : theme.contentPrimary)
      }
      .foregroundStyle(theme.contentPrimary)
      .frame(minHeight: AccountCardsMetrics.touchHeight)
      .contentShape(Rectangle())
    }
    .buttonStyle(.plain)
    .tag(SidebarItem.account(account.id))
    .contextMenu { accountMenu(account, live: live, snapshot: snapshot) }
    .accessibilityElement(children: .combine)
  }

  /// «Сбер · Основная карта»: the bank and the account, or the account alone when it is named
  /// the same as its bank.
  private func title(of account: PaymentMethod) -> String {
    guard let bank = account.bankId.flatMap({ banks[$0] }), bank != account.name else {
      return account.name
    }
    return "\(bank) \u{00B7} \(account.name)"
  }

  /// «сверено сегодня» / «сверено 20 октября» — the latest count of any currency of the
  /// account —, or «не сверен».
  private func countedCaption(_ line: AccountsSnapshot.AccountLine) -> String {
    // Someone else's card is never counted, and never «не сверен».
    if line.account.isBorrowed {
      return environment.language("borrowed.screen.spentMonth", table: BorrowedCardText.table)
    }
    guard let latest = line.keys.compactMap(\.anchorAt).max() else {
      return t("sidebar.notCounted")
    }
    let day = environment.calendar.day(of: latest)
    let text =
      day == environment.today
      ? environment.language("common.today").lowercased() : environment.dates.longDay(day)
    return environment.format("account.screen.countedAt", table: AccountText.table, text)
  }

  // MARK: Menus

  @ViewBuilder
  private func accountMenu(
    _ account: PaymentMethod, live: [PaymentMethod], snapshot: AccountsSnapshot
  ) -> some View {
    if account.isBorrowed {
      // Someone else's card: money moves only from it, as income, and there is nothing to count.
      Button(environment.language("borrowed.screen.transferHome", table: BorrowedCardText.table)) {
        model.sheet = .transfer(newTransfer(from: account))
      }
    } else {
      Button(t("accounts.transfer")) { model.sheet = .transfer(newTransfer(from: account)) }
      Button(t("accounts.reconcile")) {
        selection = .account(account.id)
        environment.focusedAccountId = account.id
        environment.showsReconciliation = true
      }
    }
    Divider()
    Button(t("accounts.edit")) { model.sheet = .account(account) }
    if !account.isDefault, !account.isBorrowed {
      Button(t("accounts.makeMain")) { model.perform(actions.makeMain(account.id), about: account) }
    }
    if live.contains(where: {
      $0.id != account.id && !(account.isDefault && !snapshot.isInSummary($0.id))
    }) {
      Button(t("accounts.mergeWith")) { model.sheet = .merge(account) }
    }
    Divider()
    Button(t("accounts.archive")) { model.archive(account, actions: actions) }
    Button(t("accounts.delete"), role: .destructive) {
      model.askToDelete(account, actions: actions)
    }
  }

  @ViewBuilder
  private func groupMenu(_ group: AccountGroup, holdsMain: Bool) -> some View {
    Button(t("accounts.edit")) { model.sheet = .group(group) }
    if group.inSummary {
      Button(t("sidebar.excludeFromSummary")) {
        model.perform(actions.setInSummary(group.id, false))
      }
      .disabled(holdsMain)
    } else {
      Button(t("sidebar.includeInSummary")) { model.perform(actions.setInSummary(group.id, true)) }
    }
    Divider()
    Button(t("accounts.archive")) { model.perform(actions.archiveGroup(group.id)) }
    Button(t("accounts.delete"), role: .destructive) {
      model.askToDelete(group, accounts: actions.all)
    }
  }

  private func newTransfer(from account: PaymentMethod?) -> TransferForm {
    TransferForm(from: account, accounts: actions.ordered(actions.all), day: environment.today)
  }
}
