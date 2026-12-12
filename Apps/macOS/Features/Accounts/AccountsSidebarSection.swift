import AppCore
import AppDatabase
import SwiftUI

/// The «Счета» part of the sidebar: under the sections, a block of the native list headed
/// «СЧЕТА» (no «+», no «Всего» row: Figma 5:35222), then the groups with
/// their totals and the accounts with their balances — in the order of every menu, the groups
/// left out of the summary last, each with `eye.slash` and «не в сводке». Content of a list,
/// never glass.
///
/// A click opens the screen of an account or of a group. The context menu of a row holds the
/// actions of the settings (`AccountActions`) and «Перевод…» and «Сверить…»; an account is
/// dragged to a new place. The sheets and questions hang on the list itself
/// (`accountsSidebarPresentations`).
struct AccountsSidebarSection: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.store) private var store
  @Dependency(\.compute) private var compute
  @Environment(\.appTheme) private var theme
  let model: AccountsSidebarModel
  @Binding var selection: SidebarItem
  /// The groups folded by their chevron, kept between launches as a habit of the window.
  @AppStorage(AccountsSidebarFold.key) private var foldedGroups = ""

  private var folded: Set<UUID> { AccountsSidebarFold.decode(foldedGroups) }

  private func t(_ key: String) -> String { environment.language(key, table: AccountText.table) }

  private var actions: AccountActions { AccountActions(environment: environment, store: store) }

  private var secondaryInk: Color { Color(theme.palette.sidebarSecondaryText) }

  /// «без курса: USD, KZT».
  private func withoutRate(_ codes: String) -> String {
    environment.format("sidebar.withoutRate", table: AccountText.table, codes)
  }

  /// The accounts as the last calculation has them, in the order of the interface language.
  private var snapshot: AccountsSnapshot? {
    compute.snapshot?.planning.accounts.ordered(locale: environment.language.locale)
  }

  var body: some View {
    let snapshot = self.snapshot
    // The menus are built from the data on screen, not read from the database row by row;
    // every action reads the database afresh when it is taken.
    let live = AccountRules.ordered(
      snapshot?.sections.flatMap(\.accounts).map(\.account) ?? [],
      locale: environment.language.locale)
    Section {
      // A native List section header is a noninteractive cell on macOS: controls placed in
      // it lose their actions. Keep this heading as an ordinary row so its menu stays usable.
      header(live: live, snapshot: snapshot)
        .selectionDisabled()
        .moveDisabled(true)
        .listRowSeparator(.hidden)
      if let snapshot, !snapshot.sections.isEmpty {
        let grouped = snapshot.sections.contains { $0.group != nil }
        ForEach(snapshot.sections, id: \.sidebarId) { section in
          if let group = section.group {
            groupRow(section, group)
          } else if grouped {
            // «БЕЗ ГРУППЫ»: the accounts of no group, named as a block once groups stand beside.
            noGroupHeader
          }
          if !(section.group.map { folded.contains($0.id) } ?? false) {
            ForEach(section.accounts, id: \.account.id) { line in
              accountRow(
                line, indented: section.group != nil, live: live,
                section: section.accounts.map(\.account.id), snapshot: snapshot)
            }
            .onMove { source, destination in
              move(in: section, from: source, to: destination)
            }
          }
        }
      }
      HiddenAccountsRow()
    }
  }

  // MARK: Header

  /// The block's name, as the design draws it: «СЧЕТА» alone, with no «+». What the «+» did is
  /// in its context menu (new account, group, transfer, reconciliation) and in Settings →
  /// Счета; what the «Всего» row did (0312) is a click on the name, and its figure is the
  /// tooltip.
  private func header(live: [PaymentMethod], snapshot: AccountsSnapshot?) -> some View {
    HStack(spacing: 4) {
      // «СЧЕТА»: 11 semibold in capitals, the secondary ink, as the design names a block.
      Text(verbatim: t("accounts.section.accounts"))
        .appFont(SidebarType.header)
        .textCase(.uppercase)
        .foregroundStyle(secondaryInk)
        .accessibilityAddTraits(.isHeader)
      Spacer()
    }
    // Figma 54:3051: 16 above, 4 below the name.
    .padding(.top, AccountsSidebarMetrics.headerTop - AccountsSidebarMetrics.rowVertical)
    .contentShape(.rect)
    .onTapGesture { selection = .allAccounts }
    .contextMenu { addActions(live: live) }
    .help(totalHelp(snapshot))
    .accessibilityElement(children: .ignore)
    .accessibilityLabel(Text(verbatim: t("accounts.section.accounts")))
    .accessibilityAddTraits(.isButton)
    .accessibilityHint(Text(verbatim: t("sidebar.totalHint")))
    .accessibilityAction { selection = .allAccounts }
    .accessibilityIdentifier("sidebar.accounts.header")
  }

  /// «Всего» of the accounts in the summary, in rubles at today's rates, for the tooltip.
  private func totalHelp(_ snapshot: AccountsSnapshot?) -> String {
    guard let snapshot, let total = snapshot.inSummaryTotalRub else {
      return t("sidebar.totalNotCounted")
    }
    var lines = [
      "\(t("sidebar.total")): \(environment.money.rounded(total))", t("sidebar.totalHint"),
    ]
    if !snapshot.inSummaryWithoutRate.isEmpty {
      lines.append(withoutRate(snapshot.inSummaryWithoutRate.map(\.code).joined(separator: ", ")))
    }
    return lines.joined(separator: "\n")
  }

  @ViewBuilder
  private func addActions(live: [PaymentMethod]) -> some View {
    Button(t("accounts.newAccount")) { model.sheet = .account(nil) }
    Button(t("accounts.newGroup")) { model.sheet = .group(nil) }
    Divider()
    Button(t("accounts.transfer")) { model.sheet = .transfer(newTransfer(from: nil)) }
      .disabled(live.isEmpty)
    Button(t("accounts.reconcile")) { environment.showsReconciliation = true }
    if environment.accountSetup == .later {
      Divider()
      Button(environment.language("onboarding.card.action", table: "Onboarding")) {
        AccountSetupRequest.shared.isRequested = true
      }
    }
  }

  // MARK: Rows

  /// «БЕЗ ГРУППЫ»: 11 semibold in capitals, the secondary ink, 12 above and 4 below.
  private var noGroupHeader: some View {
    Text(verbatim: environment.language("tree.noGroup", table: EntryLinks.table))
      .appFont(SidebarType.header)
      .textCase(.uppercase)
      .foregroundStyle(secondaryInk)
      .padding(.top, 12 - AccountsSidebarMetrics.rowVertical)
      .selectionDisabled()
      .moveDisabled(true)
      .accessibilityAddTraits(.isHeader)
  }

  /// «часть скрыта»: the figure above holds money of an account the owner hid. Never how much.
  private var partHiddenNote: some View { PartHiddenNote() }

  private func groupRow(_ section: AccountsSnapshot.Section, _ group: AccountGroup) -> some View {
    let isFolded = folded.contains(group.id)
    return HStack(alignment: .firstTextBaseline, spacing: AccountsSidebarMetrics.gap) {
      // The chevron folds the group, as drawn: 9 pt, before the name.
      Button {
        foldedGroups = AccountsSidebarFold.toggled(group.id, in: foldedGroups)
      } label: {
        Image(systemName: isFolded ? "chevron.right" : "chevron.down")
          .font(.system(size: 8, weight: .semibold))  // font-fixed: 9 pt chevron of a group
          .foregroundStyle(secondaryInk)
          .frame(width: AccountsSidebarMetrics.dot, height: AccountsSidebarMetrics.dot)
          .contentShape(.rect)
      }
      .buttonStyle(.plain)
      .accessibilityLabel(
        Text(
          verbatim: environment.language(
            isFolded ? "tree.expandAll" : "tree.collapseAll", table: EntryLinks.table)))
      VStack(alignment: .leading, spacing: 0) {
        Text(verbatim: group.name)
          .appFont(AccountsSidebarMetrics.groupName)
          .lineLimit(1)
        if !section.inSummary {
          // Left out of the summary: said in words, never by colour.
          Text(verbatim: t("sidebar.excluded"))
            .appFont(.caption)
            .foregroundStyle(secondaryInk)
        }
      }
      Spacer(minLength: 4)
      VStack(alignment: .trailing, spacing: 0) {
        Text(verbatim: section.totalRub.map { environment.money.rounded($0) } ?? "—")
          .appFont(AccountsSidebarMetrics.figure)
          .foregroundStyle(secondaryInk)
          .sidebarAmount()
        if compute.snapshot?.coveredAccounts?.isPartHidden(section) == true { partHiddenNote }
        if section.totalRub != nil, !section.withoutRate.isEmpty {
          // Money the total leaves out for want of a rate is named, not dropped in silence.
          Text(verbatim: withoutRate(section.withoutRate.map(\.code).joined(separator: ", ")))
            .appFont(.caption)
            .foregroundStyle(secondaryInk)
            .lineLimit(1)
        }
      }
    }
    .tag(SidebarItem.group(group.id))
    .contextMenu { groupMenu(group, holdsMain: section.accounts.contains { $0.account.isDefault }) }
    .foregroundStyle(theme.contentPrimary)
    .accessibilityElement(children: .combine)
    .accessibilityAddTraits(.isButton)
    .accessibilityAction { selection = .group(group.id) }
    .accessibilityAction(
      named: Text(
        verbatim: environment.language(
          isFolded ? "tree.expandAll" : "tree.collapseAll", table: EntryLinks.table))
    ) {
      foldedGroups = AccountsSidebarFold.toggled(group.id, in: foldedGroups)
    }
  }

  private func accountRow(
    _ line: AccountsSnapshot.AccountLine, indented: Bool, live: [PaymentMethod],
    section: [UUID], snapshot: AccountsSnapshot
  ) -> some View {
    let figure =
      line.account.isBorrowed
      ? borrowedFigure(line.account)
      : SidebarFigure.of(line, money: environment.money, words: t, withoutRate: withoutRate)
    return SidebarAccountRowBody(
      name: line.account.name,
      nameFont: indented
        ? AccountsSidebarMetrics.memberName : AccountsSidebarMetrics.looseName,
      dot: line.account.accountAccent.map { Color(WindowTint.markColor(for: $0, colors: theme)) }
        ?? Color.secondary,
      isMain: line.account.isDefault, main: figure.main, caption: nil,
      mainLabel: t("accounts.main")
    )
    .padding(.leading, indented ? AccountsSidebarMetrics.memberIndent : 0)
    .tag(SidebarItem.account(line.account.id))
    .moveDisabled(line.account.isDefault)
    .help([figure.help, figure.caption].compactMap { $0 }.joined(separator: "\n"))
    .contextMenu {
      accountMenu(line.account, live: live, section: section, snapshot: snapshot)
    }
    .foregroundStyle(theme.contentPrimary)
    .accessibilityElement(children: .combine)
    .accessibilityAddTraits(.isButton)
    .accessibilityAction { selection = .account(line.account.id) }
  }

  /// The row of someone else's card: what was spent with it this month, and whose card it is —
  /// never a balance or «не сверен».
  private func borrowedFigure(_ account: PaymentMethod) -> SidebarFigure {
    SidebarFigure.borrowed(account, snapshot: compute.snapshot, environment: environment)
  }

  // MARK: Menus

  @ViewBuilder
  private func accountMenu(
    _ account: PaymentMethod, live: [PaymentMethod], section: [UUID], snapshot: AccountsSnapshot
  ) -> some View {
    if account.isBorrowed {
      // Someone else's card: money moves only from it, as income, and there is nothing to count.
      Button(environment.language("borrowed.screen.transferHome", table: BorrowedCardText.table)) {
        model.sheet = .transfer(newTransfer(from: account))
      }
    } else {
      Button(t("accounts.transfer")) { model.sheet = .transfer(newTransfer(from: account)) }
      Button(t("accounts.reconcile")) { reconcile(account) }
    }
    Button(
      environment.format(
        "bank.screen.open", table: AccountText.table, bankName(of: account))
    ) {
      selection = .bank(BankLimits.bankKey(account))
    }
    Divider()
    Button(t("accounts.edit")) { model.sheet = .account(account) }
    if !account.isDefault {
      if !account.isBorrowed {
        Button(t("accounts.makeMain")) {
          model.perform(actions.makeMain(account.id), about: account)
        }
      }
      // Among the rows the account is shown with, as a drag moves it.
      let order = live.map(\.id)
      let main = live.first(where: \.isDefault)?.id
      Button(t("accounts.moveUp")) { step(account.id, by: -1, in: section) }
        .disabled(
          SidebarOrder.step(account.id, by: -1, in: section, main: main, ordered: order) == nil)
      Button(t("accounts.moveDown")) { step(account.id, by: 1, in: section) }
        .disabled(
          SidebarOrder.step(account.id, by: 1, in: section, main: main, ordered: order) == nil)
    }
    if live.contains(where: { $0.sort != 0 }) {
      Button(t("accounts.alphabetize")) { model.perform(actions.alphabetize()) }
    }
    // Another live account to merge into — for the main one, one in the summary, as
    // `AccountActions.mergeTargets` says.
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
    .requiresWritableBook()
  }

  /// The name of the bank an account is filed under; an account without one is its own bank.
  private func bankName(of account: PaymentMethod) -> String {
    compute.snapshot?.dataset.banks.first { $0.id == account.bankId }?.name ?? account.name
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
    .requiresWritableBook()
  }

  // MARK: Actions

  private var liveAccounts: [PaymentMethod] { actions.ordered(actions.all) }

  private func newTransfer(from account: PaymentMethod?) -> TransferForm {
    TransferForm(from: account, accounts: liveAccounts, day: environment.today)
  }

  /// «Сверить…»: the screen of the account, and the sheet of the reconciliation over it with
  /// that account's rows first.
  private func reconcile(_ account: PaymentMethod) {
    selection = .account(account.id)
    environment.focusedAccountId = account.id
    environment.showsReconciliation = true
  }

  /// «Выше» / «Ниже»: one row up or down among the rows of its section, carried over to the
  /// order of every list as a drag is.
  private func step(_ id: UUID, by offset: Int, in section: [UUID]) {
    let ordered = actions.ordered(actions.all)
    guard
      let move = SidebarOrder.step(
        id, by: offset, in: section, main: ordered.first(where: \.isDefault)?.id,
        ordered: ordered.map(\.id))
    else { return }
    model.perform(actions.reorder(from: move.source, to: move.destination))
  }

  /// A drag inside one section, carried over to the order of every list: the sections show
  /// the accounts in that order, only split by group.
  private func move(
    in section: AccountsSnapshot.Section, from source: IndexSet, to destination: Int
  ) {
    let ordered = actions.ordered(actions.all).map(\.id)
    guard
      let move = SidebarOrder.move(
        in: section.accounts.map(\.account.id), from: source, to: destination, ordered: ordered)
    else { return }
    model.perform(actions.reorder(from: move.source, to: move.destination))
  }
}

