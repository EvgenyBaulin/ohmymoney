import AppCore
import SwiftUI

struct AppleInputHintMarker: View {
  let environment: AppEnvironment

  var body: some View {
    Image(systemName: "sparkles")
      .appFont(.caption)
      .foregroundStyle(.secondary)
      .help(environment.language("entry.appleHints.suggested", table: "Entry"))
      .accessibilityLabel(
        Text(verbatim: environment.language("entry.appleHints.suggested", table: "Entry")))
  }
}

/// The same editable suggestions above the capsule and in the quick-entry confirmation.
struct AppleInputHintPreview: View {
  let model: EntryDraftModel
  let environment: AppEnvironment
  let edit: () -> Void

  var body: some View {
    // Nothing hinted takes no room: an empty row would still get its stack's spacing.
    if !model.appleHintedFields.isEmpty { hints }
  }

  private var hints: some View {
    FlowRow(spacing: 8, lineSpacing: 4) {
      ForEach(InputHintField.allCases.filter { model.appleHintedFields.contains($0) }, id: \.self) {
        field in
        if let value = value(for: field) {
          Button(action: edit) {
            HStack(spacing: 4) {
              AppleInputHintMarker(environment: environment)
              Text(verbatim: value)
            }
          }
          .buttonStyle(.plain)
          .appFont(.caption)
          .help(environment.language("entry.appleHints.suggested", table: "Entry"))
          .accessibilityIdentifier("entry.appleHints.\(field.rawValue)")
        }
      }
    }
  }

  private func value(for field: InputHintField) -> String? {
    switch field {
    case .account:
      model.paymentMethods.first { $0.id == model.draft.paymentMethodId }?.name
    case .card:
      model.cards.first { $0.id == model.draft.cardId }?.name
    case .category:
      model.categories.first { $0.id == model.draft.parts.first?.categoryId }?.name
    case .merchant:
      model.places.first { $0.id == model.draft.placeId }?.name
    case .forWhom:
      model.people.first { $0.id == model.draft.parts.first?.forPersonId }?.name
    }
  }
}
