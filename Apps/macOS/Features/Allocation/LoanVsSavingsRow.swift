import AppCore
import SwiftUI

/// What the hint «Выгоднее погасить кредит» is made of, read off the data on screen. A pure
/// function of the snapshot, so a test builds the very value the screen shows.
@MainActor
enum LoanVsSavingsInputs {
  static func hint(_ snapshot: DataSnapshot) -> LoanVsSavingsHint? {
    // Covered accounts stay out of both sides: the hint would otherwise print a rate or a name
    // of an account the owner hid.
    let hiding = snapshot.hiding
    let candidates = LadderSection.candidates(snapshot).filter { debt in
      if case .creditCard(let id) = debt.source { return !hiding.isHidden(id) }
      return true
    }
    guard !candidates.isEmpty else { return nil }
    var sources: [SavingsSource] = []
    for section in snapshot.planning.accounts.sections {
      for line in section.accounts {
        let account = line.account
        // Interest-bearing accounts: deposits, savings accounts and a cushion kept on one.
        guard !account.archived, !account.isCreditCard, !hiding.isHidden(account.id),
          let terms = account.interest
        else {
          continue
        }
        let rub = AmountE4.sum(line.keys.compactMap(\.rub).filter { $0.raw > 0 })
        sources.append(
          SavingsSource(
            id: account.id, name: account.name, ratePercent: terms.rate, balanceRub: rub))
      }
    }
    let inGrace = Set(
      snapshot.planning.creditCardStates.filter { $0.value.phase == .grace }.keys)
    return LoanVsSavings.hint(
      candidates: candidates, debts: snapshot.dataset.debts, cardsInGrace: inGrace,
      savings: sources, year: snapshot.today.year)
  }
}

/// «Выгоднее погасить кредит X: ставка A % против доходности сбережений B % после налога,
/// экономия ≈ N ₽ в год» and «Направить на погашение», which opens the payment form of that debt
/// with the sum filled in. Only a hint: nothing is moved by it, and the allocation and the
/// cushion stay as they are.
struct LoanVsSavingsRow: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.compute) private var compute
  @Environment(\.dependencies) private var dependencies
  @State private var paying: DebtSheet?

  var body: some View {
    if let snapshot = compute.snapshot, let hint = LoanVsSavingsInputs.hint(snapshot) {
      let money = environment.money
      VStack(alignment: .leading, spacing: 4) {
        Label {
          Text(
            verbatim: AllocationText.format(
              "allocation.loanHint", environment, hint.debt.name,
              percent(hint.loanRatePercent), percent(hint.savingsRatePercent),
              money.rounded(hint.yearlySavingRub))
          )
          .fixedSize(horizontal: false, vertical: true)
        } icon: {
          Image(systemName: "lightbulb")
        }
        .appFont(.callout)
        if case .debt(let id) = hint.debt.source,
          let debt = snapshot.dataset.debts.first(where: { $0.id == id })
        {
          Button(AllocationText.t("allocation.loanHint.pay", environment)) {
            paying = .repay(
              debt, amount: debt.currency == .rub ? hint.amountRub : nil, account: nil)
          }
          .buttonStyle(.bordered)
          .controlSize(.small)
          .accessibilityIdentifier("allocation.loanHint.pay")
        }
      }
      .accessibilityElement(children: .contain)
      .sheet(item: $paying) { sheet in
        DebtSheetView(sheet: sheet).handingOver(dependencies)
      }
    }
  }

  private func percent(_ value: Decimal) -> String {
    environment.money.percent(
      basisPoints: NSDecimalNumber(decimal: value * 100).intValue, fractionDigits: 2)
  }
}