extension AccountsSnapshot.Section {
  /// The identity of a section in the sidebar: its group, or the accounts of no group.
  var sidebarId: String { group?.id.uuidString ?? "ungrouped" }
}

/// The figure a row of an account shows in the sidebar, rounded as Overview rounds: the
/// balance in its own currency with «≈ ₽» under it for another currency; for an account of
/// several currencies «≈ ₽» of them all, and each balance under it — with the currencies left
/// out of «≈ ₽» for want of a rate named, never dropped in silence.
struct SidebarFigure: Equatable {
  var main: String
  var caption: String?
  /// What the row says when the pointer rests on it: every balance, never rounded away, and
  /// the currencies «≈ ₽» leaves out.
  var help: String?
  /// «без курса: USD» — the currencies of «≈ ₽» of several that have no rate today.
  var missing: String?

  /// Someone else's card: «4,600 ₽ за месяц» — what was spent with it this month — over whose
  /// card it is; «—» while nothing is computed. `spentWords` puts the amount into words.
  @MainActor
  static func borrowed(
    spent: AmountE4?, badge: String, money: MoneyFormatter, spentWords: (String) -> String
  ) -> SidebarFigure {
    guard let spent else { return SidebarFigure(main: "—", caption: badge, help: badge) }
    let main = spentWords(money.rounded(spent))
    return SidebarFigure(main: main, caption: badge, help: "\(main)\n\(badge)")
  }

