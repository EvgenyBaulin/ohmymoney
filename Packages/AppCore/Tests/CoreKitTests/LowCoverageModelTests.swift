import Foundation
import Testing

@testable import CoreKit

private func storedPercent(_ e4: Int64) throws -> CashbackPercent {
  try #require(CashbackPercent(e4: e4))
}

@Suite("Saved what-if scenarios")
struct SavedScenarioModelTests {
  @Test func defaultsKeepTheCreationInstantAndDeletionIsReversible() throws {
    let created = Date(timeIntervalSince1970: 1_800_000_000)
    let scenario = Scenario(
      name: "Lower spending", specJSON: #"{"monthly":100}"#, createdAt: created)

    #expect(scenario.updatedAt == created)
    #expect(scenario.baselineJSON.isEmpty)
    #expect(!scenario.isDeleted)
    #expect(scenario.sort == 0)

    var deleted = scenario
    deleted.deletedAt = Date(timeIntervalSince1970: 1_800_086_400)
    #expect(deleted.isDeleted)
    deleted.deletedAt = nil
    #expect(!deleted.isDeleted)
  }

  @Test func explicitFieldsRoundTripWithoutChangingOpaqueJson() throws {
    let scenario = Scenario(
      id: try #require(UUID(uuidString: "00000000-0000-0000-0000-000000000101")),
      name: "Save more", sort: -2, specJSON: #"{"b":2,"a":1}"#,
      baselineJSON: #"{"balance":123}"#,
      createdAt: Date(timeIntervalSince1970: 1_700_000_000),
      updatedAt: Date(timeIntervalSince1970: 1_700_086_400),
      deletedAt: Date(timeIntervalSince1970: 1_700_172_800))

    let data = try JSONEncoder().encode(scenario)
    #expect(try JSONDecoder().decode(Scenario.self, from: data) == scenario)
    #expect(scenario.specJSON == #"{"b":2,"a":1}"#)
    #expect(scenario.baselineJSON == #"{"balance":123}"#)
  }
}

@Suite("Tax deduction kinds are constrained by storage context")
struct TaxDeductionKindModelTests {
  @Test func eachStorageContextAcceptsOnlyItsKinds() {
    #expect(
      TaxDeductionKind.partKinds == [
        .medical, .medicalExpensive, .education, .educationChild, .sport, .iis,
      ])
    #expect(TaxDeductionKind.debtKinds == [.mortgageInterest])
    #expect(TaxDeductionKind.accountKinds == [.iis])

    #expect(TaxDeductionKind.part("medical_expensive") == .medicalExpensive)
    #expect(TaxDeductionKind.part("mortgage_interest") == nil)
    #expect(TaxDeductionKind.part("future_kind") == nil)
    #expect(TaxDeductionKind.part(nil) == nil)
    #expect(TaxDeductionKind.debt("mortgage_interest") == .mortgageInterest)
    #expect(TaxDeductionKind.debt("iis") == nil)
    #expect(TaxDeductionKind.debt(nil) == nil)
    #expect(TaxDeductionKind.account("iis") == .iis)
    #expect(TaxDeductionKind.account("medical") == nil)
    #expect(TaxDeductionKind.account("future_kind") == nil)
  }

  @Test func onlyMedicalEducationAndSportShareTheSocialLimit() {
    #expect(TaxDeductionKind.medical.sharesSocialLimit)
    #expect(TaxDeductionKind.education.sharesSocialLimit)
    #expect(TaxDeductionKind.sport.sharesSocialLimit)
    #expect(!TaxDeductionKind.medicalExpensive.sharesSocialLimit)
    #expect(!TaxDeductionKind.educationChild.sharesSocialLimit)
    #expect(!TaxDeductionKind.iis.sharesSocialLimit)
    #expect(!TaxDeductionKind.mortgageInterest.sharesSocialLimit)
  }
}

@Suite("Foreign card terms are optional and preserved")
struct CardForeignTermsModelTests {
  @Test func emptyMeansNoTypedFeeAndEverySingleTermMakesItNonempty() throws {
    let percent = try #require(CashbackPercent(e4: 15_000))
    let fixed = Money(amount: AmountE4(whole: 5), currency: .usd)

    #expect(CardForeignTerms().isEmpty)
    #expect(CardForeignTerms(conversionFee: percent).isEmpty == false)
    #expect(CardForeignTerms(atmFeePercent: percent).isEmpty == false)
    #expect(CardForeignTerms(atmFeeFixed: fixed).isEmpty == false)
    #expect(
      CardForeignTerms(conversionFee: percent, atmFeePercent: percent, atmFeeFixed: fixed)
        .isEmpty == false)
  }

  @Test func termsRoundTripIncludingZeroAndForeignFixedCurrency() throws {
    let percentE4: Int64 = 25_000
    let terms = CardForeignTerms(
      conversionFee: .zero,
      atmFeePercent: try storedPercent(percentE4),
      atmFeeFixed: Money(amount: AmountE4(raw: 12_345), currency: .usd))
    let data = try JSONEncoder().encode(terms)

    #expect(try JSONDecoder().decode(CardForeignTerms.self, from: data) == terms)
    #expect(terms.conversionFee?.decimal == 0)
    #expect(terms.atmFeeFixed?.amount.raw == 12_345)
    #expect(terms.atmFeeFixed?.currency == .usd)
  }
}
