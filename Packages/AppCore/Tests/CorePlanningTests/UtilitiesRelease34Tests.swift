import CoreAnalytics
import CoreKit
import CorePlanning
import Foundation
import Testing

@Suite("Utilities: corrections, currencies and planning templates")
struct UtilitiesRelease34Tests {
  private let day = DateOnly(year: 2026, month: 11, day: 20)

  @Test func aTypoDoesNotBecomeTheBaselineOfTheNextInput() {
    let meter = UtilityMeter(name: "Synthetic water", kind: .coldWater)
    let readings = [1_000, 100].enumerated().map { index, value in
      UtilityReading(
        meterId: meter.id, day: day.adding(days: index),
        valueE4: AmountE4(whole: Int64(value)), recordedAt: CalendarContext.utc.noon(of: day))
    }
    #expect(
      UtilityUsage.isBelowLast(
        AmountE4(whole: 110), restart: false, readings: readings, of: meter))
    #expect(
      !UtilityUsage.isBelowLast(
        AmountE4(whole: 110), restart: true, readings: readings, of: meter))
  }

  @Test func aBackdatedInputIsComparedWithItsOwnPredecessor() {
    let meter = UtilityMeter(name: "Synthetic water", kind: .coldWater)
    let readings = [100, 200].enumerated().map { index, value in
      UtilityReading(
        meterId: meter.id, day: day.adding(days: index * 10),
        valueE4: AmountE4(whole: Int64(value)), recordedAt: CalendarContext.utc.noon(of: day))
    }
    #expect(
      !UtilityUsage.isBelowLast(
        AmountE4(whole: 150), restart: false, readings: readings, of: meter,
        on: day.adding(days: 5)))
    #expect(
      UtilityUsage.isBelowLast(
        AmountE4(whole: 90), restart: false, readings: readings, of: meter,
        on: day.adding(days: 5)))
  }

  @Test func aReplacementBecomesTheBaselineForLaterInput() {
    let meter = UtilityMeter(name: "Synthetic water", kind: .coldWater)
    let readings = [
      UtilityReading(
        meterId: meter.id, day: day, valueE4: AmountE4(whole: 1_000),
        recordedAt: CalendarContext.utc.noon(of: day)),
      UtilityReading(
        meterId: meter.id, day: day.adding(days: 1), valueE4: AmountE4(whole: 3),
        restart: true, recordedAt: CalendarContext.utc.noon(of: day)),
    ]
    #expect(
      !UtilityUsage.isBelowLast(
        AmountE4(whole: 4), restart: false, readings: readings, of: meter))
  }

  @Test func aBillTotalOutsideStoredRangeIsUnknown() {
    let bills = (0..<2).map { _ in
      UtilityBill(
        provider: "Synthetic", period: day.monthKey,
        totalE4: AmountE4(raw: Int64.max), recordedAt: CalendarContext.utc.noon(of: day))
    }
    #expect(UtilityBills.compare(bills, provider: "Synthetic", month: day.monthKey).current == nil)
  }

  @Test func aFloatingUtilityBillAlreadyHasARange() {
    let payment = ScheduledPayment(
      name: "Synthetic utility", kind: .bill,
      amountE4: AmountE4(whole: 4_000), day: 25, nextDate: day)
    let terms = SubscriptionTerms(paymentId: payment.id, floating: true, tolerancePercent: 10)
    let band = FloatingAmount.band(payment: payment, terms: terms, history: [])
    #expect(band.low == AmountE4(whole: 3_600))
    #expect(band.high == AmountE4(whole: 4_400))
    #expect(FloatingAmount.isNormal(AmountE4(whole: 4_300), band: band))
    #expect(!FloatingAmount.isNormal(AmountE4(whole: 4_401), band: band))
  }

  @Test func aTemplateKeepsTheEnteredRubleAmountAndAccount() {
    let account = UUID()
    let draft = ScheduledPayment(
      name: "Synthetic draft", amountE4: AmountE4(whole: 2_500),
      paymentMethodId: account, freq: .monthly, day: 20, nextDate: day, endDate: day)
    let payment = ScheduledPaymentTemplates.propertyTax(
      name: "Synthetic tax", today: day, prefilling: draft)
    #expect(payment.id == draft.id)
    #expect(payment.amountE4 == draft.amountE4)
    #expect(payment.paymentMethodId == account)
    #expect(payment.endDate == nil)
    #expect(payment.freq == .yearly)
    #expect(payment.month == 12)
    #expect(payment.nextDate == DateOnly(year: day.year, month: 12, day: 1))
  }

  @Test func aTemplateNeverRelabelsAForeignAmountAsRubles() {
    let draft = ScheduledPayment(
      name: "Synthetic draft", amountE4: AmountE4(whole: 100),
      currency: .usd)
    let payment = ScheduledPaymentTemplates.propertyTax(
      name: "Synthetic tax", today: day, prefilling: draft)
    #expect(payment.currency == .rub)
    #expect(payment.amountE4 == .zero)
  }

  @Test func aPaymentWithoutAUsableSavedRateUsesTheBillsDay() throws {
    let billDay = day.adding(days: -10)
    let entry = TransactionEntry(
      transaction: Transaction(
        kind: .expense, occurredAt: CalendarContext.utc.noon(of: day), currency: .usd,
        amountE4: AmountE4(whole: 10), amountRubE4: .zero), parts: [])
    let bill = UtilityBill(
      provider: "Synthetic", period: day.monthKey,
      totalE4: AmountE4(whole: 10), currency: .usd, transactionId: entry.id,
      recordedAt: CalendarContext.utc.noon(of: billDay))
    let rates = DayRates(series: [
      .usd: [
        DayRate(day: billDay, perUnit: try #require(Decimal(string: "90.125"))),
        DayRate(day: day, perUnit: try #require(Decimal(string: "100.5"))),
      ]
    ])
    let comparison = UtilityBills.compare(
      [bill], provider: bill.provider, month: bill.period,
      ledger: Ledger(dataset: Dataset(entries: [entry]), calendar: .utc), dayRates: rates)
    #expect(comparison.current == AmountE4(raw: 9_012_500))
    #expect(bill.totalE4 == AmountE4(whole: 10))
    #expect(bill.currency == .usd)
  }

  @Test(arguments: ["2026-01-01", "2026-12-01", "2026-12-02", "2026-12-31", "2028-02-29"])
  func propertyTaxIsAnEditableAnnualTemplate(_ iso: String) throws {
    let today = try #require(DateOnly(iso: iso))
    let payment = ScheduledPaymentTemplates.propertyTax(
      name: "Synthetic property tax", today: today)
    let thisYear = DateOnly(year: today.year, month: 12, day: 1)
    let due = thisYear < today ? DateOnly(year: today.year + 1, month: 12, day: 1) : thisYear
    #expect(payment.name == "Synthetic property tax")
    #expect(payment.amountE4 == .zero)
    #expect(payment.currency == .rub)
    #expect(payment.kind == .bill)
    #expect(payment.freq == .yearly)
    #expect(payment.interval == 1)
    #expect(payment.day == 1)
    #expect(payment.month == 12)
    #expect(payment.nextDate == due)
    #expect(payment.endDate == nil)
    #expect(
      Recurrence.next(after: due, rule: RecurrenceRule(payment: payment))
        == DateOnly(year: due.year + 1, month: 12, day: 1))
    let statuses = ScheduledRules.statuses(
      book: PlanningBook(scheduled: [payment]),
      ledger: SchedFx.ledger([], book: PlanningBook(scheduled: [payment])), today: today)
    #expect(statuses.first?.nextUnpaid == due)
  }
}
