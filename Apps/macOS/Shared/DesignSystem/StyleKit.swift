import SwiftUI

/// The shared parts of the one style of the app (Figma «единый стиль»): every screen takes its
/// cards, buttons, switches, chips and row icons from here instead of drawing its own. All of
/// it is content or control chrome painted from the theme — never glass (`GlassSurfaces.swift`
/// owns that) — and nothing here holds a meaning in colour alone: a status always carries its
/// words, a selected chip and a selected tab differ in fill and weight too.

/// The numbers of the one style, as the design file draws them on the Mac (Overview master,
/// 1440 × 900): every screen lays its cards, buttons and gaps out by these, so a screen and its
/// frame agree to the point. The phone and the tablet keep their own where their frames differ.
/// The gaps of the phone's screens to the rounded edges of the display: one number for the page
/// of every screen, the floating bar of the sections and the «+» above it, so nothing sits at the
/// very edge of the glass. The iPad and the Mac keep their own margins.
enum PhoneMetrics {
  /// The margin at each side of a page and of the page header: 16 (Figma 56:40592, cards of 5:8097
  /// at x = 16 of 440).
  static let screenMargin: CGFloat = 16

  // The page header (Figma 56:40592): a large title and one action, 12 above and 8 below.
  static let headerTop: CGFloat = 12
  static let headerBottom: CGFloat = 8
  static let headerTitlePoints: CGFloat = 34
  static let headerActionPoints: CGFloat = 15

  // The bar of the tabs (Figma 54:3627 / 56:40604): 396 × 66 of 440, radius 32.
  /// The margin of the bar at each side of the screen (x = 22).
  static let barSideMargin: CGFloat = 22
  /// The bar's bottom edge from the bottom edge of the screen (936 of 956).
  static let barBottomMargin: CGFloat = 20
  static let barHeight: CGFloat = 66
  static let barRadius: CGFloat = 32
  static let barPaddingHorizontal: CGFloat = 7
  static let barPaddingVertical: CGFloat = 5
  static let barGap: CGFloat = 3
  /// One tab: 56 high, radius 25, a 22 pt icon and a 10 pt name 2 below it.
  static let tabHeight: CGFloat = 56
  static let tabRadius: CGFloat = 25
  static let tabIcon: CGFloat = 22
  static let tabIconGap: CGFloat = 2
  static let tabLabelPoints: CGFloat = 10

  // The round «+» (Figma 628:52359): 56, its glyph 16.9667 of 26 (Figma 561:99260), the shadow
  // 0 / 4 / 8 at 16 %, 10 above the bar and 16 from the right edge.
  static let plusDiameter: CGFloat = 56
  static let plusIconSize: CGFloat = 26  // Figma 628:52359
  static let plusGap: CGFloat = 10
  static let plusShadowOpacity: Double = 0.16
  static let plusShadowRadius: CGFloat = 8
  static let plusShadowY: CGFloat = 4
}

enum StyleMetrics {
  /// The margins of the content of a window: 28 at the sides, 22 above, 24 below.
  static let pageSide: CGFloat = 28
  static let pageTop: CGFloat = 22
  static let pageBottom: CGFloat = 24
  /// The gap between the parts of a page stacked one above the other — the header, the main
  /// card, each row of tiles, the name of a group.
  static let stackGap: CGFloat = 10
  /// The gap between two tiles side by side.
  static let columnGap: CGFloat = 14
  /// The narrowest a tile is drawn: four of them fill 1,150 pt of content.
  static let tileMinWidth: CGFloat = 277

  /// A tile: 14 of margin, 6 between its lines, radius 12, a 1 pt outline.
  static let tilePadding: CGFloat = 14
  static let tileGap: CGFloat = 6
  static let cardRadius: CGFloat = 12
  static let cardBorder: CGFloat = 1

