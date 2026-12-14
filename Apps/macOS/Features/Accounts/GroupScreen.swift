import AppCore
import SwiftUI

/// The screen of a group of accounts, or of «Всего» — every account of the summary: its
/// total, whether it counts in the summary, its accounts with their balances — a click opens
/// one —, what is planned for them, when an operation was last added, and their history.
struct GroupScreen: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.store) private var store
  @Dependency(\.compute) private var compute
  @Environment(\.dependencies) private var dependencies

  let scope: GroupScope
  /// The selection of the window, shared with Overview.
  let actions: OperationActions
  /// Opens the screen of an account of the group.
  let openAccount: (UUID) -> Void

  @State private var history: AccountHistory?
  @State private var sheet: Sheet?

  enum Sheet: Identifiable {
    case transfer(TransferForm)
    case edit(AccountGroup)

    var id: String {
      switch self {
      case .transfer(let form): "transfer.\(form.previous?.id.uuidString ?? "new")"
      case .edit(let group): "edit.\(group.id.uuidString)"
      }
    }
  }

  private func t(_ key: String) -> String { environment.language(key, table: AccountText.table) }

  private var section: GroupContent? {
    compute.snapshot.flatMap {
      scope.content(in: $0.planning.accounts.ordered(locale: environment.language.locale))
    }
  }

  private var accountIds: Set<UUID> { section?.accountIds ?? [] }

  var body: some View {
    AccountHistoryList(
      accountIds: accountIds, history: history, actions: actions,
      header: { header },
      editTransfer: { transfer, fee in
        sheet = .transfer(
          TransferForm(
            editing: transfer, fee: fee?.transaction.amountE4, calendar: environment.calendar))
      }
    )
    .task(id: HistoryKey(ids: accountIds, generation: compute.generation)) {
      await reload()
    }
    .sheet(item: $sheet) { sheet in
      sheetContent(sheet).handingOver(dependencies)
    }
  }

  private var header: some View {
    VStack(alignment: .leading, spacing: 14) {
      HStack(alignment: .firstTextBaseline, spacing: 8) {
        if let section {
          Text(verbatim: section.group?.name ?? t("accounts.screen.total"))
            .appFont(.system(size: 22, weight: .bold))
            .accessibilityAddTraits(.isHeader)
        }
        Spacer()
        if scope == .summary {
          Button(environment.language("operations.new", table: "Transactions")) {
            NotificationCenter.default.post(name: .focusEntryLine, object: nil)
          }
          .buttonStyle(.primaryAction)
          .accessibilityIdentifier("accounts.newOperation")
        } else {
          actionRow
        }
      }
      if let section {
        if scope == .summary {
          AccountColumns {
            summary(section)
            ForEach(Array(groupCards.enumerated()).filter { $0.offset % 2 == 1 }, id: \.offset) {
              _, group in
              accounts(group)
            }
          } trailing: {
            ForEach(Array(groupCards.enumerated()).filter { $0.offset % 2 == 0 }, id: \.offset) {
              _, group in
              accounts(group)
            }
          } stacked: {
            summary(section)
            ForEach(Array(groupCards.enumerated()), id: \.offset) { _, group in accounts(group) }
          }
          AccountsSummaryProjection(accountIds: section.accountIds)
          DisclosureGroup(t("accounts.screen.details")) {
            actionRow
            GroupPlanBlock(accountIds: section.accountIds)
            LastRecordCaption(history: history)
          }
        } else {
          AccountColumns {
            summary(section)
            recentOperation
          } trailing: {
            accounts(section)
            GroupPlanBlock(accountIds: section.accountIds)
          } stacked: {
            summary(section)
            recentOperation
            accounts(section)
            GroupPlanBlock(accountIds: section.accountIds)
          }
        }
      }
    }
    .padding(.vertical, 8)
  }

  private var recentOperation: some View {
    AccountRecentOperations(
      history: history, accountIds: accountIds, actions: actions, single: true
    ) { transfer, fee in
      sheet = .transfer(
        TransferForm(
          editing: transfer, fee: fee?.transaction.amountE4,
          calendar: environment.calendar))
    }
  }

  private var groupCards: [GroupContent] {
    (compute.snapshot?.planning.accounts.ordered(locale: environment.language.locale).sections ?? [])
      .map {
        GroupContent(
          group: $0.group, accounts: $0.accounts, inSummary: $0.inSummary,
          totalRub: $0.totalRub, withoutRate: $0.withoutRate)
      }
  }

  private var actionRow: some View {
    var buttons: [AccountActionRow.Action] = [
      .init(
        id: "group.transfer", title: t("accounts.transfer"), symbol: "arrow.left.arrow.right",
        run: {
          let first = section?.accounts.first?.account
          sheet = .transfer(
            TransferForm(
              from: first, accounts: AccountActions(environment: environment, store: store).all,
              day: environment.today))
        })
    ]
    if let group = section?.group {
      buttons.append(
        .init(
          id: "group.edit", title: t("accounts.screen.editGroup"), symbol: "pencil",
          run: { sheet = .edit(group) }))
    }
    return AccountActionRow(actions: Array(buttons.reversed())).disabled(section == nil)
  }

  /// The total on the hero and, for a group left out of the summary, what that means — in
  /// words and with its own symbol under the figure.
  private func summary(_ section: GroupContent) -> some View {
    var lines: [String] = []
    if !section.withoutRate.isEmpty {
      lines.append(
        environment.format(
          "sidebar.withoutRate", table: AccountText.table,
          section.withoutRate.map(\.code).joined(separator: ", ")))
    }
    if !section.inSummary { lines.append(t("group.screen.excluded")) }
    // The total holds money of a hidden account: said, never how much.
    if scope.isPartHidden(compute.snapshot?.coveredAccounts) {
      lines.append(environment.language("privacy.partHidden", table: "PrivacyScreens"))
    }
    return AccountBalanceHero(
      caption: section.group.map {
        environment.format("accounts.screen.group", table: AccountText.table, $0.name)
      } ?? t("accounts.screen.balance"),
      figure: section.totalRub.map { environment.money.rounded($0) } ?? "\u{2014}",
      lines: lines, figureIdentifier: "group.screen.hero.figure")
  }

  /// The accounts of the group with their balances; a click opens the account.
  private func accounts(_ section: GroupContent) -> some View {
    VStack(alignment: .leading, spacing: 10) {
      Text(
        verbatim: scope == .summary
          ? (section.group?.name ?? t("account.group.accounts")) : t("account.group.accounts")
      )
      .appFont(.system(size: 14, weight: .semibold))
      .accessibilityAddTraits(.isHeader)
      ForEach(section.accounts, id: \.account.id) { line in
        let figure = SidebarFigure.of(
          line, money: environment.money, words: t,
          withoutRate: {
            environment.format("sidebar.withoutRate", table: AccountText.table, $0)
          })
        Button {
          openAccount(line.account.id)
        } label: {
          HStack(spacing: 10) {
            Image(systemName: AccountText.kindSymbol(line.account.kind))
              .frame(width: 32, height: 32)
            VStack(alignment: .leading, spacing: 1) {
              Text(verbatim: line.account.name)
                .appFont(.system(size: 13, weight: .medium))
              Text(verbatim: t("account.kind.\(line.account.kind.rawValue)"))
                .appFont(.system(size: 11)).secondaryInk()
            }
            Spacer()
            VStack(alignment: .trailing, spacing: 0) {
              Text(verbatim: figure.main)
                .appFont(.system(size: 13, weight: .semibold))
                .monospacedDigit()
              if let caption = figure.caption {
                Text(verbatim: caption)
                  .appFont(.caption)
                  .secondaryInk()
              }
            }
            Image(systemName: "chevron.right")
              .appFont(.caption)
              .foregroundStyle(.tertiary)
              .accessibilityHidden(true)
          }
          .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help(figure.help ?? "")
      }
      if section.accounts.isEmpty {
        Text(verbatim: t("group.screen.noAccounts"))
          .secondaryInk()
      }
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .contentCard()
  }

  @ViewBuilder
  private func sheetContent(_ sheet: Sheet) -> some View {
    switch sheet {
    case .transfer(let form):
      TransferSheet(form: form) { _ in self.sheet = nil }
    case .edit(let group):
      AccountGroupEditor(previous: group) { _ in self.sheet = nil }
    }
  }

  private func reload() async {
    guard let snapshot = compute.snapshot,
      let built = await AccountHistoryBuilder.build(
        accountIds: accountIds, snapshot: snapshot, calendar: environment.calendar)
    else { return }
    history = built
    actions.keep(only: built.operationIds)
    actions.reloadDictionaries(from: snapshot.dataset)
  }
}
