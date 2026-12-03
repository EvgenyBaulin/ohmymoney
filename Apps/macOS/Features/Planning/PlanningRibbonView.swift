import AppCore
import SwiftUI

/// «Ближайшие 14 дней», as the design draws it: a card with the calendar's symbol and the title,
/// and a row of fourteen days from today, each a rounded cell with its number; a day with
/// something planned is on the accent's tint, its number in the accent, with its mark under the
/// number — a coin for a payment (scheduled payments, subscriptions, debts), an arrow down for
/// an income expected. Hovering says what and how much; a click opens the form of what is
/// planned, a day of several asks which. What comes in and what goes out in all is said by the
/// title's hover and to VoiceOver. Content, never glass; a day is told by its mark and its
/// spoken label, never by the tint alone.
struct PlanningRibbonView: View {
  @Dependency(\.environment) private var environment
  @Environment(\.appTheme) private var theme
  @Environment(\.windowWidth) private var windowWidth
  @Environment(\.layoutIdiom) private var idiom
  @Environment(\.dynamicTypeSize) private var typeSize
  let ribbon: PlanningRibbon
  let open: (CalendarPlan) -> Void
  var showAll: (() -> Void)? = nil
  @State private var phoneWidth: CGFloat = 0

  /// The mark of what is planned on a day.
  static func mark(of kind: CalendarPlan.Kind) -> String {
    switch kind {
    case .payment: "rublesign.circle"
    case .income: "arrow.down.circle"
    }
  }

  /// The compact branch lays out both weeks so every due is visible without scrolling.
  private var compact: Bool { ScreenWidth.isCompact(windowWidth) }

  private var phoneDesign: Bool {
    PlanningPageLayout.usesPhoneDesign(width: windowWidth, idiom: LayoutIdiom.resolved(idiom))
  }

  /// Two rows of seven, as the design draws them; at the accessibility text sizes seven cells
  /// no longer fit a phone's width, and the days scroll in one row instead.
  private var twoWeeks: Bool { phoneDesign && !typeSize.isAccessibilitySize }

