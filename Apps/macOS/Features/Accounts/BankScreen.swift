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
      VStack(alignment: .leading, spacing: 14) {
        header
        AccountColumns {
          if let insurance {
            VStack(alignment: .leading, spacing: 5) {
              Text(verbatim: environment.language("accounts.screen.bankTotal", table: AccountText.table))
                .appFont(.system(size: 13)).secondaryInk()
              Text(verbatim: environment.money.rounded(insurance.totalRub))
                .appFont(.system(size: 34, weight: .semibold)).monospacedDigit()
            }
          }
          accountsCard
          if !creditCards.isEmpty {
            CreditCardDebtCards(lines: creditCards) { id in
              NotificationCenter.default.post(name: .openSidebarItem, object: SidebarItem.account(id))
            }
          }
          if let count = cardCount { CardCountCard(status: count) }
          if !forgotten.isEmpty { forgottenCard }
        } trailing: {
          ForEach(lines.map(\.account.id), id: \.self) { id in
            AccountConditionsBlock(accountId: id)
          }
          if let insurance { insuranceCard(insurance) }
          if let year = interestYear { InterestTaxCard(year: year) }
        } stacked: {
          accountsCard
          if let insurance { insuranceCard(insurance) }
          if let count = cardCount { CardCountCard(status: count) }
          if let year = interestYear { InterestTaxCard(year: year) }
          if !creditCards.isEmpty {
            CreditCardDebtCards(lines: creditCards) { id in
              NotificationCenter.default.post(name: .openSidebarItem, object: SidebarItem.account(id))
            }
          }
          ForEach(lines.map(\.account.id), id: \.self) { id in
            AccountConditionsBlock(accountId: id)
          }
          if !forgotten.isEmpty { forgottenCard }
        }
      }
      .padding(.horizontal, StyleMetrics.pageSide)
      .padding(.top, StyleMetrics.pageTop)
      .frame(maxWidth: .infinity, alignment: .leading)
    }
    .accessibilityIdentifier("bank.screen")
    .sheet(isPresented: $accountEditorOpen) {
      AccountEditor(previous: nil, defaultCurrency: environment.defaultCurrency, bank: bankId) { _ in
        accountEditorOpen = false
      }.handingOver(dependencies)
    }
    .sheet(isPresented: $feesOpen) { BankFeesSheet().handingOver(dependencies) }
    .sheet(isPresented: $forgottenOpen) { ForgottenMoneySheet().handingOver(dependencies) }
  }

  private var header: some View {
    HStack(alignment: .firstTextBaseline, spacing: 8) {
      Text(verbatim: name).appFont(.system(size: 22, weight: .bold)).accessibilityAddTraits(.isHeader)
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

  private func insuranceCard(_ bank: BankInsurance) -> some View {
    ComputedBlock(
      title: t("bank.insurance.title"), state: .ready(bank, at: environment.now()), retry: nil
    ) { bank in
      VStack(alignment: .leading, spacing: 4) {
        let words = BankText.insuranceLines(bank, environment)
        Label {
          Text(verbatim: words[0]).monospacedDigit().fixedSize(horizontal: false, vertical: true)
        } icon: {
          Image(systemName: bank.isOver ? "exclamationmark.shield" : "checkmark.shield")
        }
        .foregroundStyle(bank.isOver ? AnyShapeStyle(.orange) : AnyShapeStyle(.primary))
        Text(verbatim: words[1]).monospacedDigit()
        Text(verbatim: words[2]).appFont(.caption).secondaryInk()
      }
    }
    .accessibilityIdentifier("bank.insurance")
  }

  private var accountsCard: some View {
    ComputedBlock(
      title: t("bank.screen.accounts"), state: .ready(lines.count, at: environment.now()),
      retry: nil
    ) { _ in
      VStack(alignment: .leading, spacing: 6) {
        if lines.isEmpty {
          Text(verbatim: t("bank.screen.noAccounts")).secondaryInk()
        }
        ForEach(lines, id: \.account.id) { line in
          Button {
            NotificationCenter.default.post(
              name: .openSidebarItem, object: SidebarItem.account(line.account.id))
          } label: {
            HStack {
              Label(line.account.name, systemImage: AccountText.kindSymbol(line.account.kind))
              Spacer()
              Text(verbatim: line.totalRub.map { environment.money.rounded($0) } ?? "—")
                .monospacedDigit()
            }
          }
          .buttonStyle(.plain)
        }
      }
    }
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