  /// `withoutRate` words the codes of the currencies left out: «без курса: USD, KZT».
  @MainActor
  static func of(
    _ line: AccountsSnapshot.AccountLine, money: MoneyFormatter, words: (String) -> String,
    withoutRate: (String) -> String
  ) -> SidebarFigure {
    // A currency the account does not hold shows only while money is on it.
    let keys = line.keys.filter { $0.isHeld || !($0.balance?.isZero ?? true) }
    let help = keys.map { key in
      key.balance.map { money.exact($0, currency: key.key.currency) }
        ?? "\(key.key.currency.code): \(words("sidebar.notCounted"))"
    }.joined(separator: "\n")
    guard keys.count > 1 else {
      guard let key = keys.first, let balance = key.balance else {
        return SidebarFigure(main: "—", caption: words("sidebar.notCounted"), help: help)
      }
      let main = money.rounded(balance, currency: key.key.currency)
      guard key.key.currency != .rub else { return SidebarFigure(main: main, help: help) }
      let caption = key.rub.map { "≈\u{00A0}\(money.rounded($0))" } ?? words("sidebar.noRate")
      return SidebarFigure(main: main, caption: caption, help: help)
    }
    let main = line.totalRub.map { "≈\u{00A0}\(money.rounded($0))" } ?? "—"
    let caption = keys.map { key in
      key.balance.map { money.rounded($0, currency: key.key.currency) }
        ?? "—\u{00A0}\(money.symbol(for: key.key.currency))"
    }.joined(separator: " · ")
    guard line.totalRub != nil, !line.withoutRate.isEmpty else {
      return SidebarFigure(main: main, caption: caption, help: help)
    }
    let missing = withoutRate(line.withoutRate.map(\.code).joined(separator: ", "))
    return SidebarFigure(
      main: main, caption: caption, help: [help, missing].joined(separator: "\n"),
      missing: missing)
  }
}