  /// The main card: 20 × 12 of margin, the stripe 4 × 56 rounded 2 and 16 from the words, 3
  /// between its three lines.
  static let mainCardHorizontal: CGFloat = 20
  static let mainCardVertical: CGFloat = 12
  static let mainCardGap: CGFloat = 16
  static let stripeWidth: CGFloat = 4
  static let stripeHeight: CGFloat = 56
  static let stripeRadius: CGFloat = 2
  static let mainCardLineGap: CGFloat = 3

  /// A status label: a 6 pt dot 5 from its words, 8 × 3 of margin, a capsule.
  static let statusDot: CGFloat = 6
  static let statusGap: CGFloat = 5
  static let statusHorizontal: CGFloat = 8
  static let statusVertical: CGFloat = 3

  /// A button of the header of a window: 16 × 9 of margin, radius 10, 8 between buttons.
  static let headerButtonHorizontal: CGFloat = 16
  static let headerButtonVertical: CGFloat = 9
  static let headerButtonRadius: CGFloat = 10
  static let headerButtonGap: CGFloat = 8

  /// A button inside a row of a card («Провести», «Распределить…»): 16 × 8, radius 8, outlined.
  static let rowButtonHorizontal: CGFloat = 16
  static let rowButtonVertical: CGFloat = 8
  static let rowButtonRadius: CGFloat = 8

  /// The name of a group of tiles and its chevron: 8 apart, the chevron 12 pt.
  static let groupNameGap: CGFloat = 8
  static let groupChevron: CGFloat = 12

  /// «Что сделать сейчас»: 16 at the sides, 14 above, 8 below, 4 between header and rows; a row
  /// 8 above and below, 12 between dot, words and button; the dot 8 pt.
  static let doNowHorizontal: CGFloat = 16
  static let doNowTop: CGFloat = 14
  static let doNowBottom: CGFloat = 8
  static let doNowGap: CGFloat = 4
  static let doNowRowVertical: CGFloat = 8
  static let doNowRowGap: CGFloat = 12
  static let doNowDot: CGFloat = 8

  /// A part of a sum («На счетах», «Обязательные платежи»): 160 × 62, radius 9, 8 of margin, 3
  /// between figure and words, 8 between parts, 6 above and below the row.
  static let partWidth: CGFloat = 160
  static let partHeight: CGFloat = 62
  static let partRadius: CGFloat = 9
  static let partPadding: CGFloat = 8
  static let partLineGap: CGFloat = 3
  static let partGap: CGFloat = 8
  static let partsVertical: CGFloat = 6

  /// A compact tile — one figure of a pair: 12 of margin, 3 between its three lines.
  static let compactTilePadding: CGFloat = 12
  static let compactTileGap: CGFloat = 3

  /// Inside a line of a tile: 4 between an amount, its arrow and its percent; the arrow and the
  /// symbol of a status 12 pt, the symbol of a quality 14.
  static let tileInlineGap: CGFloat = 4
  static let tileIcon: CGFloat = 12
  static let qualityIcon: CGFloat = 14
  /// A bar of a tile (a limit, a share): 6 tall, fully rounded, 4 under the line of a limit and
  /// 3 under the line of a category, 8 before the status of a limit.
  static let tileBarHeight: CGFloat = 6
  static let limitBarGap: CGFloat = 4
  static let shareBarGap: CGFloat = 3
  static let limitStatusGap: CGFloat = 8
  /// The bar of a category: 330 at most, as the phone draws it.
  static let shareBarWidth: CGFloat = 330
  /// A chip of a tile («просрочен»): 9 × 3 of margin, its symbol 4 from its word.
  static let chipHorizontal: CGFloat = 9
  static let chipVertical: CGFloat = 3

  /// The bar of a limit: 400 on the Mac and a tablet, 220 on a phone; never wider than the line
  /// leaves it.
  static func limitBarWidth(_ idiom: LayoutIdiom) -> CGFloat {
    idiom == .phone ? 220 : 400
  }
}

