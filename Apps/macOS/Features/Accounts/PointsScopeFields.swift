import AppCore
import SwiftUI

/// «Только в категории» and «Только в месте» of an account that holds points: the points of a shop
/// or an app are earned only on purchases there and spent only there (0689, `PointsScopeRules`).
/// The category picker takes the owner's expense categories, a subcategory under its category;
/// the place picker shows only when the books have places.
struct PointsScopeFields: View {
  @Dependency(\.environment) private var environment
  @Dependency(\.store) private var store
  @Binding var draft: AccountDraft

  @State private var categories: [CoreKit.Category] = []
  @State private var places: [Place] = []

  private func t(_ key: String) -> String { environment.language(key, table: "Accounts") }

  var body: some View {
    Group {
      Picker(selection: $draft.pointsScopeCategoryId) {
        Text(verbatim: t("account.editor.pointsScopeAnywhere")).tag(UUID?.none)
        ForEach(categoryChoices, id: \.id) { category in
          Text(verbatim: category.parentId == nil ? category.name : "   \(category.name)")
            .tag(UUID?.some(category.id))
        }
      } label: {
        Text(verbatim: t("account.editor.pointsScopeCategory"))
      }
      .accessibilityIdentifier("account.editor.pointsScopeCategory")
      if !placeChoices.isEmpty {
        Picker(selection: $draft.pointsScopePlaceId) {
          Text(verbatim: t("account.editor.pointsScopeAnywhere")).tag(UUID?.none)
          ForEach(placeChoices, id: \.id) { place in
            Text(verbatim: place.name).tag(UUID?.some(place.id))
          }
        } label: {
          Text(verbatim: t("account.editor.pointsScopePlace"))
        }
        .accessibilityIdentifier("account.editor.pointsScopePlace")
      }
    }
    .task {
      categories = store.categories()
      places = (try? environment.references?.places(includeArchived: true)) ?? []
    }
  }

  /// The live expense categories of the owner in the order of the tree, and the one the scope
  /// names even when archived.
  private var categoryChoices: [CoreKit.Category] {
    Self.categoryChoices(categories, keeping: draft.pointsScopeCategoryId)
  }

  /// The live places by name, and the one the scope names even when archived.
  private var placeChoices: [Place] {
    places.filter { !$0.archived || $0.id == draft.pointsScopePlaceId }
      .sorted { $0.name.localizedStandardCompare($1.name) == .orderedAscending }
  }

  /// The expense categories the owner files purchases in, roots each followed by their
  /// subcategories, none of the app's own; archived ones only when `kept`.
  static func categoryChoices(
    _ categories: [CoreKit.Category], keeping kept: UUID?
  ) -> [CoreKit.Category] {
    let own = categories.filter {
      $0.kind == .expense && $0.systemRole == nil && (!$0.archived || $0.id == kept)
    }
    let order = { (left: CoreKit.Category, right: CoreKit.Category) in
      (left.sort, left.name) < (right.sort, right.name)
    }
    let roots = own.filter { $0.parentId == nil }.sorted(by: order)
    return roots.flatMap { root in [root] + own.filter { $0.parentId == root.id }.sorted(by: order)
    }
  }
}