/// The order of the accounts as the sidebar shows it: the order of every list, split by group.
enum SidebarOrder {
  /// A drag inside one section — `section` lists its accounts in order — in the terms of
  /// `onMove` over the whole ordered list of live accounts; `nil` when nothing moves.
  static func move(
    in section: [UUID], from source: IndexSet, to destination: Int, ordered: [UUID]
  ) -> (source: IndexSet, destination: Int)? {
    let moved = source.compactMap { section.indices.contains($0) ? section[$0] : nil }
    let global = IndexSet(moved.compactMap { ordered.firstIndex(of: $0) })
    guard !global.isEmpty else { return nil }
    let target: Int
    if destination < section.count, let index = ordered.firstIndex(of: section[destination]) {
      target = index
    } else if let last = section.last, let index = ordered.firstIndex(of: last) {
      target = index + 1
    } else {
      return nil
    }
    return (global, target)
  }

  /// «Выше» / «Ниже»: `id` one row up (`offset` −1) or down (+1) among the rows of its
  /// `section`, in the terms of `onMove` over the whole ordered list; `nil` when there is no
  /// row to pass there, or the row above is the main account, which stays first.
  static func step(
    _ id: UUID, by offset: Int, in section: [UUID], main: UUID?, ordered: [UUID]
  ) -> (source: IndexSet, destination: Int)? {
    guard let index = section.firstIndex(of: id), id != main else { return nil }
    let target = index + offset
    guard section.indices.contains(target), section[target] != main else { return nil }
    return move(
      in: section, from: IndexSet([index]), to: offset < 0 ? target : target + 1,
      ordered: ordered)
  }
}

