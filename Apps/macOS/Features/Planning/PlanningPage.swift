import AppCore
import SwiftUI

/// The numbers of Planning as the design draws it on the Mac — the master at 1440 × 900 and its
/// two narrower frames at 1280 and 1024 —, so the screen and its frames agree to the point. The
/// margins of the page are the one style's (`StyleMetrics`); what is Planning's own is here.
enum PlanningMetrics {
  /// The margins of the page: 28 at the sides, 22 above, 24 below on the Mac; 16 on a phone and
  /// 32 on a tablet, as their frames draw every screen.
  static var pageSide: CGFloat {
    #if os(iOS)
      16
    #else
      StyleMetrics.pageSide
    #endif
  }
  static var pageTop: CGFloat {
    #if os(iOS)
      16
    #else
      StyleMetrics.pageTop
    #endif
  }
  static var pageBottom: CGFloat {
    #if os(iOS)
      16
    #else
      StyleMetrics.pageBottom
    #endif
  }

  static let padColumnGap: CGFloat = 20  // Figma 5:76511
  /// The card of the free sum on a tablet: 18 inside its edge, 5 between its lines; the label
  /// and the line under the figure 12, the figure 34, the deductions 11 (Figma 5:76519).
  static let padFreeInset: CGFloat = 18  // Figma 5:76519
  static let padFreeGap: CGFloat = 5  // Figma 5:76519
  static let padFreeWordsSize: CGFloat = 12  // Figma 5:76520
  static let padFreeFigureSize: CGFloat = 34  // Figma 5:76521
  static let padFreeDeductionsSize: CGFloat = 11  // Figma 5:76523
  static let padFreeLabelOpacity = 0.8  // Figma 5:76520
  static let padFreeSpanOpacity = 0.85  // Figma 5:76522
  static let padFreeDeductionsOpacity = 0.75  // Figma 5:76523
  /// A limit on a tablet: name and figures on a row, 6 apart, over a bar 8 tall rounded 4.
  static let padLimitGap: CGFloat = 6  // Figma 5:76539
  static let padLimitBarHeight: CGFloat = 8  // Figma 5:76543
  static let padLimitBarRadius: CGFloat = 4  // Figma 5:76543
  static let padLimitNameSize: CGFloat = 13  // Figma 5:76541
  static let padLimitFigureSize: CGFloat = 11  // Figma 5:76542
  /// Below this content width (a Split View third) the two columns of 5:76511 do not fit.
  static let padTwoColumnsFrom: CGFloat = 560
  static let padLeftColumnShare: CGFloat = 448.43316650390625 / 1_032  // Figma 5:76511

  /// Between the parts stacked down the page — the header, the tabs, the free sum, the next 14
  /// days, the blocks —, between the title and its subtitle, and between two cards: 14.
  static let stackGap: CGFloat = 14
  static let columnGap: CGFloat = StyleMetrics.columnGap

  /// A card: its content 16 inside a 1 pt edge, 8 between its rows, radius 12.
  static let cardInset: CGFloat = 16
  static let cardGap: CGFloat = 8
  static let cardEdge: CGFloat = 1

  /// The card of the free sum: 17 inside its edge and 10 between its title, figures and hint.
  static let freeInset: CGFloat = 17
  static let freeGap: CGFloat = 10
  /// Its six columns: 24 after the first, 20 at each side of the others, a divider of 1 × 52, 4
  /// between a figure and its words.
  static let freeFirstTrailing: CGFloat = 24
  static let freeColumnSide: CGFloat = 20
  static let dividerHeight: CGFloat = 52
  static let figureGap: CGFloat = 4
  /// Its four metrics on a narrower window: 18 apart, 5 between a figure and its words.
  static let metricGap: CGFloat = 18
  static let metricLineGap: CGFloat = 5

  /// A tab: 11 × 5 inside a capsule, 6 apart.
  static let tabHorizontal: CGFloat = 11
  static let tabVertical: CGFloat = 5
  static let tabGap: CGFloat = 6

  /// A day of «Ближайшие 14 дней»: 4 × 8 inside, radius 10, 6 apart; 3 between its number and its
  /// mark of 12.
  static let dayHorizontal: CGFloat = 4
  static let dayVertical: CGFloat = 8
  static let dayRadius: CGFloat = 10
  static let dayGap: CGFloat = 6
  static let dayLineGap: CGFloat = 3
  static let dayMark: CGFloat = 12

  /// The header of a card: its symbol 16, 8 from the title.
  static let headerIcon: CGFloat = 16
  static let headerIconGap: CGFloat = 8
  /// The ladder selector width measured from the 1440 × 900 Mac frame.
  static let macLadderSegmentWidth: CGFloat = 183

  /// The narrowest card of three columns, at «Обычный»: three of them and two gaps (928) fit the
  /// 992 of the 1280 frame and not the 736 of the 1024 one.
  static let cardMinWidth: CGFloat = 300
  /// The free sum spreads over six columns from this width of content, at «Обычный»: the 1,152
  /// of the master holds them, the 992 of the 1280 frame shows the four metrics.
  static let sixColumnsFrom: CGFloat = 1_072

  /// Legacy compact blocks and the narrow tablet ribbon retain their existing measurements;
  /// the four phone summaries use `PlanningPhoneMetrics` below.
  static let phoneStackGap: CGFloat = 8
  static let phoneCardInset: CGFloat = 13
  static let phoneCardGap: CGFloat = 6
  static let phoneDayGap: CGFloat = 4
  static let phoneDayHorizontal: CGFloat = 2
  static let phoneDayVertical: CGFloat = 6
  static let phoneDayRadius: CGFloat = 8
  static let phoneDayLineGap: CGFloat = 2
  static let phoneDayMark: CGFloat = 11
  static let phoneVisibleDays = 7

