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
  static let diameter: CGFloat = 56
  /// Figma 615:52897.
  static let iconSize: CGFloat = 26
  /// Figma 615:52897.
  static let shadowRadius: CGFloat = 8
  /// Figma 615:52897.
  static let shadowY: CGFloat = 4
  /// Figma 615:52897.
  static let shadowOpacity: Double = 0.16
  /// The gap between the button and the pill of the bar below it, and the margin to the right
  /// edge of the screen — the bar's own.
  static let gapAboveBar: CGFloat = 10
  static let sideMargin: CGFloat = PhoneMetrics.screenMargin
  static let cornerMargin: CGFloat = 16
  /// The room scrolling content keeps at its bottom so its last controls can be scrolled out
  /// from under the button (the button and the gap around it).
  static let scrollClearance: CGFloat = diameter + gapAboveBar

  /// The room under the button: above the pill of the bar when the bar is at the bottom (the
  /// measured bar includes 6 pt of its own above the pill), the margin of the corner when not.
  static func bottomPadding(placement: NavLayout.Placement, barHeight: CGFloat) -> CGFloat {
    placement == .bottom ? barHeight + gapAboveBar - 6 : cornerMargin
  }

  var body: some View {
    Button {
      gate.send(.plusTapped)
    } label: {
      Image(systemName: "plus")
        .appFont(AppFont.system(size: Self.iconSize, weight: .semibold))
        .foregroundStyle(surfaces.onAccent)
        .frame(width: Self.diameter, height: Self.diameter)
        .background(surfaces.accent, in: .circle)
        .shadow(
          color: .black.opacity(Self.shadowOpacity), radius: Self.shadowRadius, y: Self.shadowY)
        .contentShape(.circle)
    }
    .buttonStyle(.plain)
    .accessibilityLabel(Text(verbatim: title))
    .accessibilityIdentifier("entry.plus")
  }
}