// MARK: - Sheets and questions

/// What the «Счета» part of the sidebar has opened over the window: an editor, a merge, the
/// hand-over of the main account, a transfer; a deletion waiting for its answer; a refusal.
@MainActor
@Observable
final class AccountsSidebarModel {
  enum Sheet: Identifiable {
    case account(PaymentMethod?)
    case group(AccountGroup?)
    case merge(PaymentMethod)
    /// The main account leaves — into the archive, or deleted — and another takes over.
    case handOver(PaymentMethod, deletes: Bool, candidates: [PaymentMethod], preselected: UUID?)
    case transfer(TransferForm)
    /// «В архив» on an account that still holds money: where each currency of it goes.
    case archiveMoney(PaymentMethod, newMain: UUID?)

    var id: String {
      switch self {
      case .account(let account): "account.\(account?.id.uuidString ?? "new")"
      case .group(let group): "group.\(group?.id.uuidString ?? "new")"
      case .merge(let account): "merge.\(account.id.uuidString)"
      case .handOver(let account, _, _, _): "handOver.\(account.id.uuidString)"
      case .transfer(let form): "transfer.\(form.previous?.id.uuidString ?? "new")"
      case .archiveMoney(let account, _): "archiveMoney.\(account.id.uuidString)"
      }
    }
  }

  /// A refusal and the account it was about, for the way on it offers.
  struct Refusal: Identifiable {
    let reason: AccountRefusal
    let account: PaymentMethod?
    let id = UUID()
  }

