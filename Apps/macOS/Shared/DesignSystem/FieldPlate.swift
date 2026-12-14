import SwiftUI

extension EnvironmentValues {
  @Entry var phoneEntryPanel: Bool = false
}

/// The grey plate a field of the editor stands on, as the design draws it: the neutral fill,
/// radius 10, 12 inside at each side, 8 between its text and its chevron. The phone and the
/// tablet draw it 46 tall with 15 pt text over a 13 pt label (Figma 6:141508); the Mac 36 tall
/// with 13 pt text over a 12 pt label (Figma 6:141397). The label stands 6 above the plate.
enum FieldPlateMetrics {
  /// Figma 6:141508 (phone) / 6:141397 (Mac).
  static var height: CGFloat {
    #if os(iOS)
      46
    #else
      36
    #endif
  }
  /// Figma 6:141508.
  static let radius: CGFloat = 10
  /// Figma 6:141508.
  static let horizontal: CGFloat = 12
  /// Text to chevron, Figma 6:141508.
  static let gap: CGFloat = 8
  /// Label to plate, Figma 6:141507.
  static let labelGap: CGFloat = 6
  /// The chevron, Figma 6:141515: a 10 × 5 frame, drawn by the vector of the design file.
  static let chevronWidth: CGFloat = 10
  static let chevronHeight: CGFloat = 5
  /// The text on the plate, in points at «Обычный».
  static var text: AppFont {
    #if os(iOS)
      AppFont.system(size: 15)
    #else
      AppFont.system(size: 13)
    #endif
  }
  /// The label over the plate, Figma 6:141507 (13) / 6:141396 (12).
  static var label: AppFont {
    #if os(iOS)
      AppFont.system(size: 13)
    #else
      AppFont.system(size: 12)
    #endif
  }
}

/// The chevron at the end of a plate that opens a menu: the vector of the design file
/// (`FieldChevron`), in the secondary ink.
struct FieldChevron: View {
  @Environment(\.appTheme) private var theme

  var body: some View {
    Image("FieldChevron")
      .renderingMode(.template)
      .resizable()
      .scaledToFit()
      // Figma 6:141515: the frame is 10 × 5 and the stroke overflows it by 16 % and 8 %.
      .frame(
        width: FieldPlateMetrics.chevronWidth * 1.16, height: FieldPlateMetrics.chevronHeight * 1.32
      )
      .frame(width: FieldPlateMetrics.chevronWidth, height: FieldPlateMetrics.chevronHeight)
      .foregroundStyle(theme.contentSecondary)
      .accessibilityHidden(true)
  }
}

/// The plate itself around what stands on it.
struct FieldPlate<Content: View>: View {
  @Environment(\.appTheme) private var theme
  @Environment(\.isEnabled) private var isEnabled
  @Environment(\.phoneEntryPanel) private var phoneEntryPanel
  @ViewBuilder let content: Content

  var body: some View {
    content
      .padding(
        .horizontal,
        phoneEntryPanel ? PhoneEntryPanelMetrics.fieldHorizontal : FieldPlateMetrics.horizontal
      )
      .padding(.vertical, phoneEntryPanel ? PhoneEntryPanelMetrics.fieldVertical : 0)
      .frame(
        maxWidth: .infinity,
        minHeight: phoneEntryPanel
          ? PhoneEntryPanelMetrics.touchTarget
          : FieldPlateMetrics.height,
        alignment: .leading
      )
      .background {
        if phoneEntryPanel {
          RoundedRectangle(cornerRadius: PhoneEntryPanelMetrics.fieldRadius)
            .fill(theme.surfaceSegmented)
            .padding(.vertical, PhoneEntryPanelMetrics.fieldHitInset)
        } else {
          RoundedRectangle(cornerRadius: FieldPlateMetrics.radius)
            .fill(theme.fillNeutral)
        }
      }
      .contentShape(
        .rect(
          cornerRadius: phoneEntryPanel
            ? PhoneEntryPanelMetrics.fieldRadius
            : FieldPlateMetrics.radius)
      )
      .opacity(isEnabled ? 1 : 0.5)
  }
}

