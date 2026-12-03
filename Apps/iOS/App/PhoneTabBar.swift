import SwiftUI

/// The colours of the bar: the `tab/*` tokens of the theme in the scheme on view. The theme
/// itself is the one the environment carries (the first, until the owner chooses another);
/// «Увеличить контраст» always means the contrast theme.
struct NavBarColors {
  let background: Color
  let icon: Color
  let activeContent: Color
  let pill: Color

  init(
    theme: AppThemeColors, colorScheme: ColorScheme, contrast: ColorSchemeContrast
  ) {
    let resolved = ThemeResolver.resolve(
      theme: theme.id, colorScheme: colorScheme, increasedContrast: contrast == .increased)
    background = resolved.tabBackground
    icon = resolved.tabIcon
    activeContent = resolved.tabActiveContent
    pill = resolved.accentDefault
  }
}

/// Whether the bottom bar names only the open tab (a setting of «Оформление» on the phone). Off by
/// default: every tab shows its name. Kept on the device, not carried by the archive.
enum PhoneTabLabels {
  static let activeOnlyKey = "phone.tabLabels.activeOnly"
}

/// One section of the bar: a line icon with its name under it; the open one sits in a pill of the
/// accent (Figma 54:3627). The name is also the accessibility label of the inactive ones.
struct NavBarButton: View {
  let title: String
  let symbol: String
  /// The icon of the design in the asset catalog (Figma 628:52335…), drawn instead of `symbol`;
  /// a section the design has no icon for keeps its symbol.
  var asset: String?
  let isActive: Bool
  let colors: NavBarColors
  /// Every tab shows its name under the symbol; the open one sits in the pill. When off, only the
  /// open tab has a name, beside its symbol.
  var labelsOnAll = false
  let action: () -> Void

  init(
    title: String, symbol: String, asset: String? = nil, isActive: Bool, colors: NavBarColors,
    labelsOnAll: Bool = false, action: @escaping () -> Void
  ) {
    self.title = title
    self.symbol = symbol
    self.asset = asset
    self.isActive = isActive
    self.colors = colors
    self.labelsOnAll = labelsOnAll
    self.action = action
  }

  /// The least height of a tab: the symbol with its name under it inside the pill, the same for
  /// the open tab and the rest. A name of two lines makes the tabs, and the bar, taller.
  static let tabHeight: CGFloat = PhoneMetrics.tabHeight
  /// The one size of every name under an icon: 10 pt (Figma 628:52337). A name too long for its
  /// tab («Планирование» at 10 pt does not fit) stays on its one line and is drawn smaller rather
  /// than broken in the middle of the word (owner, 03.12).
  static let labelPointSize: CGFloat = PhoneMetrics.tabLabelPoints
  /// The most lines a name takes.
  static let labelLines = 1
  /// How far a name too long for its tab may be drawn smaller to stay whole on its line.
  static let labelMinimumScale: CGFloat = 0.6

  static func horizontalPadding(isActive: Bool, labelsOnAll: Bool) -> CGFloat {
    if labelsOnAll { return 0 }
    return isActive ? 14 : 10
  }

  @ViewBuilder
  private var icon: some View {
    if let asset {
      Image(asset)
        .renderingMode(.template)
        .resizable()
        .frame(width: PhoneMetrics.tabIcon, height: PhoneMetrics.tabIcon)
    } else {
      Image(systemName: symbol)
        .imageScale(.large)
        .symbolVariant(.none)
    }
  }

  var body: some View {
    Button(action: action) {
      Group {
        if labelsOnAll {
          VStack(spacing: PhoneMetrics.tabIconGap) {
            icon
            Text(verbatim: title)
              // One size for every tab name; only a name too long for its tab is drawn smaller,
              // whole on one line. The open tab is semibold, the rest regular.
              .appFont(
                AppFont.system(size: Self.labelPointSize, weight: isActive ? .semibold : .regular)
              )
              .lineLimit(Self.labelLines)
              .minimumScaleFactor(Self.labelMinimumScale)
              .multilineTextAlignment(.center)
          }
        } else {
          HStack(spacing: 6) {
            icon
            if isActive {
              Text(verbatim: title)
                .appFont(.footnote.weight(.semibold))
                .lineLimit(1)
                .minimumScaleFactor(0.8)
            }
          }
        }
      }
      .foregroundStyle(isActive ? colors.activeContent : colors.icon)
      .padding(.horizontal, Self.horizontalPadding(isActive: isActive, labelsOnAll: labelsOnAll))
      .frame(minWidth: 44, minHeight: labelsOnAll ? Self.tabHeight : 44)
      .background {
        if isActive {
          RoundedRectangle(cornerRadius: PhoneMetrics.tabRadius, style: .continuous)
            .fill(colors.pill)
        }
      }
      .contentShape(Rectangle())
    }
    .buttonStyle(.plain)
    .accessibilityLabel(Text(verbatim: title))
    .accessibilityAddTraits(isActive ? [.isSelected] : [])
    .animation(.snappy(duration: 0.2), value: isActive)
  }
}

