import Testing

@testable import CoreKit

@Suite("Debt categories")
struct DebtCategoryTests {
  @Test func instalmentTypeDoesNotRequirePurchaseTerms() {
    let debt = Debt(direction: .iOwe, type: .installment, name: "Synthetic instalment")
    #expect(debt.isInstalmentDebt)
    #expect(!debt.isInstalmentPlan)
  }

  @Test func purchaseInPartsIsAnInstalment() {
    let debt = Debt(
      direction: .iOwe, type: .loan, name: "Synthetic purchase", origin: .purchase, parts: 4)
    #expect(debt.isInstalmentDebt)
  }

  @Test func creditPurchaseWithoutPartsRemainsALoan() {
    let debt = Debt(
      direction: .iOwe, type: .loan, name: "Synthetic credit", origin: .purchase)
    #expect(!debt.isInstalmentDebt)
  }
}