private struct FieldPlateTextStyle: ViewModifier {
  @Environment(\.phoneEntryPanel) private var phoneEntryPanel

  func body(content: Content) -> some View {
    content.appFont(
      phoneEntryPanel
        ? AppFont.system(size: PhoneEntryPanelMetrics.fieldText) : FieldPlateMetrics.text)
  }
}

extension View {
  /// A text field of the editor on its plate.
  func fieldPlate() -> some View {
    FieldPlate { self }
  }
}

extension View {
  /// A text field on its plate when `plated`: no system chrome, the design's text size.
  @ViewBuilder
  func platedField(_ plated: Bool) -> some View {
    if plated {
      textFieldStyle(.plain)
        .modifier(FieldPlateTextStyle())
        .fieldPlate()
    } else {
      self
    }
  }
}

/// A choice from a list. `plated` draws it as the design does — the chosen value on a grey plate
/// with a chevron, the list opening as a menu; otherwise it is the system's menu.
struct FieldMenu<Value: Hashable, Content: View>: View {
  @Environment(\.appTheme) private var theme
  @Environment(\.phoneEntryPanel) private var phonePanel
  @Binding var selection: Value
  /// What the plate shows: the chosen value, or the dash while nothing is.
  let title: String
  /// The name of the field, for the people who cannot see the plate.
  let label: String
  /// Nothing chosen: the title is drawn in the quiet ink.
  var isPlaceholder = false
  let plated: Bool
  @ViewBuilder let content: Content

  private var usesPlate: Bool {
    #if os(macOS)
      true
    #else
      plated
    #endif
  }

  var body: some View {
    if usesPlate {
      Menu {
        Picker(selection: $selection) {
          content
        } label: {
          Text(verbatim: label)
        }
        .pickerStyle(.inline)
        .labelsHidden()
      } label: {
        FieldPlate {
          HStack(spacing: FieldPlateMetrics.gap) {
            Text(verbatim: title)
              .appFont(
                phonePanel
                  ? AppFont.system(size: PhoneEntryPanelMetrics.fieldText)
                  : FieldPlateMetrics.text
              )
              .foregroundStyle(isPlaceholder ? theme.contentSecondary : theme.contentPrimary)
              .lineLimit(1)
              .truncationMode(.tail)
              .frame(maxWidth: .infinity, alignment: .leading)
            FieldChevron()
          }
        }
      }
      .menuStyle(.button)
      .buttonStyle(.plain)
      .menuIndicator(.hidden)
      .accessibilityLabel(Text(verbatim: label))
      .accessibilityValue(Text(verbatim: title))
    } else {
      Picker(selection: $selection) {
        content
      } label: {
        Text(verbatim: label)
      }
      .pickerStyle(.menu)
      .labelsHidden()
    }
  }
}

extension View {
  /// The view is there only while `shown`: no room is kept for it when it is not.
  @ViewBuilder
  func present(_ shown: Bool) -> some View {
    if shown { self }
  }
}

/// The phone sheet keeps fixed pairs because absent fields must leave their column empty.
enum PhoneEditorMetrics {
  static let horizontal: CGFloat = 16  // Figma 6:141497
  static let vertical: CGFloat = 8  // Figma 6:141497
  static let rowGap: CGFloat = 14  // Figma 6:141497
  static let columnGap: CGFloat = 12  // Figma 6:141505, 6:141516, 6:141527
  static let messageRadius: CGFloat = 10  // Figma 6:141542
  static let messagePadding: CGFloat = 12  // Figma 6:141542
  static let dot: CGFloat = 8  // Figma 6:141542
  static let messageGap: CGFloat = 10  // Figma 6:141542
  static let messageText: CGFloat = 12  // Figma 6:141542
}