  /// The inset and the row gap of a card on a phone's width or a wider one.
  static func cardInset(compact: Bool) -> CGFloat { compact ? phoneCardInset : cardInset }
  static func cardGap(compact: Bool) -> CGFloat { compact ? phoneCardGap : cardGap }
}

// Figma 52:700: phone-only numbers keep the desktop and tablet layouts intact.
enum PlanningPhoneMetrics {
  static let side: CGFloat = 16
  static let blockGap: CGFloat = 8
  static let lineTop: CGFloat = 4  // Figma 52:701
  static let lineHeight: CGFloat = 17
  // Figma 52:702, 52:737, 52:753, 52:795.
  static let cardPadding: CGFloat = 14
  static let cardGap: CGFloat = 6
  static let cardBorder: CGFloat = 1
  static var cardRadius: CGFloat {
    #if os(iOS)
      ContentCard.cornerRadius
    #else
      22
    #endif
  }
  // Figma 52:703.
  static let icon: CGFloat = 16
  static let iconGap: CGFloat = 8
  static let headingHeight: CGFloat = 18
  static let linkTouchWidth: CGFloat = 0
  static let title = AppFont.system(size: 15, weight: .semibold)
  static let link = AppFont.system(size: 12)
  static let freeLine = AppFont.system(size: 13, weight: .medium)
  // Figma 52:709, 671:51587.
  static let dayColumns = 7
  static let dayRows = 2
  static let dayGap: CGFloat = 4
  static let dayHorizontal: CGFloat = 2
  static let dayVertical: CGFloat = 6
  static let dayRadius: CGFloat = 8
  static let dayLineGap: CGFloat = 2
  static let dayMark: CGFloat = 11
  static let dayHeight: CGFloat = 39
  static let dayNumber = AppFont.system(size: 12, weight: .semibold)
  // Figma 52:744.
  static let paymentCount = 3
  static let rowHeight: CGFloat = 15
  static let row = AppFont.system(size: 12)
  static let amount = AppFont.system(size: 12, weight: .medium)
  // Figma 52:762, 52:767.
  static let limitCount = 3
  static let limitGap: CGFloat = 3
  static let limitRowHeight: CGFloat = 31
  static let barWidth: CGFloat = 210
  static let barHeight: CGFloat = 6
  static let barRadius: CGFloat = 99
  static let statusGap: CGFloat = 8
  static let statusIconGap: CGFloat = 4
  static let statusIcon: CGFloat = 12
  static let status = AppFont.system(size: 11, weight: .medium)
  // Figma 52:804.
  static let segmentWidth: CGFloat = 326
  static let segmentRadius: CGFloat = 10
  static let segmentPadding: CGFloat = 3
  static let segmentGap: CGFloat = 2
  static let segmentItemRadius: CGFloat = 8
  static let segmentVertical: CGFloat = 7
  static let segmentHorizontal: CGFloat = 10
  static let segmentHeight: CGFloat = 29
  static let selectedSegment = AppFont.system(size: 12, weight: .semibold)
  static let caption = AppFont.system(size: 11)
}

/// The phone header is shared so the four cards use the same ink and touch targets.
struct PlanningPhoneCardHeader: View {
  @Environment(\.appTheme) private var theme
  let icon: String
  let title: String
  let link: String
  let identifier: String
  let open: () -> Void

  var body: some View {
    HStack(spacing: PlanningPhoneMetrics.iconGap) {
      Image(icon)
        .renderingMode(.template)
        .resizable().scaledToFit()
        .frame(width: PlanningPhoneMetrics.icon, height: PlanningPhoneMetrics.icon)
        .foregroundStyle(theme.accentContent)
        .accessibilityHidden(true)
      Text(verbatim: title)
        .appFont(PlanningPhoneMetrics.title)
        .foregroundStyle(theme.contentPrimary)
        .accessibilityAddTraits(.isHeader)
        .layoutPriority(1)
      Spacer(minLength: 0)
      Button(action: open) {
        Text(verbatim: link)
          .appFont(PlanningPhoneMetrics.link)
          .foregroundStyle(theme.accentContent)
          .frame(minHeight: PlanningPhoneMetrics.headingHeight)
          .phoneTouchLabel(
            height: PlanningPhoneMetrics.headingHeight, width: PlanningPhoneMetrics.linkTouchWidth)
      }
      .buttonStyle(.plain)
      .phoneTouchLayout(
        height: PlanningPhoneMetrics.headingHeight, width: PlanningPhoneMetrics.linkTouchWidth
      )
      .accessibilityIdentifier(identifier + ".all")
    }
  }
}

struct PlanningPhoneCard<Content: View>: View {
  let icon: String
  let title: String
  let link: String
  let identifier: String
  let open: () -> Void
  @ViewBuilder let content: () -> Content

