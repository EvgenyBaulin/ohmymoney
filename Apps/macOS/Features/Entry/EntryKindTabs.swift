import AppCore
import SwiftUI

/// The kinds of an operation as segments of one rounded track — «Расход», «Доход», «Перевод» …
/// — the chosen one on a chip of the theme's card colour, edged, with its name in the primary
/// colour, the others quiet. The chosen kind is told by the chip, the weight and the selected
/// trait, never by colour alone. Each segment keeps the identifier of the tile it replaces
/// (`entry.kind.<kind>`). The ↓ panel's segments are as wide as their names; the form's share
/// the column equally (`EntryKindTrackMetrics`).
struct EntryKindTabs: View {
  let tiles: [EntryKindTile]
  /// `nil`: none chosen yet — the form before its kind is picked.
  let chosen: EntryKindTile?
  let title: (EntryKindTile) -> String
  /// The kinds that may not be changed now: money came back for a part, or it is a count's
  /// difference. The chosen one stays pressable.
  let locked: Bool
  var metrics: EntryKindTrackMetrics = .panel
  /// Segments after the kinds that are not kinds of an operation but ways of entering one — a
  /// contribution to a goal, a payment of a debt (Figma 132:139622, 132:139624).
  var modes: [Mode] = []
  let choose: (EntryKindTile) -> Void

  struct Mode: Identifiable {
    let id: String
    let title: String
    let isChosen: Bool
    let action: () -> Void
  }
  @Environment(\.themeSurfaces) private var surfaces
  @Environment(\.appTheme) private var theme
  @Environment(\.colorScheme) private var colorScheme

  /// The chip of the chosen kind. In the dark themes the card and the track are one colour, and
  /// the chip would vanish into it: there it is lifted with a light veil, so the chosen kind
  /// stands out as it does on the white chip of the light themes.
  static func chipFill(card: Color, scheme: ColorScheme) -> Color {
    scheme == .dark ? Color.white.opacity(0.16) : card
  }

  var body: some View {
    Group {
      if metrics.equalWidths {
        // The form: every kind in sight, all of one width; a long name takes a second line
        // rather than a scroll that would hide a kind.
        track(scrolls: false)
      } else {
        // The tabs share the track when their names fit in it; on a phone, where the Russian
        // «Возврат покупки» and «Возврат денег» do not, the track scrolls sideways instead of
        // squeezing a name out of sight.
        ViewThatFits(in: .horizontal) {
          track(scrolls: false)
          ScrollView(.horizontal, showsIndicators: false) { track(scrolls: true) }
        }
      }
    }
    .padding(metrics.inset)
    .background(
      theme.surfaceSegmented, in: RoundedRectangle(cornerRadius: metrics.trackRadius)
    )
    .accessibilityElement(children: .contain)
    .accessibilityIdentifier("entry.kind.track")
  }

  private func track(scrolls: Bool) -> some View {
    HStack(spacing: metrics.equalWidths ? 2 : 0) {
      ForEach(tiles, id: \.self) { tile in
        let isChosen = tile == chosen
        segment(
          title: title(tile), isChosen: isChosen, scrolls: scrolls,
          identifier: Self.identifier(of: tile), disabled: locked && !isChosen
        ) { choose(tile) }
      }
      ForEach(modes) { mode in
        segment(
          title: mode.title, isChosen: mode.isChosen, scrolls: scrolls,
          identifier: "entry.kind.\(mode.id)", disabled: locked && !mode.isChosen,
          action: mode.action)
      }
    }
    .fixedSize(horizontal: false, vertical: true)
  }

  private func segment(
    title: String, isChosen: Bool, scrolls: Bool, identifier: String, disabled: Bool,
    action: @escaping () -> Void
  ) -> some View {
    Button(action: action) {
      Text(verbatim: title)
        .appFont(
          AppFont.system(
            size: metrics.text,
            weight: isChosen ? .semibold : (metrics.equalWidths ? .medium : .regular))
        )
        .foregroundStyle(isChosen ? surfaces.primary : surfaces.secondary)
        .multilineTextAlignment(.center)
        .lineLimit(metrics.equalWidths ? 2 : 1)
        .fixedSize(horizontal: !metrics.equalWidths, vertical: true)
        .padding(.horizontal, metrics.horizontal)
        .padding(.vertical, metrics.vertical)
        .frame(maxWidth: scrolls ? nil : .infinity, maxHeight: .infinity)
        .background {
          if isChosen {
            RoundedRectangle(cornerRadius: metrics.chipRadius)
              .fill(Self.chipFill(card: surfaces.card, scheme: colorScheme))
              .strokeBorder(surfaces.cardBorder, lineWidth: 1)
          }
        }
        .contentShape(RoundedRectangle(cornerRadius: metrics.chipRadius))
    }
    .buttonStyle(.plain)
    .disabled(disabled)
    .accessibilityAddTraits(isChosen ? .isSelected : [])
    .accessibilityIdentifier(identifier)
  }

  /// The kinds in the order the design draws them: «Расход», «Доход», «Перевод», «Возврат
  /// покупки», «Возврат денег».
  static let designOrder: [EntryKindTile] = [
    .kind(.expense), .kind(.income), .transfer, .kind(.refund), .kind(.reimbursement),
  ]

  /// The identifier of a tab: the one the tile of the side form has.
  static func identifier(of tile: EntryKindTile) -> String {
    switch tile {
    case .kind(let kind): "entry.kind.\(kind.rawValue)"
    case .transfer: "entry.kind.transfer"
    }
  }
}