/// The type of the one style, as the design names it in points at «Обычный»; each grows with the
/// size of the text chosen in Settings like every other font (`AppFont`). The Mac writes the
/// system's text styles, which macOS draws at these very points; a phone and a tablet write the
/// points themselves, since the styles of iOS are drawn several points larger than their frames.
enum StyleType {
  /// «Обзор», «Операции»: 22 bold.
  static let screenTitle = type(.title, 22).bold()
  /// The caption of the main card: 12 medium.
  static let mainCaption = type(.callout, 12).weight(.medium)
  /// The figure of the main card and of a tile: 24 bold.
  static let mainFigure = AppFont.system(size: 24, weight: .bold).monospacedDigit()
  /// The line under the main figure: 13.
  static let mainLine = type(.body, 13).monospacedDigit()
  /// A status label: 11.5 semibold.
  static let status = AppFont.system(size: 11.5, weight: .semibold)
  /// A button of the header: 13 medium.
  static let headerButton = type(.body, 13).weight(.medium)
  /// A button in a row of a card: 11.
  static let rowButton = type(.subheadline, 11)
  /// The title of a tile: 15 semibold.
  static let tileTitle = type(.title3, 15).weight(.semibold)
  /// A line of a tile: 12.
  static let tileRow = type(.callout, 12)
  /// The grey hint under a figure of a tile: 11.
  static let tileHint = type(.subheadline, 11)
  /// The name of a group of tiles and the title of «Что сделать сейчас»: 14 semibold.
  static let groupName = AppFont.system(size: 14, weight: .semibold)
  /// A row of «Что сделать сейчас»: 13 medium over 12.
  static let rowTitle = type(.body, 13).weight(.medium)
  static let rowDetail = type(.callout, 12)
  /// The second figure of a card («41 600 ₽ на 30 дней»): 16 bold; a part's figure 16 semibold
  /// over its words in 10.
  static let cardSubtitle = AppFont.system(size: 16, weight: .bold).monospacedDigit()
  static let partFigure = AppFont.system(size: 16, weight: .semibold).monospacedDigit()
  static let partLabel = type(.footnote, 10)
  /// The figure of a line of a tile («84 300 ₽», «9 800 / 8 000 ₽»): 12 medium.
  static let tileRowFigure = type(.callout, 12).weight(.medium).monospacedDigit()
  /// A chip, the word of a status, the name of a quality: 11 medium.
  static let tileHintMedium = type(.subheadline, 11).weight(.medium)
  /// The bottom line of a tile («Разница»): 15, its figure 15 bold.
  static let tileTotal = type(.title3, 15)
  static let tileTotalFigure = type(.title3, 15).bold().monospacedDigit()
  /// A range of a tile («от 18 000 до 26 000 ₽») and the figure of a compact tile: 18 bold.
  static let tileFigure = AppFont.system(size: 18, weight: .bold).monospacedDigit()
  /// The name and the caption of a compact tile: 11, secondary.
  static let compactTitle = type(.subheadline, 11)

  /// The system's text style on the Mac, whose «Обычный» it is to the point; the points of the
  /// frame on a phone and a tablet.
  private static func type(_ style: AppFont, _ points: CGFloat) -> AppFont {
    #if os(iOS)
      AppFont.system(size: points)
    #else
      style
    #endif
  }
}

/// What a status label says: its words always carry the meaning, the dot and the tint only
/// repeat it.
enum StatusTone: Hashable, CaseIterable {
  case good, attention, bad, neutral
}

/// The small rounded label of a status: «хватает», «просрочен», «превышен». A dot of the tone's
/// colour before the words, the words in the primary ink, on the tint of the tone — the words
/// always say what the colour says.
struct StatusLabel: View {
  @Environment(\.appTheme) private var theme
  let tone: StatusTone
  let text: String

  /// The colour of the dot.
  static func ink(_ tone: StatusTone, in theme: AppThemeColors) -> Color {
    switch tone {
    case .good: theme.statusPositive
    case .attention: theme.accentDefault
    case .bad: theme.statusNegative
    case .neutral: theme.contentSecondary
    }
  }

  /// The tint behind the words: a token of the theme, never the dot's colour faded by hand.
  static func tint(_ tone: StatusTone, in theme: AppThemeColors) -> Color {
    switch tone {
    case .good: theme.statusPositiveTint
    case .attention: theme.accentTint
    case .bad: theme.statusNegativeTint
    case .neutral: theme.contentSecondaryTint
    }
  }

