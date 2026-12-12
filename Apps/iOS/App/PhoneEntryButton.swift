import SwiftUI

/// The round «+» that brings up the entry line. It floats on the right: just above the bar of
/// the sections on a phone, in the bottom corner of the screen on a tablet, which has a
/// sidebar instead of a bar. Tapping it shows the line and gives it the keyboard — nothing else
/// does.
struct PhoneEntryButton: View {
  let gate: PhoneEntryGate
  let title: String

  @Environment(\.themeSurfaces) private var surfaces

  /// The width and height of the button.
  static let diameter: CGFloat = PhoneMetrics.plusDiameter
  /// The gap between the button and the pill of the bar below it, and the margin to the right
  /// edge of the screen — the bar's own.
  static let gapAboveBar: CGFloat = PhoneMetrics.plusGap
  static let sideMargin: CGFloat = PhoneMetrics.screenMargin
  static let cornerMargin: CGFloat = 16
  /// The room scrolling content keeps at its bottom so its last controls can be scrolled out
  /// from under the button (the button and the gap around it).
  static let scrollClearance: CGFloat = diameter + gapAboveBar

  /// The room under the button: 10 above the bar when the bar is at the bottom (the measured
  /// bar runs from the top of its pill to the edge of the safe area), the margin of the corner
  /// when not.
  static func bottomPadding(placement: NavLayout.Placement, barHeight: CGFloat) -> CGFloat {
    placement == .bottom ? barHeight + gapAboveBar : cornerMargin
  }

  var body: some View {
    Button {
      gate.send(.plusTapped)
    } label: {
      // The glyph of the design (Figma 561:99260), a vector from the catalog.
      Image("PhoneEntryPlus")
        .renderingMode(.template)
        .foregroundStyle(surfaces.onAccent)
        .frame(width: PhoneMetrics.plusIconSize, height: PhoneMetrics.plusIconSize)
        .frame(width: Self.diameter, height: Self.diameter)
        .background(surfaces.accent, in: .circle)
        .shadow(
          color: .black.opacity(PhoneMetrics.plusShadowOpacity),
          radius: PhoneMetrics.plusShadowRadius, y: PhoneMetrics.plusShadowY
        )
        .contentShape(.circle)
    }
    .buttonStyle(.plain)
    .accessibilityLabel(Text(verbatim: title))
    .accessibilityIdentifier("entry.plus")
  }
}