/// The bar at the bottom of the phone: four sections the owner chose and «Ещё». The entry bar
/// floats above it; the screens above fade into the colour of the page over the last stretch above it.
struct PhoneTabBar: View {
  let layout: NavLayout
  let router: PhoneRouter
  let title: (NavItem) -> String
  let moreTitle: String

  @Environment(\.appTheme) private var theme
  @Environment(\.colorScheme) private var colorScheme
  @Environment(\.colorSchemeContrast) private var contrast
  @Environment(\.dynamicTypeSize) private var dynamicTypeSize
  @AppStorage(PhoneTabLabels.activeOnlyKey) private var activeLabelOnly = false

  /// The height of the fade the screens wear above the bar: the fade of the design is 200 high
  /// down to the bottom edge of the screen (Figma 49:23019), the bar and its margin take the
  /// last 86.
  static let fadeHeight: CGFloat =
    200 - PhoneMetrics.barHeight - PhoneMetrics.barBottomMargin
  /// The room the tabs keep inside the bar at each side (Figma 54:3627).
  static let innerPadding: CGFloat = PhoneMetrics.barPaddingHorizontal
  /// The icon of the design for a section; `nil` for one the design has no icon for.
  static func asset(for item: NavItem) -> String? {
    switch item {
    case .overview: "PhoneTabOverview"
    case .operations: "PhoneTabOperations"
    case .planning: "PhoneTabPlanning"
    case .accounts: "PhoneTabAccounts"
    default: nil
    }
  }
  /// The bar's bottom margin is counted from the edge of the screen; the safe area under the
  /// bar (the home indicator) is already there, so the bar takes the difference (it may be
  /// negative: the bar then stands over the indicator's zone, as in the design).
  var bottomPadding: CGFloat { PhoneMetrics.barBottomMargin - safeBottom }
  /// The height of the safe area under the bar, measured by the host.
  var safeBottom: CGFloat = 0

  var body: some View {
    let colors = NavBarColors(theme: theme, colorScheme: colorScheme, contrast: contrast)
    // Accessibility text sizes need the active label alone: five enlarged names cannot share
    // a 375 pt row and would overlap or hide another section.
    let labelsOnAll =
      !activeLabelOnly
      && dynamicTypeSize != .xLarge
      && dynamicTypeSize != .xxLarge
      && !dynamicTypeSize.isAccessibilitySize
    HStack(spacing: PhoneMetrics.barGap) {
      ForEach(layout.visible) { item in
        NavBarButton(
          title: title(item), symbol: item.symbol, asset: Self.asset(for: item),
          isActive: router.current == item,
          colors: colors, labelsOnAll: labelsOnAll
        ) { router.open(nav: item) }
        .frame(maxWidth: router.current == item && !labelsOnAll ? nil : .infinity)
        // Only a bar that labels the active tab alone lets it widen; with every label shown the
        // tabs share the width equally, or the active one squeezed the rest to «Tra…».
        .layoutPriority(router.current == item && !labelsOnAll ? 1 : 0)
      }
      NavBarButton(
        title: moreTitle, symbol: "ellipsis", asset: "PhoneTabMore",
        isActive: router.isMoreLit(visible: layout.visible),
        colors: colors, labelsOnAll: labelsOnAll
      ) { router.open(PhoneRoute(tab: .more)) }
      .frame(
        maxWidth: router.isMoreLit(visible: layout.visible) && !labelsOnAll ? nil : .infinity
      )
      .layoutPriority(router.isMoreLit(visible: layout.visible) && !labelsOnAll ? 1 : 0)
    }
    .padding(.horizontal, Self.innerPadding)
    .padding(.vertical, PhoneMetrics.barPaddingVertical)
    // The bar is chrome of a fixed height with five tabs in one row: its names follow the system's
    // text size up to «xxLarge», as the system's own tab bar does, and stay there at the
    // accessibility sizes, where five names no longer fit one row.
    .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    .background(
      colors.background,
      in: RoundedRectangle(cornerRadius: PhoneMetrics.barRadius, style: .continuous)
    )
    // The bar floats: 22 from the sides, 20 from the bottom edge of the screen; the design
    // gives it no shadow.
    .padding(.horizontal, PhoneMetrics.barSideMargin)
    .padding(.bottom, bottomPadding)
  }
}

/// The fade over the bottom of a screen that stands above the bar of the phone: the colour of
/// the page, from clear to solid, so the content goes under the bar and not through it.
struct NavBarFade: View {
  @Environment(\.themeSurfaces) private var surfaces

  var body: some View {
    LinearGradient(
      colors: [surfaces.background.opacity(0), surfaces.background],
      startPoint: .top, endPoint: .bottom
    )
    .frame(height: PhoneTabBar.fadeHeight)
    .allowsHitTesting(false)
  }
}

private struct NavBarFadesKey: EnvironmentKey {
  static let defaultValue = false
}

extension EnvironmentValues {
  /// Whether the screens fade into the page over their bottom edge: the bar of the phone is
  /// under them. A view never given a value does not fade.
  var fadesOverNavBar: Bool {
    get { self[NavBarFadesKey.self] }
    set { self[NavBarFadesKey.self] = newValue }
  }
}