  var body: some View {
    HStack(spacing: StyleMetrics.statusGap) {
      Circle()
        .fill(Self.ink(tone, in: theme))
        .frame(width: StyleMetrics.statusDot, height: StyleMetrics.statusDot)
        .accessibilityHidden(true)
      Text(verbatim: text)
        .appFont(StyleType.status)
        .foregroundStyle(theme.contentPrimary)
        .lineLimit(1)
    }
    .padding(.horizontal, StyleMetrics.statusHorizontal)
    .padding(.vertical, StyleMetrics.statusVertical)
    .background(Self.tint(tone, in: theme), in: Capsule())
    .fixedSize()
    .accessibilityElement(children: .combine)
  }
}

/// The white main card of a screen — calm, with a coloured stripe on the left and one line of
/// verdict. The coloured gradient card is only for «Капитал» and «Итоги» (`GradientCard`).
struct MainCard<Content: View>: View {
  @Environment(\.themeSurfaces) private var surfaces
  @Environment(\.colorSchemeContrast) private var contrast
  @Environment(\.appFontSize) private var fontSize
  @Environment(\.appTextScale) private var textScale
  @Environment(\.layoutIdiom) private var idiom
  let stripe: Color
  @ViewBuilder let content: Content

  /// The margins of the card: 20 × 12 on the Mac, 20 × 16 on a tablet, 14 × 16 on a phone.
  static func margins(_ idiom: LayoutIdiom) -> (horizontal: CGFloat, vertical: CGFloat) {
    let metrics = OverviewPageMetrics.of(idiom)
    return (metrics.mainHorizontal, metrics.mainVertical)
  }

  var body: some View {
    let shape = RoundedRectangle(cornerRadius: ContentCard.cornerRadius)
    HStack(alignment: .top, spacing: StyleMetrics.mainCardGap) {
      RoundedRectangle(cornerRadius: StyleMetrics.stripeRadius)
        .fill(stripe)
        // The stripe grows with the text it stands beside.
        .frame(
          width: StyleMetrics.stripeWidth,
          height: fontSize.points(fromRegular: StyleMetrics.stripeHeight, textScale: textScale)
        )
        .accessibilityHidden(true)
      content.frame(maxWidth: .infinity, alignment: .leading)
    }
    .padding(.vertical, Self.margins(LayoutIdiom.resolved(idiom)).vertical)
    .padding(.horizontal, Self.margins(LayoutIdiom.resolved(idiom)).horizontal)
    .background(surfaces.card, in: shape)
    .overlay {
      shape.strokeBorder(surfaces.cardBorder, lineWidth: StyleMetrics.cardBorder)
      if contrast == .increased { shape.strokeBorder(.separator, lineWidth: 1) }
    }
  }
}

/// The card with the theme's gradient: only «Капитал» and «Итоги» wear it. Its colours come
/// from the chosen theme, never from the screen.
struct GradientCard<Content: View>: View {
  @Environment(\.appTheme) private var theme
  @Environment(\.colorSchemeContrast) private var contrast
  /// 16 inside and the radius of a card by default; «Итоги» takes 20 and 22 on touch.
  var padding: CGFloat = 16
  var cornerRadius: CGFloat = ContentCard.cornerRadius
  @ViewBuilder let content: Content

  var body: some View {
    let shape = RoundedRectangle(cornerRadius: cornerRadius)
    content
      .foregroundStyle(theme.heroContent)
      .frame(maxWidth: .infinity, alignment: .leading)
      .padding(padding)
      .background(
        LinearGradient(
          colors: [theme.heroStart, theme.heroEnd], startPoint: .topLeading,
          endPoint: .bottomTrailing), in: shape
      )
      .overlay { if contrast == .increased { shape.strokeBorder(.separator, lineWidth: 1) } }
  }
}