  var body: some View {
    VStack(alignment: .leading, spacing: PlanningPhoneMetrics.cardGap) {
      PlanningPhoneCardHeader(
        icon: icon, title: title, link: link, identifier: identifier, open: open)
      content().environment(\.planningCardHosted, true)
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(PlanningPhoneMetrics.cardPadding)
    .planningCardSurface(phone: true)
    .accessibilityElement(children: .contain)
    .accessibilityIdentifier(identifier)
  }
}

/// The type of Planning, in points at «Обычный»; each grows with the size of the text chosen in
/// Settings (`AppFont`).
enum PlanningType {
  /// «Планирование»: 22 bold; under it «Ноябрь 2026», 14 medium.
  static let title = StyleType.screenTitle
  static let subtitle = AppFont.system(size: 14, weight: .medium)
  /// A tab: 12; the chosen one 12 semibold.
  static let tab = AppFont.callout
  static let chosenTab = AppFont.callout.weight(.semibold)
  /// «Сейчас свободно»: 14 semibold; the figure 34 semibold, the figures beside it 16 semibold,
  /// the words under them 12, the hint 11.
  static let freeTitle = AppFont.system(size: 14, weight: .semibold)
  static let freeFigure = AppFont.system(size: 34, weight: .semibold).monospacedDigit()
  static let freeColumn = AppFont.system(size: 16, weight: .semibold).monospacedDigit()
  static let freeWords = AppFont.callout
  static let freeHint = AppFont.subheadline
  /// A figure of the four metrics: 21 semibold.
  static let metricFigure = AppFont.system(size: 21, weight: .semibold).monospacedDigit()
  /// The title of a card: 15 semibold; «все» at its right, 12.
  static let cardTitle = StyleType.tileTitle
  static let cardLink = AppFont.callout
  /// The number of a day: 13 semibold; 12 on a phone.
  static let dayNumber = AppFont.body.weight(.semibold).monospacedDigit()
  static let phoneDayNumber = AppFont.callout.weight(.semibold).monospacedDigit()
  /// The phone's line of the free sum: 13 medium.
  static let phoneLine = AppFont.body.weight(.medium).monospacedDigit()
}

/// How Planning lays itself out by the width of its content: three columns of blocks on a wide
/// window and one on a narrow one, and the free sum in six columns or in four metrics. The width
/// is the content's — the window less the sidebar, the form at the right and the margins — and
/// every threshold grows with the size of the text.
enum PlanningPageLayout {
  static func usesPhoneDesign(width: CGFloat, idiom: LayoutIdiom) -> Bool {
    ScreenWidth.isCompact(width) && idiom != .pad
  }

  /// A tablet draws two columns of blocks, never three (Figma 5:76511); the Mac three.
  static func blockColumns(
    forContent width: CGFloat, fontSize: AppFontSize = .regular, textScale: CGFloat = 1,
    idiom: LayoutIdiom = .mac
  ) -> Int {
    let card = fontSize.points(fromRegular: PlanningMetrics.cardMinWidth, textScale: textScale)
    if idiom == .pad {
      return width >= 2 * card + PlanningMetrics.columnGap ? 2 : 1
    }
    return width >= 3 * card + 2 * PlanningMetrics.columnGap ? 3 : 1
  }

  static func freeShowsColumns(
    forContent width: CGFloat, fontSize: AppFontSize = .regular, textScale: CGFloat = 1
  ) -> Bool {
    width >= fontSize.points(fromRegular: PlanningMetrics.sixColumnsFrom, textScale: textScale)
  }

  /// The width of one card in `columns` columns.
  static func cardWidth(forContent width: CGFloat, columns: Int) -> CGFloat {
    let count = CGFloat(max(1, columns))
    return max(0, (width - (count - 1) * PlanningMetrics.columnGap) / count)
  }

  /// The asymmetric columns in the iPad frame, scaled to the available content width.
  static func padColumnWidths(forContent width: CGFloat) -> (CGFloat, CGFloat) {
    let room = max(width - PlanningMetrics.padColumnGap, 0)
    let left = room * PlanningMetrics.padLeftColumnShare
    return (left, room - left)
  }

  /// The blocks in `count` columns, each column a run of the order: the first blocks fill the
  /// first column, the next the second, the earlier columns taking one more when they do not
  /// share evenly — so the order reads down each column, as the design lays «Платежи» over
  /// «Ожидаемые поступления».
  static func deal(_ blocks: [PlanningBlock], into count: Int) -> [[PlanningBlock]] {
    let count = max(1, count)
    let base = blocks.count / count
    let extra = blocks.count % count
    var result: [[PlanningBlock]] = []
    var start = 0
    for column in 0..<count {
      let size = base + (column < extra ? 1 : 0)
      result.append(Array(blocks[start..<start + size]))
      start += size
    }
    return result
  }

  /// Payments and subscriptions are one card on the phone (Figma 52:737), so neither repeats here.
  static func phoneRemainingBlocks(_ shown: [PlanningBlock]) -> [PlanningBlock] {
    gridBlocks(shown).filter { $0 != .payments && $0 != .subscriptions && $0 != .limits }
  }

  /// The blocks of the grid: the shown order without the free sum, which is the card above it.
  static func gridBlocks(_ shown: [PlanningBlock]) -> [PlanningBlock] {
    shown.filter { $0 != .freeMoney }
  }

  /// The iPad's two main columns merge payments and subscriptions into their one visible card.
  static func padStandardColumns(_ shown: [PlanningBlock]) -> [[PlanningBlock]] {
    let visible = Set(gridBlocks(shown))
    var left: [PlanningBlock] = []
    var right: [PlanningBlock] = []
    if visible.contains(.expectedIncome) { left.append(.expectedIncome) }
    if visible.contains(.limits) { left.append(.limits) }
    if visible.contains(.payments) || visible.contains(.subscriptions) {
      right.append(.payments)
    }
    if visible.contains(.goals) { right.append(.goals) }
    return [left, right]
  }

