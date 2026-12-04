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

  @State private var banks: [UUID: String] = [:]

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
    .task(id: compute.generation) {
      banks = Dictionary(
        actions.banks.map { ($0.id, $0.name) }, uniquingKeysWith: { first, _ in first })
    }
  }

  // MARK: The cards

  private func addRow(live: [PaymentMethod]) -> some View {
    HStack {
      Spacer()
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
          .frame(width: 44, height: 44)
          .background(Color(theme.palette.surfaceCard), in: .circle)
          .overlay { Circle().strokeBorder(Color(theme.palette.borderCard), lineWidth: 0.5) }
          .accessibilityLabel(Text(verbatim: t("sidebar.add")))
      }
      .accessibilityIdentifier("sidebar.accounts.add")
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
    let color =
      account.accountAccent.map { Color(WindowTint.markColor(for: $0, colors: theme)) }
      ?? theme.accentDefault
    return Button {
      selection = .account(account.id)
    } label: {
      HStack(spacing: AccountCardsMetrics.rowGap) {
        RoundedRectangle(cornerRadius: AccountCardsMetrics.markRadius)
          .fill(color)
          .frame(width: AccountCardsMetrics.markSize, height: AccountCardsMetrics.markSize)
          .frame(width: AccountCardsMetrics.tileSize, height: AccountCardsMetrics.tileSize)
          .background(
            color.opacity(1 - AccountCardsMetrics.heroLabelOpacity),
            in: .rect(cornerRadius: AccountCardsMetrics.tileRadius)
          )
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