/// The title of a screen, with its buttons at the right edge: the name of the screen, never the
/// name of its section.
struct ScreenTitleRow<Trailing: View>: View {
  let title: String
  @ViewBuilder let trailing: Trailing

  var body: some View {
    HStack(alignment: .firstTextBaseline, spacing: 12) {
      Text(verbatim: title)
        .appFont(StyleType.screenTitle)
        .accessibilityAddTraits(.isHeader)
      Spacer(minLength: 8)
      HStack(spacing: StyleMetrics.headerButtonGap) { trailing }
    }
  }
}

/// The one main button of a screen: the accent fill, the text on it, 13 medium, 16 × 9, radius 10.
struct PrimaryActionButtonStyle: ButtonStyle {
  @Environment(\.appTheme) private var theme
  @Environment(\.isEnabled) private var isEnabled

  func makeBody(configuration: Configuration) -> some View {
    configuration.label
      .appFont(StyleType.headerButton)
      .foregroundStyle(theme.contentOnAccent)
      .padding(.horizontal, StyleMetrics.headerButtonHorizontal)
      .padding(.vertical, StyleMetrics.headerButtonVertical)
      .background(theme.accentDefault, in: .rect(cornerRadius: StyleMetrics.headerButtonRadius))
      .contentShape(.rect(cornerRadius: StyleMetrics.headerButtonRadius))
      .opacity(isEnabled ? (configuration.isPressed ? 0.85 : 1) : 0.4)
  }
}

/// Every other button of the header of a screen: the neutral fill, the same size as the main one.
struct QuietActionButtonStyle: ButtonStyle {
  @Environment(\.appTheme) private var theme
  @Environment(\.isEnabled) private var isEnabled

  func makeBody(configuration: Configuration) -> some View {
    configuration.label
      .appFont(StyleType.headerButton)
      .foregroundStyle(theme.contentPrimary)
      .padding(.horizontal, StyleMetrics.headerButtonHorizontal)
      .padding(.vertical, StyleMetrics.headerButtonVertical)
      .background(theme.fillNeutral, in: .rect(cornerRadius: StyleMetrics.headerButtonRadius))
      .contentShape(.rect(cornerRadius: StyleMetrics.headerButtonRadius))
      .opacity(isEnabled ? (configuration.isPressed ? 0.8 : 1) : 0.4)
  }
}

/// A button inside a row of a card — «Провести», «Разобрать», «Распределить…»: the neutral fill
/// with an outline, 11 pt, 16 × 8, radius 8.
struct RowActionButtonStyle: ButtonStyle {
  @Environment(\.appTheme) private var theme
  @Environment(\.isEnabled) private var isEnabled

  func makeBody(configuration: Configuration) -> some View {
    let shape = RoundedRectangle(cornerRadius: StyleMetrics.rowButtonRadius)
    configuration.label
      .appFont(StyleType.rowButton)
      .foregroundStyle(theme.contentPrimary)
      .padding(.horizontal, StyleMetrics.rowButtonHorizontal)
      .padding(.vertical, StyleMetrics.rowButtonVertical)
      .background(theme.fillNeutral, in: shape)
      .overlay { shape.strokeBorder(theme.borderOutline, lineWidth: StyleMetrics.cardBorder) }
      .contentShape(shape)
      .opacity(isEnabled ? (configuration.isPressed ? 0.8 : 1) : 0.4)
  }
}

extension ButtonStyle where Self == RowActionButtonStyle {
  static var rowAction: RowActionButtonStyle { RowActionButtonStyle() }
}

extension ButtonStyle where Self == PrimaryActionButtonStyle {
  static var primaryAction: PrimaryActionButtonStyle { PrimaryActionButtonStyle() }
}

extension ButtonStyle where Self == QuietActionButtonStyle {
  static var quietAction: QuietActionButtonStyle { QuietActionButtonStyle() }
}

/// Tabs and periods: a grey track with the selected segment white. On the Mac it is as wide as
/// its content, not the window.
struct SegmentedTabs<Value: Hashable>: View {
  @Environment(\.appTheme) private var theme
  @Environment(\.themeSurfaces) private var surfaces
  let options: [(value: Value, title: String)]
  @Binding var selection: Value
  @Environment(\.dynamicTypeSize) private var textSize