  /// The standard Mac order follows the three-column frame. A saved custom order keeps its
  /// previous behavior, with payments and subscriptions represented by the same card.
  static func macWideColumns(
    _ shown: [PlanningBlock], order: [PlanningBlock]
  ) -> [[PlanningBlock]] {
    let visible = gridBlocks(shown)
    if PlanningBlocks.isStandard(order) {
      var first: [PlanningBlock] = []
      if visible.contains(.payments) || visible.contains(.subscriptions) {
        first.append(.payments)
      }
      if visible.contains(.expectedIncome) { first.append(.expectedIncome) }
      let second: [PlanningBlock] = visible.contains(.limits) ? [.limits] : []
      let pinned: Set<PlanningBlock> = [
        .freeMoney, .payments, .subscriptions, .expectedIncome, .limits, .events, .goals,
      ]
      var third: [PlanningBlock] = []
      if visible.contains(.events) { third.append(.events) }
      if visible.contains(.goals) { third.append(.goals) }
      third += visible.filter { !pinned.contains($0) }
      return [first, second, third]
    }

    var merged: [PlanningBlock] = []
    for block in order where visible.contains(block) {
      if block == .payments || block == .subscriptions {
        if !merged.contains(.payments) { merged.append(.payments) }
      } else if !merged.contains(block) {
        merged.append(block)
      }
    }
    for block in visible {
      if block == .payments || block == .subscriptions {
        if !merged.contains(.payments) { merged.append(.payments) }
      } else if !merged.contains(block) {
        merged.append(block)
      }
    }
    return deal(merged, into: 3)
  }
}

/// The tabs under the title: «Всё» shows every block; each other tab shows its block alone over
/// the whole page, «Подушка» the safety cushion and «План года» the plan of the year.
enum PlanningTab: String, CaseIterable, Identifiable {
  case all
  case payments
  case income
  case limits
  case goals
  case events
  case cushion
  case year

  var id: String { rawValue }

  var titleKey: String { "layout.tab.\(rawValue)" }

  /// The blocks a tab shows; «Всё» shows the whole page, the cushion and the year a page of
  /// their own.
  var blocks: [PlanningBlock] {
    switch self {
    case .payments: [.payments, .subscriptions]
    case .income: [.expectedIncome]
    case .limits: [.limits]
    case .goals: [.goals]
    case .events: [.events]
    case .all, .cushion, .year: []
    }
  }

  /// The tab «все» of a card opens; nothing for a block without a tab of its own.
  static func tab(of block: PlanningBlock) -> PlanningTab? {
    allCases.first { $0.blocks.contains(block) }
  }
}

/// The header of Planning: «Планирование» and the month under it, and at the right the one main
/// button «+ Добавить ▾», whose menu holds the six forms. The questions of the screen — «Хватит
/// ли?», «Что если…», the warranties — wait in the quiet menu before it, and «Изменить», the
/// order of the blocks, is a button of its own between the two (Figma 607:125806).
/// On a phone the title and edit action use the shared header style; the other actions remain in
/// menus.
struct PlanningHeader: View {
  @Dependency(\.environment) private var environment
  @Environment(\.openWindow) private var openWindow
  @Environment(\.dependencies) private var dependencies
  @Environment(\.windowWidth) private var windowWidth
  @Environment(\.layoutIdiom) private var idiom
  @State private var asksAfford = false
  @State private var showsWarranty = false
  @State private var showsUtilities = false
  @State private var showsChallenges = false
  @Binding var editing: Bool
  @Binding var tab: PlanningTab
  let add: (PlanningAddition) -> Void

  private var compact: Bool { ScreenWidth.isCompact(windowWidth) }
  private var design: LayoutIdiom { LayoutIdiom.resolved(idiom) }
  private var mac: Bool { design == .mac }
  private var pad: Bool { design == .pad }

  var body: some View {
    VStack(
      alignment: .leading,
      spacing: compact && !pad ? PlanningMetrics.phoneStackGap : PlanningMetrics.stackGap
    ) {
      HStack(alignment: .center, spacing: 12) {
        Text(verbatim: environment.language("section.planning"))
          .appFont(Self.titleFont(for: design))
          .lineLimit(1)
          #if os(iOS)
            .shrinksToFit(compact && !pad ? 0.8 : 1)
          #endif
          .accessibilityAddTraits(.isHeader)
          .accessibilityIdentifier("planning.title")
        Spacer(minLength: 8)
        if compact && !pad {
          // The phone: the screen's own menu and «Изменить», as the design draws the header
          // (Figma 5:7751); the shell's actions are in «Ещё», as on Overview.
          actionsMenu
          #if os(iOS)
            PhoneHeaderTextButton(
              title: PlanningBlockText.t(editing ? "layout.done" : "layout.edit", environment),
              identifier: "planning.edit"
            ) {
              editing.toggle()
            }
          #else
            editButton
          #endif
        } else if mac {
          addMenu
        } else {
          HStack(spacing: StyleMetrics.headerButtonGap) {
            moreMenu
            editButton
            addMenu
          }
        }
      }
      #if os(iOS)
        // The page header of the phone (Figma 56:40592): 12 above, 8 below.
        .padding(.top, compact ? PhoneMetrics.headerTop : 0)
        .padding(.bottom, compact ? PhoneMetrics.headerBottom : 0)
      #endif
      // A phone's frame has no subtitle: the free sum's line stands under the title.
      if !compact || pad {
        Text(verbatim: Self.subtitle(environment))
          .appFont(PlanningType.subtitle)
          .secondaryInk()
          .accessibilityIdentifier("planning.subtitle")
      }
    }
    .sheet(isPresented: $asksAfford) { AffordSheet().handingOver(dependencies) }
    .sheet(isPresented: $showsWarranty) { WarrantyScreen().handingOver(dependencies) }
    .sheet(isPresented: $showsUtilities) { UtilitiesScreen().handingOver(dependencies) }
    .sheet(isPresented: $showsChallenges) { ChallengesScreen().handingOver(dependencies) }
  }

