import AppCore
import SwiftUI

/// The screen of a bank (the tab of a bank): its accounts with their balances, the money of the
/// bank against the insurance limit, the credit cards in debt, the conditions the owner typed and
/// how far this month has used them, and the money nothing has moved on. A bank owns no money of
/// its own: every figure here is read from its accounts.
struct BankScreen: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.compute) private var compute
  @Environment(\.dependencies) private var dependencies
  @Environment(\.appTheme) private var theme

  let bankId: UUID
  @State private var feesOpen = false
  @State private var accountEditorOpen = false
  @State private var forgottenOpen = false

  private func t(_ key: String) -> String { BankText.t(key, environment) }

  private var name: String {
    guard let dataset = compute.snapshot?.dataset else { return "" }
    if let bank = dataset.banks.first(where: { $0.id == bankId }) { return bank.name }
    return dataset.paymentMethods.first { BankLimits.bankKey($0) == bankId }?.name ?? ""
  }

  /// The live accounts of the bank, as the sidebar orders them.
  private var lines: [AccountsSnapshot.AccountLine] {
    guard let accounts = compute.snapshot?.planning.accounts else { return [] }
    return accounts.sections.flatMap(\.accounts).filter {
      !$0.account.archived && BankLimits.bankKey($0.account) == bankId
    }
  }

  private var insurance: BankInsurance? { compute.snapshot?.planning.banks.insurance(of: bankId) }

  /// The tax on interest, where this bank has an account that earns it.
  private var interestYear: InterestTax.Year? {
    lines.contains { $0.account.interest != nil }
      ? compute.snapshot?.planning.banks.interestTax : nil
  }

  /// The card count across all banks, where this bank has a card of its own.
  private var cardCount: CardCountStatus? {
    let ids = Set(lines.map(\.account.id))
    guard let dataset = compute.snapshot?.dataset,
      dataset.cards.contains(where: { !$0.archived && ids.contains($0.accountId) })
    else { return nil }
    return compute.snapshot?.planning.banks.cardCount
  }

  private var creditCards: [CreditCardDebtLine] {
    guard let snapshot = compute.snapshot else { return [] }
    return CreditCardDebts.lines(
      states: snapshot.planning.creditCardStates, accounts: snapshot.planning.accounts,
      debts: snapshot.dataset.debts
    ).filter { $0.bankId == bankId }
  }

  private var forgotten: [ForgottenProduct] {
    let ids = Set(lines.map(\.account.id))
    return (compute.snapshot?.planning.banks.forgotten ?? []).filter { ids.contains($0.accountId) }
  }

  var body: some View {
    ScrollView {
      VStack(alignment: .leading, spacing: 5) {
        header
        BankColumnsLayout {
          leadingColumn
          trailingColumn
        }
        DisclosureGroup(environment.language("accounts.screen.details", table: AccountText.table)) {
          if !creditCards.isEmpty {
            CreditCardDebtCards(lines: creditCards) { openAccount($0) }
          }
          if let count = cardCount {
            CardCountCard(
              status: count,
              partHidden: compute.snapshot.map(BankHiddenPart.cards) ?? false)
          }
          if let year = interestYear {
            InterestTaxCard(
              year: year,
              partHidden: compute.snapshot.map(BankHiddenPart.interest) ?? false)
          }
          if !forgotten.isEmpty { forgottenCard }
          ForEach(lines.map(\.account.id), id: \.self) { id in
            AccountConditionsBlock(accountId: id)
          }
        }
        .padding(.top, AccountsMetrics.cardGap)
      }
      .padding(.horizontal, StyleMetrics.pageSide)
      .padding(.top, StyleMetrics.pageTop)
      .frame(maxWidth: .infinity, alignment: .leading)
    }
    .accessibilityIdentifier("bank.screen")
    .sheet(isPresented: $accountEditorOpen) {
      AccountEditor(previous: nil, defaultCurrency: environment.defaultCurrency, bank: bankId) {
        _ in
        accountEditorOpen = false
      }.handingOver(dependencies)
    }
    .sheet(isPresented: $feesOpen) { BankFeesSheet().handingOver(dependencies) }
    .sheet(isPresented: $forgottenOpen) { ForgottenMoneySheet().handingOver(dependencies) }
  }

  private var header: some View {
    HStack(alignment: .firstTextBaseline, spacing: 8) {
      Text(verbatim: name).appFont(.system(size: 22, weight: .bold)).accessibilityAddTraits(
        .isHeader)
      Spacer()
      Button(t("bank.fees.open")) { feesOpen = true }
        .buttonStyle(.quietAction)
        .accessibilityIdentifier("bank.fees.open")
      Button(environment.language("accounts.screen.addAccount", table: AccountText.table)) {
        accountEditorOpen = true
      }
      .buttonStyle(.primaryAction)
      .accessibilityIdentifier("bank.account.add")
    }
  }

  private var leadingColumn: some View {
    VStack(alignment: .leading, spacing: 0) {
      VStack(alignment: .leading, spacing: 2) {
        Text(verbatim: environment.language("accounts.screen.bankTotal", table: AccountText.table))
          .appFont(.system(size: 13)).foregroundStyle(theme.contentSecondary)
        Text(verbatim: insurance.map { environment.money.rounded($0.totalRub) } ?? "—")
          .appFont(.system(size: 34, weight: .semibold)).monospacedDigit()
      }.padding(.bottom, 7)
      sectionHeading(t("bank.screen.accounts"))
      accountRows
        .padding(.top, BankScreenMetrics.headingGap)
        .accessibilityIdentifier("bank.accounts")
      if !creditCards.isEmpty {
        sectionHeading(t("bank.screen.credit")).padding(.top, BankScreenMetrics.sectionGap)
        VStack(spacing: 0) {
          ForEach(creditCards) { card in
            Button {
              openAccount(card.accountId)
            } label: {
              bankRow(
                name: card.name,
                caption: environment.language("account.kind.card", table: AccountText.table),
                amount: "−" + environment.money.rounded(card.debtE4, currency: card.currency),
                symbol: "creditcard", negative: true)
            }.buttonStyle(.plain)
          }
        }.bankSurface(theme)
          .padding(.top, BankScreenMetrics.headingGap)
          .accessibilityIdentifier("bank.credit")
      }
    }
    .accessibilityIdentifier("bank.leading")
  }

  private var trailingColumn: some View {
    VStack(alignment: .leading, spacing: 0) {
      sectionHeading(t("bank.screen.conditions"))
      VStack(spacing: 0) {
        if conditionRows.isEmpty {
          Text(verbatim: t("bank.screen.noConditions"))
            .appFont(.system(size: 12)).foregroundStyle(theme.contentSecondary)
            .frame(maxWidth: .infinity, minHeight: BankScreenMetrics.rowHeight, alignment: .leading)
            .padding(.horizontal, BankScreenMetrics.rowHorizontal)
        }
        ForEach(Array(conditionRows.enumerated()), id: \.offset) { index, row in
          VStack(alignment: .leading, spacing: BankScreenMetrics.rowGap) {
            Text(verbatim: row.title).appFont(.system(size: 14, weight: .medium))
            Text(verbatim: row.detail).appFont(.system(size: 12))
              .foregroundStyle(theme.contentSecondary).monospacedDigit()
          }
          .frame(maxWidth: .infinity, minHeight: BankScreenMetrics.rowHeight, alignment: .leading)
          .padding(.horizontal, BankScreenMetrics.rowHorizontal)
          .overlay(alignment: .bottom) {
            if index < conditionRows.count - 1 {
              Rectangle().fill(theme.borderHairline).frame(height: 1).padding(
                .horizontal, BankScreenMetrics.rowHorizontal)
            }
          }
        }
      }.bankSurface(theme).padding(.top, BankScreenMetrics.headingGap)
        .accessibilityIdentifier("bank.conditions.summary")
      if let insurance {
        sectionHeading(t("bank.insurance.title")).padding(.top, BankScreenMetrics.sectionGap)
        VStack(alignment: .leading, spacing: BankScreenMetrics.rowGap) {
          let words = BankText.insuranceLines(insurance, environment)
          Text(verbatim: words[1]).appFont(.system(size: 14, weight: .medium))
            .foregroundStyle(insurance.isOver ? theme.statusNegative : theme.contentPrimary)
          Text(verbatim: words[2]).appFont(.system(size: 12)).foregroundStyle(
            theme.contentSecondary)
        }
        .monospacedDigit()
        .frame(maxWidth: .infinity, minHeight: BankScreenMetrics.rowHeight, alignment: .leading)
        .padding(.horizontal, BankScreenMetrics.rowHorizontal)
        .bankSurface(theme).padding(.top, BankScreenMetrics.headingGap)
        .accessibilityIdentifier("bank.insurance")
      }
    }
    .accessibilityIdentifier("bank.trailing")
  }

  private func sectionHeading(_ title: String) -> some View {
    Text(verbatim: title.uppercased())
      .appFont(.system(size: 11, weight: .semibold)).foregroundStyle(theme.contentSecondary)
      .accessibilityAddTraits(.isHeader)
  }

  private var nonDebtAccounts: [AccountsSnapshot.AccountLine] {
    let debts = Set(creditCards.map(\.accountId))
    return lines.filter { !debts.contains($0.account.id) }
  }

  private var accountRows: some View {
    VStack(spacing: 0) {
      if nonDebtAccounts.isEmpty {
        Text(verbatim: t("bank.screen.noAccounts")).secondaryInk().padding(15)
      }
      ForEach(Array(nonDebtAccounts.enumerated()), id: \.element.account.id) { index, line in
        Button {
          openAccount(line.account.id)
        } label: {
          bankRow(
            name: line.account.name,
            caption: environment.language(
              "account.kind.\(line.account.kind.rawValue)", table: AccountText.table),
            amount: line.totalRub.map { environment.money.rounded($0) } ?? "—",
            symbol: line.account.kind == .card ? "creditcard" : "wallet", negative: false)
        }
        .buttonStyle(.plain)
        .overlay(alignment: .bottom) {
          if index < nonDebtAccounts.count - 1 {
            Rectangle().fill(theme.borderHairline).frame(height: 1).padding(
              .horizontal, BankScreenMetrics.rowHorizontal)
          }
        }
      }
    }.bankSurface(theme)
  }

  private func bankRow(
    name: String, caption: String, amount: String, symbol: String, negative: Bool
  ) -> some View {
    HStack(spacing: BankScreenMetrics.iconGap) {
      Image(systemName: symbol).appFont(.system(size: 16))
        .foregroundStyle(theme.accentDefault).frame(width: 32, height: 32)
        .background(theme.accentTint, in: Circle()).accessibilityHidden(true)
      VStack(alignment: .leading, spacing: BankScreenMetrics.rowGap) {
        Text(verbatim: name).appFont(.system(size: 14, weight: .medium))
        Text(verbatim: caption).appFont(.system(size: 12)).foregroundStyle(theme.contentSecondary)
      }
      Spacer(minLength: 8)
      Text(verbatim: amount).appFont(.system(size: 14, weight: .semibold))
        .monospacedDigit().foregroundStyle(negative ? theme.statusNegative : theme.contentPrimary)
    }
    .padding(.horizontal, BankScreenMetrics.rowHorizontal)
    .frame(maxWidth: .infinity, minHeight: BankScreenMetrics.rowHeight)
    .contentShape(Rectangle())
  }

  private func openAccount(_ id: UUID) {
    NotificationCenter.default.post(name: .openSidebarItem, object: SidebarItem.account(id))
  }

  private struct ConditionRow {
    let title: String
    let detail: String
  }

  private var conditionRows: [ConditionRow] {
    guard let snapshot = compute.snapshot else { return [] }
    let report = snapshot.planning.banks
    var rows: [ConditionRow] = []
    for line in lines {
      let id = line.account.id
      for limit in report.limits(of: id) {
        rows.append(
          ConditionRow(
            title: BankText.kindName(limit.kind, environment),
            detail: BankText.limitLine(limit, environment)))
      }
      if let service = report.service(of: id) {
        rows.append(
          ConditionRow(
            title: t("bank.service.title"),
            detail: BankText.serviceLines(service, environment).joined(separator: " · ")))
      }
      if let conditions = snapshot.dataset.bankData.conditions(account: id),
        let minimum = conditions.minBalanceE4
      {
        let balance = line.keys.first { $0.key.currency == conditions.currency }?.balance
        rows.append(
          ConditionRow(
            title: t("bank.cond.minBalance"),
            detail: BankText.minBalanceLine(
              balanceE4: balance, minimumE4: minimum,
              currency: conditions.currency, environment)))
      }
    }
    return rows
  }

  private var forgottenCard: some View {
    ComputedBlock(
      title: t("bank.forgotten.title"), state: .ready(forgotten, at: environment.now()),
      retry: nil
    ) { list in
      ForgottenRows(products: list)
      Button(t("bank.forgotten.title") + "…") { forgottenOpen = true }
        .buttonStyle(.borderless)
    }
    .accessibilityIdentifier("bank.forgotten")
  }
}

private extension View {
  func bankSurface(_ theme: AppThemeColors) -> some View {
    background(theme.surfaceCard, in: .rect(cornerRadius: StyleMetrics.cardRadius))
      .overlay {
        RoundedRectangle(cornerRadius: StyleMetrics.cardRadius).strokeBorder(
          theme.borderCard, lineWidth: StyleMetrics.cardBorder)
      }
  }
}

enum BankScreenMetrics {
  static let rowHeight: CGFloat = 60  // Figma 59:27671.
  static let rowHorizontal: CGFloat = 15  // Figma 59:27652.
  static let rowGap: CGFloat = 3  // Figma 59:27657 and 59:27658.
  static let iconGap: CGFloat = 12  // Figma 59:27652 and 59:27657.
  static let sectionGap: CGFloat = 12  // Figma 59:27670.
  static let headingGap: CGFloat = 8  // Figma 59:27650 and 59:27651.
}