  var body: some View {
    let column = textSize.isAccessibilitySize
    AdaptiveStack(columnAlignment: .center, spacing: 2) {
      ForEach(options.indices, id: \.self) { index in
        let option = options[index]
        let selected = option.value == selection
        Button {
          selection = option.value
        } label: {
          Text(verbatim: option.title)
            .appFont(.callout.weight(selected ? .semibold : .regular))
            .frame(maxWidth: column ? .infinity : nil)
            .padding(.horizontal, 12)
            .padding(.vertical, 5)
            .frame(maxWidth: Self.fillsWidth ? .infinity : nil)
            .background(selected ? surfaces.card : .clear, in: .rect(cornerRadius: 8))
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(selected ? .isSelected : [])
      }
    }
    .padding(2)
    .background(theme.surfaceSegmented, in: .rect(cornerRadius: 10))
    .fixedSize(horizontal: !Self.fillsWidth && !column, vertical: true)
  }

  /// A phone stretches the switch over the page; the Mac and the tablet keep it as wide as its
  /// words.
  static var fillsWidth: Bool {
    #if os(iOS)
      UIDevice.current.userInterfaceIdiom == .phone
    #else
      false
    #endif
  }
}

/// A filter: the chosen one is filled with the accent and bold, the others are grey.
struct FilterChip: View {
  @Environment(\.appTheme) private var theme
  let title: String
  let selected: Bool
  let action: () -> Void

  var body: some View {
    Button(action: action) {
      Text(verbatim: title)
        .appFont(.callout.weight(selected ? .semibold : .regular))
        .foregroundStyle(selected ? theme.contentOnAccent : .primary)
        .padding(.horizontal, 12)
        .padding(.vertical, 5)
        .background(selected ? theme.accentDefault : theme.surfaceSegmented, in: Capsule())
    }
    .buttonStyle(.plain)
    .accessibilityAddTraits(selected ? .isSelected : [])
  }
}

/// The round pastel icon at the start of a row: the drawing in `tint`, the tint faded behind
/// it. An account passes its own colour.
struct RowBadge: View {
  let symbol: String
  var tint: Color = .accentColor
  var size: CGFloat = 32

  var body: some View {
    Image(systemName: symbol)
      .font(.system(size: size * 0.45, weight: .semibold))  // font-fixed: scales with the badge
      .foregroundStyle(tint)
      .frame(width: size, height: size)
      .background(tint.opacity(0.16), in: Circle())
      .accessibilityHidden(true)
  }
}

extension View {
  /// Mac neutral actions use the design plate while iOS keeps its native button chrome.
  @ViewBuilder
  func neutralActionButton() -> some View {
    #if os(macOS)
      buttonStyle(.rowAction)
    #else
      buttonStyle(.bordered)
    #endif
  }
}

#if os(macOS)
  /// A checkbox keeps the neutral action plate even when its window is inactive.
  struct NeutralCheckboxToggleStyle: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
      Button {
        configuration.isOn.toggle()
      } label: {
        HStack(spacing: FieldPlateMetrics.gap) {
          Image("NeutralCheckboxCheck")
            .renderingMode(.template)
            .resizable()
            .frame(width: StyleMetrics.tileIcon, height: StyleMetrics.tileIcon)
            .opacity(configuration.isOn ? 1 : 0)
            .accessibilityHidden(true)
          configuration.label
        }
      }
      .buttonStyle(.rowAction)
      .accessibilityRepresentation {
        Toggle(isOn: configuration.$isOn) { configuration.label }
          .toggleStyle(.checkbox)
      }
    }
  }
#endif

extension View {
  /// The shared Mac checkbox replaces native accent-filled chrome without changing its binding.
  @ViewBuilder
  func neutralCheckbox() -> some View {
    #if os(macOS)
      toggleStyle(NeutralCheckboxToggleStyle())
    #else
      self
    #endif
  }
}