  /// The title as the design sets it: 22 bold on the Mac and iPad, 34 bold on the iPhone.
  static func titleFont(for idiom: LayoutIdiom) -> AppFont {
    switch idiom {
    case .pad, .mac: PlanningType.title
    case .phone:
      #if os(iOS)
        .system(size: PhoneMetrics.headerTitlePoints, weight: .bold)
      #else
        PlanningType.title
      #endif
    }
  }

  /// «Ноябрь 2026»: the month of today, in the language of the interface.
  @MainActor
  static func subtitle(_ environment: AppEnvironment) -> String {
    environment.dates.monthTitle(environment.today.monthKey)
  }

  /// The six forms, in the order of the design: Платёж, Подписку, Поступление, Лимит, Цель,
  /// Событие. Plain items, without symbols of their own, as every menu of the app.
  @ViewBuilder
  private var addItems: some View {
    ForEach(PlanningAddition.allCases) { addition in
      Button(PlanningBlockText.t(addition.titleKey, environment)) { add(addition) }
        .accessibilityIdentifier("planning.add.\(addition.rawValue)")
    }
  }

  /// The questions of the screen; the phone's order control is the header button.
  @ViewBuilder
  private var questionItems: some View {
    Button(environment.language("afford.title", table: "WhatIf")) { asksAfford = true }
      .accessibilityIdentifier("planning.afford")
    Button(environment.language("window.whatIf")) { AppScreens.open(.whatIf, with: openWindow) }
      .accessibilityIdentifier("planning.whatIf")
    Button(WarrantyText.t("warranty.button", environment)) { showsWarranty = true }
      .accessibilityIdentifier("planning.warranty")
    Button(UtilitiesText.t("utilities.title", environment)) { showsUtilities = true }
      .accessibilityIdentifier("planning.utilities")
    Button(ChallengeText.t("challenges.title", environment)) { showsChallenges = true }
      .accessibilityIdentifier("planning.challenges")
  }

  /// «Изменить» / «Готово»: the order of the blocks. The neutral fill of the header, 13 medium,
  /// 16 × 9, radius 10 — the size of the main button (Figma 607:125806).
  private var editButton: some View {
    Button(PlanningBlockText.t(editing ? "layout.done" : "layout.edit", environment)) {
      editing.toggle()
    }
    .buttonStyle(.quietAction)
    .fixedSize()
    .accessibilityIdentifier("planning.edit")
  }

  /// «+ Добавить ▾»: the accent fill, 13 medium, 16 × 9, radius 10.
  private var addMenu: some View {
    Menu {
      addItems
      if mac {
        Divider()
        questionItems
        Divider()
        Button(PlanningBlockText.t(editing ? "layout.done" : "layout.edit", environment)) {
          editing.toggle()
        }
        .accessibilityIdentifier("planning.edit")
      }
    } label: {
      HStack(spacing: 6) {
        Image(systemName: "plus")
          .appFont(.subheadline.weight(.semibold))
        Text(verbatim: PlanningBlockText.t("layout.add", environment))
        Image(systemName: "chevron.down")
          .appFont(.caption2.weight(.bold))
      }
    }
    .menuStyle(.button)
    .buttonStyle(.primaryAction)
    .menuIndicator(.hidden)
    .fixedSize()
    .accessibilityLabel(Text(verbatim: PlanningBlockText.t("layout.add", environment)))
    .accessibilityIdentifier("planning.add")
    // The whole button as one place on the screen, the size the design gives it.
    .accessibilityElement(children: .contain)
    .accessibilityIdentifier("planning.addButton")
  }

  /// The questions of the screen and the order of the blocks: a quiet round button before
  /// «Добавить», so the one main button of the design stays alone.
  private var moreMenu: some View {
    Menu {
      questionItems
      if !mac {
        Divider()
        ForEach(PlanningTab.allCases) { destination in
          Button(PlanningBlockText.t(destination.titleKey, environment)) {
            tab = destination
          }
          .accessibilityIdentifier("planning.tab.\(destination.rawValue)")
        }
      }
    } label: {
      Image(systemName: "ellipsis")
        .accessibilityLabel(Text(verbatim: PlanningBlockText.t("layout.more", environment)))
    }
    .menuStyle(.button)
    .buttonStyle(.quietAction)
    .menuIndicator(.hidden)
    .fixedSize()
    .help(PlanningBlockText.t("layout.more", environment))
    .accessibilityIdentifier("planning.more")
  }

  /// The phone's round menu: forms first, then questions; editing stays in the header.
  private var actionsMenu: some View {
    Menu {
      Section { addItems }
      Section { questionItems }
    } label: {
      Image(systemName: "ellipsis.circle")
        .appFont(.title2)
        #if os(iOS)
          .frame(width: 44, height: 44)
          .contentShape(Rectangle())
        #else
          .accessibilityLabel(Text(verbatim: PlanningBlockText.t("layout.add", environment)))
        #endif
    }
    .menuStyle(.button)
    #if os(iOS)
      .buttonStyle(.plain)
      .accessibilityLabel(Text(verbatim: PlanningBlockText.t("layout.add", environment)))
    #else
      .buttonStyle(.borderless)
      .fixedSize()
    #endif
    .accessibilityIdentifier("planning.actions")
  }
}

/// The row of tabs under the header: grey capsules, the chosen one on the accent's tint and in
/// semibold — the weight says it as well as the colour.
struct PlanningTabsRow: View {
  @Dependency(\.environment) private var environment
  @Environment(\.appTheme) private var theme
  @Binding var tab: PlanningTab

