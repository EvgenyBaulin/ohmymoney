import AppCore
import SwiftUI

/// The numbers of a small segmented control of the design: a rounded track holding chips, the
/// chosen one on a card-coloured chip.
struct SegmentTrackMetrics: Equatable, Sendable {
  let inset: CGFloat
  let gap: CGFloat
  let trackRadius: CGFloat
  let chipRadius: CGFloat
  let horizontal: CGFloat
  let vertical: CGFloat
  /// The type of a name, in points at «Обычный».
  let text: CGFloat
  /// Whether the chosen chip is edged (`border/card`).
  let edgesChosen: Bool
  /// Whether a name carries the colour of its meaning also when it is not chosen.
  let inksUnchosen: Bool

  /// «Оценка расхода» of the ↓ panel, Figma 6:86504.
  static let qualityPanel = SegmentTrackMetrics(
    inset: 2, gap: 2, trackRadius: 10, chipRadius: 8, horizontal: 10, vertical: 7, text: 12,
    edgesChosen: true, inksUnchosen: true)
  /// «Оценка расхода» of the inspector, Figma 6:89271.
  static let qualityInspector = SegmentTrackMetrics(
    inset: 3, gap: 2, trackRadius: 10, chipRadius: 8, horizontal: 2, vertical: 5, text: 11,
    edgesChosen: false, inksUnchosen: false)
  /// «Карта · Счёт», Figma 6:86540 (the inspector's, 6:89302, is the same).
  static let payWith = SegmentTrackMetrics(
    inset: 2, gap: 2, trackRadius: 10, chipRadius: 8, horizontal: 10, vertical: 7, text: 12,
    edgesChosen: true, inksUnchosen: false)
  /// The room between a mark and the name of a segment, Figma 6:86505.
  static let markGap: CGFloat = 6
}

/// A segmented control as the design draws it: every choice a chip with its name (and a mark),
/// the chosen one lifted on the card colour and set in semibold. The chosen one is also told by
/// the selected trait, never by colour alone.
struct SegmentTrack<Value: Hashable>: View {
  let values: [Value]
  let chosen: Value?
  let metrics: SegmentTrackMetrics
  /// Whether the chips share the width of the track (a rating) or keep their names' (a pair).
  var expands: Bool = true
  var enabled: Bool = true
  let title: (Value) -> String
  /// The colour of a name; the quiet ink where `nil`.
  var ink: (Value) -> Color? = { _ in nil }
  var mark: ((Value) -> AnyView)? = nil
  let identifier: (Value) -> String
  let choose: (Value) -> Void
  @Environment(\.appTheme) private var theme
  @Environment(\.colorScheme) private var colorScheme

  var body: some View {
    HStack(spacing: metrics.gap) {
      ForEach(values, id: \.self) { value in
        let isChosen = value == chosen
        Button {
          choose(value)
        } label: {
          HStack(spacing: SegmentTrackMetrics.markGap) {
            if let mark { mark(value) }
            Text(verbatim: title(value))
              .appFont(
                AppFont.system(size: metrics.text, weight: isChosen ? .semibold : .medium)
              )
              .foregroundStyle(nameInk(value, chosen: isChosen))
              .lineLimit(1)
              .minimumScaleFactor(0.8)
          }
          .padding(.horizontal, metrics.horizontal)
          .padding(.vertical, metrics.vertical)
          .frame(maxWidth: expands ? .infinity : nil)
          .background {
            if isChosen {
              RoundedRectangle(cornerRadius: metrics.chipRadius)
                .fill(EntryKindTabs.chipFill(card: theme.surfaceCard, scheme: colorScheme))
                .overlay {
                  if metrics.edgesChosen {
                    RoundedRectangle(cornerRadius: metrics.chipRadius)
                      .strokeBorder(theme.borderCard, lineWidth: 1)
                  }
                }
            }
          }
          .contentShape(RoundedRectangle(cornerRadius: metrics.chipRadius))
        }
        .buttonStyle(.plain)
        .accessibilityLabel(Text(verbatim: title(value)))
        .accessibilityAddTraits(isChosen ? .isSelected : [])
        .accessibilityIdentifier(identifier(value))
      }
    }
    .padding(metrics.inset)
    .background(
      theme.surfaceSegmented, in: RoundedRectangle(cornerRadius: metrics.trackRadius)
    )
    .disabled(!enabled)
    .accessibilityElement(children: .contain)
  }

  private func nameInk(_ value: Value, chosen isChosen: Bool) -> Color {
    if isChosen {
      return ink(value) ?? theme.contentPrimary
    }
    return (metrics.inksUnchosen ? ink(value) : nil) ?? theme.contentSecondary
  }
}

/// The mark of a rating, as the design draws it (Figma 6:86506, 6:86512, 6:86518): a green disc
/// with a tick, a ring with a dash, a triangle — each with its name beside it, so no rating is
/// told by colour alone.
struct QualityMark: View {
  let quality: Quality
  @Environment(\.appTheme) private var theme

  var body: some View {
    switch quality {
    case .good:
      RoundedRectangle(cornerRadius: 8)
        .fill(theme.statusPositive)
        .frame(width: 16, height: 16)
        .overlay {
          Image("PhoneQualityGood")
            .resizable()
            .renderingMode(.template)
            .frame(width: 10, height: 10)
            .foregroundStyle(theme.surfaceCard)
        }
    case .neutral:
      Image("PhoneQualityNeutral")
        .resizable()
        .renderingMode(.template)
        .frame(width: 16, height: 16)
        .foregroundStyle(theme.contentSecondary)
    case .bad:
      Image("PhoneQualityBad")
        .resizable()
        .renderingMode(.template)
        .frame(width: 14, height: 12)
        .foregroundStyle(theme.contentWarning)
    }
  }
}
