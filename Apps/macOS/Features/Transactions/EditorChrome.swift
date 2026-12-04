import AppCore
import SwiftUI

/// The numbers of the editor's sheet that the design gives and the shared styles do not.
enum EditorMetrics {
  /// The Mac's sheet, Figma 6:141379: 560 wide with a 1 pt border the system's sheet draws itself,
  /// so the body is 558 (6:141386), 20 inside, 14 between its rows.
  static let sheetMinWidth: CGFloat = 558
  static let bodyGap: CGFloat = 14
  /// The Mac sheet's title «Изменить», Figma 6:141382: 17 bold.
  static let title = AppFont.system(size: 17, weight: .bold)
  static let subtitle = AppFont.system(size: 12)
  /// The title of a phone's sheet, Figma 6:141495: 17 semibold.
  static let barTitle = AppFont.system(size: 17, weight: .semibold)
  /// The words of a phone's top bar, Figma 6:141494 / 6:141496: 16.
  static let barWord = AppFont.system(size: 16)
  /// The × of the Mac's sheet, Figma 6:141384: 10 pt.
  static let closeGlyph: CGFloat = 10
  /// The message plate, Figma 6:141542: 12 inside, radius 10, 10 between the dot and the words,
  /// the dot 8 pt; the words 12.
  static let messagePadding: CGFloat = 12
  static let messageGap: CGFloat = 10
  static let messageRadius: CGFloat = 10
  static let messageDot: CGFloat = 8
  static let message = AppFont.system(size: 12)
  /// «Удалить…», Figma 28:130: the design's simple button, 11 pt in the accent.
  static let quietWord = AppFont.system(size: 11)
  /// The head, Figma 6:141380: 20 at the sides, 16 over and under.
  static let headPadding = EdgeInsets(top: 16, leading: 20, bottom: 16, trailing: 20)
  /// The body, Figma 6:141386: 20 all round.
  static let bodyPadding = EdgeInsets(top: 20, leading: 20, bottom: 4, trailing: 20)
  /// The message under the fields, in the body's 20 at the sides.
  static let messageInset = EdgeInsets(top: 0, leading: 20, bottom: 20, trailing: 20)
  /// The foot, Figma 6:141436: 20 at the sides, 14 over and under.
  static let footPadding = EdgeInsets(top: 14, leading: 20, bottom: 14, trailing: 20)
  /// A finger needs 44 pt, whatever the word's own height.
  static let touchTarget: CGFloat = 44
}

/// «Сохранить»: the accent's ink on a phone's top bar (semibold word); the accent button on the
/// Mac (`EntryFormSaveStyle`).
struct EditorSaveStyle: ButtonStyle {
  @Environment(\.appTheme) private var theme
  @Environment(\.isEnabled) private var isEnabled
  let wordInBar: Bool
  let fill: Color
  let ink: Color

  @ViewBuilder
  func makeBody(configuration: Configuration) -> some View {
    if wordInBar {
      configuration.label
        .appFont(EditorMetrics.barWord.weight(.semibold))
        .foregroundStyle(theme.accentContent)
        .frame(minWidth: EditorMetrics.touchTarget, minHeight: EditorMetrics.touchTarget)
        .contentShape(.rect)
        .opacity(isEnabled ? (configuration.isPressed ? 0.6 : 1) : 0.4)
    } else {
      EntryFormSaveStyle(fill: fill, ink: ink, stretches: false).makeBody(
        configuration: configuration)
    }
  }
}

/// «Отмена»: a regular word in the accent's ink on a phone's top bar; a grey outlined button on
/// the Mac (`RowActionButtonStyle`, Figma 131:68694).
struct EditorCancelStyle: ButtonStyle {
  @Environment(\.appTheme) private var theme
  let wordInBar: Bool

  @ViewBuilder
  func makeBody(configuration: Configuration) -> some View {
    if wordInBar {
      configuration.label
        .appFont(EditorMetrics.barWord)
        .foregroundStyle(theme.accentContent)
        .frame(minWidth: EditorMetrics.touchTarget, minHeight: EditorMetrics.touchTarget)
        .contentShape(.rect)
        .opacity(configuration.isPressed ? 0.6 : 1)
    } else {
      RowActionButtonStyle().makeBody(configuration: configuration)
    }
  }
}

/// «Удалить…»: the design's simple button — a word in the accent, no plate.
struct EditorQuietWordStyle: ButtonStyle {
  @Environment(\.appTheme) private var theme
  @Environment(\.isEnabled) private var isEnabled

  func makeBody(configuration: Configuration) -> some View {
    configuration.label
      .appFont(Self.word)
      .foregroundStyle(theme.accentContent)
      .padding(.horizontal, StyleMetrics.rowButtonHorizontal)
      .padding(.vertical, StyleMetrics.rowButtonVertical)
      .frame(minHeight: Self.minHeight)
      .contentShape(.rect)
      .opacity(isEnabled ? (configuration.isPressed ? 0.6 : 1) : 0.4)
  }

  private static var word: AppFont {
    #if os(iOS)
      EditorMetrics.barWord
    #else
      EditorMetrics.quietWord
    #endif
  }

  private static var minHeight: CGFloat {
    #if os(iOS)
      EditorMetrics.touchTarget
    #else
      0
    #endif
  }
}

/// What the editor says when it cannot go on, as the design draws it (Figma 6:141542): a plate
/// of the negative tint with a dot and the words — never the colour alone.
struct EditorMessage: View {
  @Environment(\.appTheme) private var theme
  let text: String

  var body: some View {
    HStack(alignment: .top, spacing: EditorMetrics.messageGap) {
      Image("EditorErrorDot")
        .renderingMode(.template)
        .resizable()
        .frame(width: EditorMetrics.messageDot, height: EditorMetrics.messageDot)
        .foregroundStyle(theme.statusNegative)
        // The first line of the words is 12 pt tall at «Обычный»: the dot stands by its middle.
        .padding(.top, 3)
        .accessibilityHidden(true)
      Text(verbatim: text)
        .appFont(EditorMetrics.message)
        .foregroundStyle(theme.contentPrimary)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
    .padding(EditorMetrics.messagePadding)
    .background(
      theme.statusNegativeTint, in: .rect(cornerRadius: EditorMetrics.messageRadius)
    )
    .frame(minWidth: 0, maxWidth: .infinity, alignment: .leading)
    .accessibilityElement(children: .combine)
  }
}

extension EntryDraftModel {
  /// Whether a field the Mac sheet folds into «Дополнительно» holds something other than what a
  /// new operation has: the sheet then opens the block by itself, so nothing set stays out of sight.
  var holdsFoldedExtras: Bool {
    let part = part(at: 0)
    let others = !has(.fromPerson) && (part.forWhom != .me || part.forPersonId != nil)
    let paidFor = offersPayingFor && shownPayingForWay != .me
    return others || paidFor || draft.currency != .rub || draft.isOneOff
      || TaxDeductionMark.shared(draft) != nil
      || draft.parts.contains { $0.eventId != nil }
      || draft.cashback != nil || draft.debtId != nil || draft.discountE4 != nil
      || draft.regret != nil || draft.mcc != nil
      || draft.warrantyUntil != nil || draft.returnUntil != nil
      || !(draft.warrantyWhere ?? "").isEmpty
  }
}