  var body: some View {
    FlowRow(spacing: PlanningMetrics.tabGap, lineSpacing: PlanningMetrics.tabGap) {
      ForEach(PlanningTab.allCases) { item in
        let chosen = item == tab
        Button {
          tab = item
        } label: {
          Text(verbatim: PlanningBlockText.t(item.titleKey, environment))
            .appFont(chosen ? PlanningType.chosenTab : PlanningType.tab)
            .foregroundStyle(chosen ? theme.contentPrimary : theme.contentSecondary)
            .lineLimit(1)
            .padding(.horizontal, PlanningMetrics.tabHorizontal)
            .padding(.vertical, PlanningMetrics.tabVertical)
            .background(chosen ? theme.accentTint : theme.fillNeutral, in: Capsule())
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(chosen ? .isSelected : [])
        .accessibilityIdentifier("planning.tab.\(item.rawValue)")
      }
    }
    .accessibilityElement(children: .contain)
    .accessibilityIdentifier("planning.tabs")
  }
}

/// The words and figures of the card «Сейчас свободно»: on a wide window the free sum big with
/// five columns beside it — the day's guide, the payments ahead, the incomes waited for, the tax
/// of self-employment, the cushion —; on a narrower one four metrics. Every figure is the free
/// sum's (`FreeMoney`); only the words are put here, and a column with nothing to say is left
/// out.
struct PlanningFreeFigures: Equatable {
  struct Figure: Equatable {
    var figure: String
    var words: String
    var id: String
  }

  var title: String
  var main: Figure
  var columns: [Figure]
  var metrics: [Figure]
  var hint: String
  var recovery: String? = nil
  /// The one line a phone shows instead of the card: «Сейчас свободно 41 600 ₽ · до 1 386 ₽/день».
  var line: String
  /// The tablet's card (Figma 5:76519): «Можно тратить сейчас», what the figure counts to, and
  /// what was taken off it — «− платежи 32 100 · − цели 18 000 · − налог ≈ 4 200».
  var padLabel = ""
  var padSpan = ""
  var padDeductions = ""

  /// `horizon` is the owner's when the screen shows the configured free sum, nil when a day
  /// was picked in the block of the free sum. `nil` while nothing is counted.
  @MainActor
  static func make(
    free: FreeMoney, horizon: FreeMoneyHorizon?, _ environment: AppEnvironment
  ) -> PlanningFreeFigures? {
    guard free.state == .ready, let grey = free.grey else { return nil }
    func t(_ key: String) -> String { PlanningBlockText.t(key, environment) }
    let money = environment.money
    let day = PlanningBlockText.dayText(free.until, environment)
    let thirtyDays = horizon == .thirtyDays
    let span =
      thirtyDays
      ? environment.format("layout.free.days", table: "Planning", counts: free.days)
      : environment.format("layout.free.until", table: "Planning", day)
    let reserve =
      free.cushion.isZero
      ? ""
      : environment.format(
        "layout.free.reserveOut", table: "Planning", money.rounded(free.cushion))
    let daily = money.rubles(free.dailyRubles)
    // Below zero the plans ask more than there is: the card says so with the shortfall, as the
    // main card of Overview does, and has no figure for a day.
    let short = FreeVerdict(free: grey) == .short
    let figure = money.rounded(free.spendable ?? .zero)
    let recovery = FreeMoneyRecoveryText.explanation(free, environment)
    let summary = PlanningSummary(free)
    let dues = summary.map { ($0.dueCount, $0.duesAmount) }
    let expected = free.info.filter { $0.key == FreeMoney.Key.stillExpected }
      .reduce(AmountE4.zero) { $0 + $1.amount }
    let tax = free.lines.filter { $0.key == FreeMoney.Key.npdTax }
      .reduce(AmountE4.zero) { $0 + $1.amount }

    var columns: [Figure] = []
    if free.dailyReductionRubles == nil {
      columns.append(
        Figure(
          figure: environment.format("layout.free.perDay", table: "Planning", daily),
          words: thirtyDays ? t("layout.free.noIncome") : span, id: "daily"))
    }
    if let dues, dues.0 > 0 {
      columns.append(
        Figure(
          figure: PlanningText.sign(false) + " " + money.rounded(dues.1),
          words: environment.format("layout.free.dues", table: "Planning", counts: dues.0),
          id: "dues"))
    }
    if expected > .zero {
      columns.append(
        Figure(
          figure: PlanningText.sign(true) + " " + money.rounded(expected),
          words: t("layout.free.expected"), id: "expected"))
    }
    if tax > .zero {
      columns.append(
        Figure(figure: "≈ " + money.rounded(tax), words: t("layout.free.tax"), id: "tax"))
    }
    if !free.cushion.isZero {
      columns.append(
        Figure(
          figure: money.rounded(free.cushion), words: t("layout.free.cushion"), id: "cushion"))
    }

    var metrics = [
      Figure(
        figure: figure,
        words: short
          ? t("free.now")
          : thirtyDays
            ? environment.format("layout.free.metric.span", table: "Planning", counts: free.days)
            : environment.format("layout.free.metric.until", table: "Planning", day),
        id: "free")
    ]
    if free.dailyReductionRubles == nil {
      metrics.append(Figure(figure: daily, words: t("layout.free.metric.daily"), id: "daily"))
    }
    if !free.cushion.isZero {
      metrics.append(
        Figure(
          figure: money.rounded(free.cushion), words: t("layout.free.metric.reserve"),
          id: "reserve"))
    }
    if let dues, dues.0 > 0 {
      metrics.append(
        Figure(figure: money.rounded(dues.1), words: t("layout.free.metric.dues"), id: "dues"))
    }

    let caption = horizon == .nearestIncome ? "free.untilIncome" : "free.now"
    let title = t(caption)
    let line =
      free.dailyReductionRubles != nil
      ? "\(title) \(figure)\n\(recovery)"
      : "\(title) \(figure) · "
        + environment.format("layout.free.phoneDaily", table: "Planning", daily)
    // What the figure had taken off it, in the words the page already has for its blocks.
    func taken(_ keys: [String]) -> AmountE4 {
      free.lines.filter { keys.contains($0.key) }.reduce(AmountE4.zero) { $0 + $1.amount }
    }
    func whole(_ amount: AmountE4) -> String {
      money.hidesAmounts
        ? money.rounded(amount)
        : money.number(DecimalMath.round(amount.decimal, scale: 0), fractionDigits: 0...0)
    }
    func word(_ key: String) -> String { t(key).lowercased(with: environment.language.locale) }
    var deductions: [String] = []
    let payments = taken([FreeMoney.Key.scheduled, FreeMoney.Key.debts])
    if payments > .zero {
      deductions.append(
        PlanningText.sign(false) + " " + word("layout.block.payments") + " " + whole(payments))
    }
    let goals = taken([FreeMoney.Key.goalPlans])
    if goals > .zero {
      deductions.append(
        PlanningText.sign(false) + " " + word("layout.tab.goals") + " " + whole(goals))
    }
    if tax > .zero {
      deductions.append(
        PlanningText.sign(false) + " " + word("scheduled.npd.symbol") + " ≈ " + whole(tax))
    }
    return PlanningFreeFigures(
      title: title,
      main: Figure(
        figure: figure, words: free.dailyReductionRubles == nil ? span + reserve : span, id: "free"),
      columns: columns, metrics: metrics, hint: t("layout.free.hint"),
      recovery: free.dailyReductionRubles == nil ? nil : recovery, line: line,
      padLabel: environment.language("why.free.main", table: "Overview"), padSpan: span,
      padDeductions: deductions.joined(separator: " \u{00B7} "))
  }
}

/// The card at the top of the tablet's Planning (Figma 5:76519): «Можно тратить сейчас», the
/// figure, what it counts to and what was taken off it. A tap opens the whole block of the free
/// sum, where the day, the daily guide, the cushion and every line are.
struct PlanningPadFreeCard: View {
  @Environment(\.appTheme) private var theme
  let figures: PlanningFreeFigures
  let open: () -> Void