  var sheet: Sheet?
  var refusal: Refusal?
  /// The account the owner asked to delete, waiting for the answer.
  var deleting: PaymentMethod?
  /// The money counts put on it, which leaves every total with it.
  var deletingHeld: [HeldMoney] = []
  /// The group the owner asked to delete, waiting for the answer.
  var deletingGroup: AccountGroup?
  /// A write the database refused; the alert says so.
  var failed = false

  /// Says what came of an action. Returns whether it was done.
  @discardableResult
  func perform(_ outcome: AccountActionOutcome, about account: PaymentMethod? = nil) -> Bool {
    switch outcome {
    case .done: refusal = nil
    case .refused(let reason): refusal = Refusal(reason: reason, account: account)
    case .failed: failed = true
    }
    return outcome == .done
  }

  /// Into the archive; the main account first asks which one takes over. Money on it is asked
  /// about — where each currency goes — and moved with the archive in one step; a balance
  /// nobody knows keeps it out, and the refusal offers to count the account.
  func archive(_ account: PaymentMethod, newMain: UUID? = nil, actions: AccountActions) {
    Task {
      guard let books = await actions.books() else {
        failed = true
        return
      }
      let reason = actions.archiveRefusal(account, books: books)
      if account.isDefault, newMain == nil {
        if let reason, reason != .hasMoney {
          refusal = Refusal(reason: reason, account: account)
          return
        }
        let next = actions.successors(leaving: account.id, books: books)
        sheet = .handOver(
          account, deletes: false, candidates: next.all, preselected: next.preselected)
        return
      }
      if reason == .hasMoney {
        sheet = .archiveMoney(account, newMain: newMain)
        return
      }
      perform(actions.archive(account.id, newMain: newMain, books: books), about: account)
    }
  }

  /// Deleting: only an account nothing points at, asked first; the main account asks who takes
  /// over, which is the question of the deletion too.
  func askToDelete(_ account: PaymentMethod, actions: AccountActions) {
    guard let repository = actions.environment.accounts else { return }
    if let usage = try? repository.usage(of: account.id), usage.isUsed {
      refusal = Refusal(reason: .inUse(account.id, usage), account: account)
      return
    }
    guard let held = actions.heldMoney(on: [account.id]) else {
      failed = true
      return
    }
    guard account.isDefault, !account.archived else {
      deletingHeld = held
      deleting = account
      return
    }
    Task {
      guard let books = await actions.books() else {
        failed = true
        return
      }
      let next = actions.successors(leaving: account.id, books: books)
      sheet = .handOver(
        account, deletes: true, candidates: next.all, preselected: next.preselected)
    }
  }

  /// A group is asked about only when it can go: filed accounts, archived ones too, keep it.
  func askToDelete(_ group: AccountGroup, accounts: [PaymentMethod]) {
    guard !accounts.contains(where: { $0.groupId == group.id }) else {
      refusal = Refusal(reason: .groupInUse, account: nil)
      return
    }
    deletingGroup = group
  }
}

extension View {
  /// The sheets and questions of the «Счета» part of the sidebar, hung on the list.
  func accountsSidebarPresentations(
    _ model: AccountsSidebarModel, selection: Binding<SidebarItem>
  ) -> some View {
    modifier(AccountsSidebarPresentations(model: model, selection: selection))
  }
}

private struct AccountsSidebarPresentations: ViewModifier {
  @Dependency(\.environment) private var environment
  @Dependency(\.store) private var store
  @Environment(\.dependencies) private var dependencies
  @Bindable var model: AccountsSidebarModel
  @Binding var selection: SidebarItem

  private func t(_ key: String) -> String { environment.language(key, table: AccountText.table) }

  private var actions: AccountActions { AccountActions(environment: environment, store: store) }