  var body: some View {
    VStack(alignment: .leading, spacing: PlanningMetrics.cardGap(compact: compact)) {
      if phoneDesign {
        PlanningPhoneCardHeader(
          icon: "PlanIconCalendar", title: t("layout.ribbon.phoneTitle"),
          link: t("layout.card.all"), identifier: "planning.ribbon",
          open: { showAll?() })
      } else {
        HStack(alignment: .center, spacing: PlanningMetrics.headerIconGap) {
          Image(systemName: "calendar")
            .appFont(.callout.weight(.semibold))
            .foregroundStyle(theme.accentDefault)
            .frame(width: PlanningMetrics.headerIcon, height: PlanningMetrics.headerIcon)
            .accessibilityHidden(true)
          Text(verbatim: t(compact ? "layout.ribbon.phoneTitle" : "layout.ribbon.title"))
            .appFont(PlanningType.cardTitle)
            .foregroundStyle(theme.contentPrimary)
            .lineLimit(2)
            .accessibilityAddTraits(.isHeader)
          Spacer(minLength: 0)
        }
        .help(rangeText.map { "\($0)\n\(Self.totals(ribbon, environment))" } ?? "")
      }
      if ribbon.isEmpty && !phoneDesign {
        Text(verbatim: t("layout.ribbon.empty"))
          .appFont(PlanningType.cardLink)
          .secondaryInk()
      }
      if twoWeeks {
        VStack(spacing: PlanningPhoneMetrics.cardGap) {
          ForEach(Array(Self.phoneRows(ribbon).enumerated()), id: \.offset) { index, days in
            HStack(spacing: PlanningPhoneMetrics.dayGap) {
              ForEach(days) { day in chip(day) }
            }
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("planning.ribbon.row.\(index)")
          }
        }
        .onGeometryChange(for: CGFloat.self) {
          $0.size.width
        } action: {
          phoneWidth = $0
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: t("layout.ribbon.title")))
        .accessibilityIdentifier("planning.ribbon.days")
      } else if compact {
        ScrollView(.horizontal) {
          HStack(alignment: .top, spacing: PlanningMetrics.phoneDayGap) {
            ForEach(ribbon.days) { day in
              chip(day)
                .containerRelativeFrame(
                  .horizontal, count: PlanningMetrics.phoneVisibleDays,
                  spacing: PlanningMetrics.phoneDayGap)
            }
          }
        }
        .scrollIndicators(.hidden)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: t("layout.ribbon.title")))
        .accessibilityIdentifier("planning.ribbon.days")
      } else {
        HStack(alignment: .top, spacing: PlanningMetrics.dayGap) {
          ForEach(ribbon.days) { day in chip(day) }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Text(verbatim: t("layout.ribbon.title")))
        .accessibilityIdentifier("planning.ribbon.days")
      }
      if !ribbon.withoutRate.isEmpty {
        Text(
          verbatim: environment.format(
            "layout.ribbon.withoutRate", table: "Planning",
            ribbon.withoutRate.map(\.code).joined(separator: ", "))
        )
        .appFont(.caption)
        .secondaryInk()
      }
    }
    .frame(maxWidth: .infinity, alignment: .topLeading)
    .padding(
      phoneDesign
        ? PlanningPhoneMetrics.cardPadding
        : PlanningMetrics.cardInset(compact: compact) + PlanningMetrics.cardEdge
    )
    .planningCardSurface(phone: phoneDesign)
    .accessibilityElement(children: .contain)
    .accessibilityLabel(Text(verbatim: t("layout.ribbon.title")))
    .accessibilityValue(Text(verbatim: Self.totals(ribbon, environment)))
    .accessibilityIdentifier("planning.ribbon")
  }

  /// «22 октября — 4 ноября»: the first and the last day of the row.
  private var rangeText: String? {
    guard let first = ribbon.days.first?.day, let last = ribbon.days.last?.day else { return nil }
    return environment.dates.dayAndMonth(first) + " — " + environment.dates.dayAndMonth(last)
  }

  /// «Придёт +100,000 ₽ · уйдёт −32,900 ₽».
  static func totals(_ ribbon: PlanningRibbon, _ environment: AppEnvironment) -> String {
    environment.format(
      "layout.ribbon.totals", table: "Planning", environment.money.rounded(ribbon.incomesRub),
      environment.money.rounded(ribbon.paymentsRub))
  }

  /// «Аренда — 30,000 ₽»: one plan as a hover and a menu say it.
  static func line(_ plan: CalendarPlan, _ environment: AppEnvironment) -> String {
    let name = plan.name.isEmpty ? "—" : CalendarText.title(of: plan, environment)
    let amount =
      (plan.isEstimate ? "≈\u{00A0}" : "")
      + environment.money.exact(plan.amount, currency: plan.currency)
    let full = CalendarText.fullAmount(of: plan, environment).map { " · " + $0 } ?? ""
    return "\(name) — \(amount)\(full)"
  }

  /// One day: its number over the marks of what is planned; the whole chip is the button when
  /// one plan stands on it, a menu when several do.
  @ViewBuilder
  private func chip(_ day: PlanningRibbon.Day) -> some View {
    let plans = day.incomes + day.payments
    let planned = phoneDesign ? !day.payments.isEmpty : !plans.isEmpty
    let mark = compact ? PlanningPhoneMetrics.dayMark : PlanningMetrics.dayMark
    let radius = compact ? PlanningPhoneMetrics.dayRadius : PlanningMetrics.dayRadius
    let inside =
      compact
      ? CGSize(width: PlanningPhoneMetrics.dayHorizontal, height: PlanningPhoneMetrics.dayVertical)
      : CGSize(width: PlanningMetrics.dayHorizontal, height: PlanningMetrics.dayVertical)
    let face = VStack(
      spacing: compact ? PlanningPhoneMetrics.dayLineGap : PlanningMetrics.dayLineGap
    ) {
      Text(verbatim: "\(day.day.day)")
        .appFont(
          phoneDesign
            ? PlanningPhoneMetrics.dayNumber
            : compact ? PlanningType.phoneDayNumber : PlanningType.dayNumber
        )
        .foregroundStyle(
          phoneDesign
            ? theme.contentPrimary
            : Color(planned ? theme.palette.plannedDayText : theme.palette.emptyDayText))
      HStack(spacing: 2) {
        if phoneDesign {
          if !day.payments.isEmpty {
            Image("PlanIconCoins")
              .renderingMode(.template).resizable().scaledToFit()
              .frame(width: mark, height: mark)
              .foregroundStyle(theme.accentContent)
              .accessibilityHidden(true)
          }
        } else {
          if !day.payments.isEmpty { markImage(.payment) }
          if !day.incomes.isEmpty { markImage(.income) }
        }
      }
      .frame(maxWidth: phoneDesign ? .infinity : nil)
      .frame(height: mark)
    }
    .lineLimit(1)
    .shrinksToFit(0.6)
    .padding(.horizontal, inside.width)
    .padding(.vertical, inside.height)
    .frame(maxWidth: .infinity)
    .frame(minHeight: phoneDesign ? PlanningPhoneMetrics.dayHeight : nil)
    .background(planned ? theme.accentTint : theme.fillNeutral, in: .rect(cornerRadius: radius))
    .contentShape(.rect(cornerRadius: radius))
    let help = plans.map { Self.line($0, environment) }.joined(separator: "\n")
    let spoken =
      environment.dates.dayAndMonth(day.day)
      + (help.isEmpty
        ? "" : ": " + help.replacingOccurrences(of: "\n", with: "; "))
    Group {
      if plans.isEmpty {
        face
          .accessibilityElement(children: .ignore)
          .accessibilityLabel(Text(verbatim: spoken))
          .accessibilityAddTraits(.isStaticText)
          .accessibilityIdentifier("planning.ribbon.day.\(day.day.iso)")
      } else if plans.count == 1, let plan = plans.first {
        Button {
          open(plan)
        } label: {
          touchFace(face)
        }
        .buttonStyle(.plain)
        .modifier(PlanningRibbonTouchLayout(compact: phoneDesign, width: dayWidth))
        .accessibilityLabel(Text(verbatim: spoken))
        .accessibilityIdentifier("planning.ribbon.day.\(day.day.iso)")
      } else {
        Menu {
          ForEach(plans) { plan in
            Button(Self.line(plan, environment)) { open(plan) }
          }
        } label: {
          touchFace(face)
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .modifier(PlanningRibbonTouchLayout(compact: phoneDesign, width: dayWidth))
        .accessibilityLabel(Text(verbatim: spoken))
        .accessibilityIdentifier("planning.ribbon.day.\(day.day.iso)")
      }
    }
    .help(help)
  }

  /// Figma 52:709 and 671:51587 keep the same fourteen days in two chronological rows.
  static func phoneRows(_ ribbon: PlanningRibbon) -> [[PlanningRibbon.Day]] {
    stride(from: 0, to: ribbon.days.count, by: PlanningPhoneMetrics.dayColumns).map { start in
      Array(ribbon.days[start..<min(start + PlanningPhoneMetrics.dayColumns, ribbon.days.count)])
    }
  }

  @ViewBuilder
  private func touchFace<Face: View>(_ face: Face) -> some View {
    if phoneDesign {
      face.phoneTouchLabel(height: PlanningPhoneMetrics.dayHeight, width: dayWidth)
    } else {
      face
    }
  }

  private var dayWidth: CGFloat {
    phoneWidth > 0
      ? (phoneWidth - CGFloat(PlanningPhoneMetrics.dayColumns - 1) * PlanningPhoneMetrics.dayGap)
        / CGFloat(PlanningPhoneMetrics.dayColumns) : 44
  }

  private var markSize: CGFloat {
    compact ? PlanningPhoneMetrics.dayMark : PlanningMetrics.dayMark
  }

  private func markImage(_ kind: CalendarPlan.Kind) -> some View {
    Image(systemName: Self.mark(of: kind))
      .resizable()
      .scaledToFit()
      .frame(width: markSize, height: markSize)
      .foregroundStyle(theme.accentDefault)
      .accessibilityHidden(true)
  }

  private func t(_ key: String) -> String { environment.language(key, table: "Planning") }
}

private struct PlanningRibbonTouchLayout: ViewModifier {
  let compact: Bool
  let width: CGFloat

  @ViewBuilder
  func body(content: Content) -> some View {
    if compact {
      content.phoneTouchLayout(height: PlanningPhoneMetrics.dayHeight, width: width)
    } else {
      content
    }
  }
}