  var body: some View {
    Button(action: open) {
      VStack(alignment: .leading, spacing: PlanningMetrics.padFreeGap) {
        Text(verbatim: figures.padLabel)
          .appFont(.system(size: PlanningMetrics.padFreeWordsSize, weight: .medium))
          .opacity(PlanningMetrics.padFreeLabelOpacity)
        Text(verbatim: figures.main.figure)
          .appFont(
            .system(size: PlanningMetrics.padFreeFigureSize, weight: .semibold).monospacedDigit()
          )
          .foregroundStyle(theme.contentPrimary)
          .lineLimit(1)
          .shrinksToFit(0.6)
          .accessibilityIdentifier("planning.hero.figure")
        Text(verbatim: figures.padSpan)
          .appFont(.system(size: PlanningMetrics.padFreeWordsSize))
          .opacity(PlanningMetrics.padFreeSpanOpacity)
        if !figures.padDeductions.isEmpty {
          Text(verbatim: figures.padDeductions)
            .appFont(.system(size: PlanningMetrics.padFreeDeductionsSize).monospacedDigit())
            .opacity(PlanningMetrics.padFreeDeductionsOpacity)
        }
        if let recovery = figures.recovery {
          Text(verbatim: recovery)
            .appFont(.system(size: PlanningMetrics.padFreeDeductionsSize))
            .accessibilityIdentifier("planning.free.recovery")
        }
      }
      .foregroundStyle(theme.contentSecondary)
      .multilineTextAlignment(.leading)
      .frame(maxWidth: .infinity, alignment: .leading)
      .padding(PlanningMetrics.padFreeInset + PlanningMetrics.cardEdge)
      .planningCardSurface()
      .contentShape(.rect)
    }
    .buttonStyle(.plain)
    .accessibilityElement(children: .contain)
    .accessibilityIdentifier("planning.free")
  }
}

/// The card «Сейчас свободно» at the top of Planning: white, with the theme's hairline, the sum
/// and what it is made of. Its title opens the whole block of the free sum — the day to count
/// to, the lines taken away, the cushion, «Сколько нужно в этом месяце». Content, never glass;
/// the figures stay in the primary ink, the words say what each one is.
struct PlanningFreeCard: View {
  @Environment(\.appTheme) private var theme
  @Environment(\.themeSurfaces) private var surfaces
  let figures: PlanningFreeFigures
  let showsColumns: Bool
  let open: () -> Void