  func body(content: Content) -> some View {
    content
      .sheet(item: $model.sheet) { sheet in
        sheetContent(sheet).handingOver(dependencies)
      }
      .alert(
        t("sidebar.refusal.title"),
        isPresented: Binding(
          get: { model.refusal != nil }, set: { if !$0 { model.refusal = nil } }),
        presenting: model.refusal
      ) { refusal in
        refusalButtons(refusal)
        Button(environment.language("action.ok"), role: .cancel) {}
      } message: { refusal in
        Text(verbatim: AccountText.message(refusal.reason, environment))
      }
      .confirmationDialog(
        model.deleting.map {
          environment.format("accounts.delete.titleOne", table: AccountText.table, $0.name)
        } ?? "",
        isPresented: Binding(
          get: { model.deleting != nil }, set: { if !$0 { model.deleting = nil } }),
        titleVisibility: .visible, presenting: model.deleting
      ) { account in
        Button(environment.language("action.delete"), role: .destructive) {
          model.deleting = nil
          model.perform(
            actions.delete([account.id], losingMoney: !model.deletingHeld.isEmpty),
            about: account)
        }
        Button(environment.language("action.cancel"), role: .cancel) {}
      } message: { _ in
        Text(verbatim: AccountText.deleteMessage(count: 1, held: model.deletingHeld, environment))
      }
      .confirmationDialog(
        model.deletingGroup.map {
          environment.format("accounts.deleteGroup.title", table: AccountText.table, $0.name)
        } ?? "",
        isPresented: Binding(
          get: { model.deletingGroup != nil }, set: { if !$0 { model.deletingGroup = nil } }),
        titleVisibility: .visible, presenting: model.deletingGroup
      ) { group in
        Button(environment.language("action.delete"), role: .destructive) {
          model.deletingGroup = nil
          model.perform(actions.deleteGroup(group.id))
        }
        Button(environment.language("action.cancel"), role: .cancel) {}
      } message: { _ in
        Text(verbatim: t("accounts.deleteGroup.message"))
      }
      .refusedWriteAlert($model.failed, environment)
  }

  /// The way on a refusal offers: money on an account to archive is transferred away or the
  /// account counted; an account in use is merged or archived; a name in the archive comes back.
  @ViewBuilder
  private func refusalButtons(_ refusal: AccountsSidebarModel.Refusal) -> some View {
    switch refusal.reason {
    case .hasMoney, .deletesWithMoney:
      if let account = refusal.account {
        Button(t("sidebar.moveBalance")) { moveBalance(of: account) }
      }
    case .balanceUnknown:
      if let account = refusal.account {
        Button(t("accounts.reconcile")) {
          selection = .account(account.id)
          environment.focusedAccountId = account.id
          environment.showsReconciliation = true
        }
      }
    case .inUse(let id, _):
      if let account = actions.all.first(where: { $0.id == id && !$0.archived }) {
        if !actions.mergeTargets(for: account).isEmpty {
          Button(t("accounts.mergeWith")) { model.sheet = .merge(account) }
        }
        Button(t("accounts.archive")) { model.archive(account, actions: actions) }
      }
    case .inArchive(let id):
      Button(t("account.refusal.restore")) { model.perform(actions.restore(id)) }
    default:
      EmptyView()
    }
  }

  /// «Перевести остаток…»: the transfer sheet with the money of the account in it — the
  /// currency that holds it and the whole of it —, read from the books as they are now.
  private func moveBalance(of account: PaymentMethod) {
    let actions = self.actions
    let day = environment.today
    Task {
      let books = await actions.books()
      model.sheet = .transfer(
        TransferForm(
          movingBalanceOf: account, balances: books?.balances ?? .empty,
          accounts: actions.ordered(actions.all), day: day))
    }
  }

  @ViewBuilder
  private func sheetContent(_ sheet: AccountsSidebarModel.Sheet) -> some View {
    switch sheet {
    case .account(let account):
      AccountEditor(previous: account, defaultCurrency: environment.defaultCurrency) { _ in
        model.sheet = nil
      }
    case .group(let group):
      AccountGroupEditor(previous: group) { _ in model.sheet = nil }
    case .merge(let account):
      AccountMergeSheet(
        source: account, targets: actions.mergeTargets(for: account), preselected: nil
      ) { _ in
        model.sheet = nil
      }
    case .handOver(let account, let deletes, let candidates, let preselected):
      MainHandOverSheet(
        leaving: account, candidates: candidates, preselected: preselected,
        confirmTitle: t(deletes ? "accounts.delete" : "accounts.archive"),
        note: deletes
          ? AccountText.deleteMessage(
            count: 1, held: actions.heldMoney(on: [account.id]) ?? [], environment)
          : nil,
        confirm: { next in
          model.sheet = nil
          if deletes {
            model.perform(
              actions.delete(
                [account.id], newMain: next,
                losingMoney: !(actions.heldMoney(on: [account.id]) ?? []).isEmpty),
              about: account)
          } else {
            model.archive(account, newMain: next, actions: actions)
          }
        },
        cancel: { model.sheet = nil })
    case .transfer(let form):
      TransferSheet(form: form) { _ in model.sheet = nil }
    case .archiveMoney(let account, let newMain):
      ArchivedMoneySheet(archiving: account, newMain: newMain) { _ in model.sheet = nil }
    }
  }
}