  var body: some View {
    VStack(alignment: .leading, spacing: PlanningMetrics.freeGap) {
      Button(action: open) {
        Text(verbatim: figures.title)
          .appFont(PlanningType.freeTitle)
          .foregroundStyle(theme.contentPrimary)
      }
      .buttonStyle(.plain)
      .accessibilityIdentifier("planning.free.open")
      if showsColumns {
        columns
      } else {
        metrics
      }
      if let recovery = figures.recovery {
        Text(verbatim: recovery)
          .appFont(PlanningType.freeWords)
          .secondaryInk()
          .fixedSize(horizontal: false, vertical: true)
          .accessibilityIdentifier("planning.free.recovery")
      }
      Text(verbatim: figures.hint)
        .appFont(PlanningType.freeHint)
        .secondaryInk()
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(PlanningMetrics.freeInset + PlanningMetrics.cardEdge)
    .planningCardSurface()
    .accessibilityElement(children: .contain)
    .accessibilityIdentifier("planning.free")
  }

  private var columns: some View {
    HStack(alignment: .center, spacing: 0) {
      VStack(alignment: .leading, spacing: PlanningMetrics.figureGap) {
        Text(verbatim: figures.main.figure)
          .appFont(PlanningType.freeFigure)
          .foregroundStyle(theme.contentPrimary)
          .lineLimit(1)
          .shrinksToFit(0.6)
          .accessibilityIdentifier("planning.hero.figure")
        Text(verbatim: figures.main.words)
          .appFont(PlanningType.freeWords)
          .secondaryInk()
          .lineLimit(1)
      }
      .fixedSize()
      .padding(.trailing, PlanningMetrics.freeFirstTrailing)
      ForEach(Array(figures.columns.enumerated()), id: \.element.id) { index, column in
        Rectangle()
          .fill(theme.borderOutline)
          .frame(width: 1, height: PlanningMetrics.dividerHeight)
          .accessibilityHidden(true)
        VStack(alignment: .leading, spacing: PlanningMetrics.figureGap) {
          Text(verbatim: column.figure)
            .appFont(PlanningType.freeColumn)
            .foregroundStyle(theme.contentPrimary)
            .lineLimit(1)
            .shrinksToFit(0.7)
          Text(verbatim: column.words)
            .appFont(PlanningType.freeWords)
            .secondaryInk()
            .lineLimit(2)
            .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.leading, PlanningMetrics.freeColumnSide)
        .padding(
          .trailing, index == figures.columns.count - 1 ? 0 : PlanningMetrics.freeColumnSide
        )
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("planning.free.\(column.id)")
      }
      if figures.columns.isEmpty { Spacer(minLength: 0) }
    }
    .accessibilityIdentifier("planning.free.columns")
  }

  private var metrics: some View {
    HStack(alignment: .top, spacing: PlanningMetrics.metricGap) {
      ForEach(figures.metrics, id: \.id) { metric in
        VStack(alignment: .leading, spacing: PlanningMetrics.metricLineGap) {
          Text(verbatim: metric.figure)
            .appFont(PlanningType.metricFigure)
            .foregroundStyle(theme.contentPrimary)
            .lineLimit(1)
            .shrinksToFit(0.6)
            .accessibilityIdentifier("planning.metric.\(metric.id).figure")
          Text(verbatim: metric.words)
            .appFont(PlanningType.freeWords)
            .secondaryInk()
            .lineLimit(2)
            .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("planning.metric.\(metric.id)")
      }
    }
    .accessibilityIdentifier("planning.free.metrics")
  }
}

/// The free sum on a phone's width, as its frame draws it: one line of 13 medium under the title,
/// «Сейчас свободно 41 600 ₽ · до 1 386 ₽/день», which opens the whole block of the free sum.
struct PlanningFreeLine: View {
  @Environment(\.appTheme) private var theme
  let figures: PlanningFreeFigures
  var phoneDesign = false
  let open: () -> Void

  var body: some View {
    Button(action: open) {
      Text(verbatim: figures.line)
        .appFont(phoneDesign ? PlanningPhoneMetrics.freeLine : PlanningType.phoneLine)
        .foregroundStyle(theme.contentPrimary)
        .multilineTextAlignment(.leading)
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
        .frame(minHeight: phoneDesign ? PlanningPhoneMetrics.lineHeight : nil)
        .phoneTouchLabel(height: PlanningPhoneMetrics.lineHeight)
    }
    .buttonStyle(.plain)
    .phoneTouchLayout(height: PlanningPhoneMetrics.lineHeight)
    .accessibilityIdentifier("planning.free.line")
  }
}

extension View {
  /// The surface of a card of Planning: the theme's card colour, its hairline at 1 pt, radius 12
  /// (22 on touch devices, as their cards), the separator edge too under «Увеличить контраст».
  func planningCardSurface(phone: Bool = false) -> some View {
    modifier(PlanningCardSurface(phone: phone))
  }
}

private struct PlanningCardSurface: ViewModifier {
  var phone = false
  @Environment(\.appTheme) private var theme
  @Environment(\.themeSurfaces) private var surfaces
  @Environment(\.colorSchemeContrast) private var contrast

  func body(content: Content) -> some View {
    let shape = RoundedRectangle(
      cornerRadius: phone ? PlanningPhoneMetrics.cardRadius : ContentCard.cornerRadius)
    content
      .background(phone ? theme.surfaceCard : surfaces.card, in: shape)
      .overlay {
        shape.strokeBorder(
          phone ? theme.borderHairline : surfaces.cardBorder,
          lineWidth: phone ? PlanningPhoneMetrics.cardBorder : PlanningMetrics.cardEdge)
        if contrast == .increased { shape.strokeBorder(.separator, lineWidth: 1) }
      }
  }
}