/// The block of accounts of the main sidebar as the design draws it (Mac 565:122722, «Счета»):
/// a group — its 9 pt chevron, the name 14 semibold, the total 12 in the secondary ink; an
/// account of a group — a 9 pt dot of its colour 18 further in, the name 13; an account of no
/// group — the dot and the name 14 medium; 9 between the parts.
extension View {
  /// A figure of the sidebar is one line and always whole: a long name beside it gives way, the
  /// figure never wraps its currency sign onto a second line.
  func sidebarAmount() -> some View {
    lineLimit(1).fixedSize(horizontal: true, vertical: false)
  }
}

/// The content of an account's row in the sidebar: the colour dot, the name and the figure with
/// its caption, at the right of the name or, when the name is too long for that, under it.
struct SidebarAccountRowBody: View {
  let name: String
  let nameFont: AppFont
  let dot: Color
  let isMain: Bool
  let main: String
  let caption: String?
  let mainLabel: String
  @Environment(\.appTheme) private var theme
  /// Secondary text of the sidebar in the theme's own ink: `.secondary` goes pale on a gradient.
  private var secondaryInk: Color { Color(theme.palette.sidebarSecondaryText) }

  var body: some View {
    // The figure goes beside the name while both fit on one line; a name too long for that
    // keeps its room and the figure drops under it, whole, instead of cutting either.
    ViewThatFits(in: .horizontal) {
      HStack(alignment: .firstTextBaseline, spacing: AccountsSidebarMetrics.gap) {
        nameLine(lines: 1)
        Spacer(minLength: 4)
        figure(alignment: .trailing)
      }
      VStack(alignment: .leading, spacing: 0) {
        nameLine(lines: 2)
        figure(alignment: .leading)
          .padding(.leading, AccountsSidebarMetrics.dot + AccountsSidebarMetrics.gap)
      }
    }
  }

  private func nameLine(lines: Int) -> some View {
    HStack(alignment: .firstTextBaseline, spacing: AccountsSidebarMetrics.gap) {
      // The colour of the account as a dot, grey when it has none; the name stands beside it.
      Circle()
        .fill(dot)
        .frame(width: AccountsSidebarMetrics.dot, height: AccountsSidebarMetrics.dot)
        .accessibilityHidden(true)
      Text(verbatim: name)
        .appFont(nameFont)
        .lineLimit(lines)
        // The main account is told in words to VoiceOver.
        .accessibilityValue(isMain ? Text(verbatim: mainLabel) : Text(verbatim: ""))
    }
  }

  private func figure(alignment: HorizontalAlignment) -> some View {
    VStack(alignment: alignment, spacing: 0) {
      Text(verbatim: main)
        .appFont(AccountsSidebarMetrics.figure)
        .foregroundStyle(secondaryInk)
        .sidebarAmount()
        .accessibilityIdentifier("sidebar.row.figure")
      if let caption {
        Text(verbatim: caption)
          .appFont(.caption)
          .monospacedDigit()
          .foregroundStyle(secondaryInk)
          .lineLimit(1)
      }
    }
  }
}

enum AccountsSidebarMetrics {
  static let dot: CGFloat = 9
  static let gap: CGFloat = 9
  static let memberIndent: CGFloat = 18
  static let rowVertical: CGFloat = 6
  /// The room above the name of a block, Figma 54:3051.
  static let headerTop: CGFloat = 16
  static let groupName = AppFont.system(size: 14, weight: .semibold)
  static let memberName = AppFont.system(size: 13, weight: .regular)
  static let looseName = AppFont.system(size: 14, weight: .medium)
  static let figure = AppFont.callout.monospacedDigit()
}

/// The groups folded in the main sidebar, kept as a habit of the window: ids, comma-separated.
enum AccountsSidebarFold {
  static let key = "sidebar.foldedGroups"

  static func decode(_ stored: String) -> Set<UUID> {
    Set(stored.split(separator: ",").compactMap { UUID(uuidString: String($0)) })
  }

  static func toggled(_ id: UUID, in stored: String) -> String {
    var ids = decode(stored)
    if ids.contains(id) { ids.remove(id) } else { ids.insert(id) }
    return ids.map(\.uuidString).sorted().joined(separator: ",")
  }
}
