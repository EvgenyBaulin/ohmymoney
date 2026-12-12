import AppCore
import SwiftUI

/// Builds without CloudKit hide the controls because they cannot exchange data.
struct SyncSettingsView: View {
  @Dependency(\.environment) private var environment
  let coordinator: SyncCoordinator

  static func isVisible(_ coordinator: SyncCoordinator) -> Bool {
    coordinator.isAvailable && coordinator.cloudKit?.isVisible == true
  }

  var body: some View {
    if Self.isVisible(coordinator), let cloudKit = coordinator.cloudKit {
      Section {
        Toggle(
          ConflictText.t("sync.cloudKit.enabled", environment),
          isOn: Binding(
            get: { cloudKit.isEnabled },
            set: { coordinator.setCloudKitEnabled($0) })
        )
        .accessibilityIdentifier("sync.cloudKit.enabled")
        SyncStatusRow(coordinator: coordinator)
      } footer: {
        Text(verbatim: ConflictText.t("sync.cloudKit.note", environment))
      }
      .task { await coordinator.syncNow() }
      KeptEditsSection(coordinator: coordinator)
      SyncKeySection(coordinator: coordinator)
      SyncBootstrapSection(coordinator: coordinator)
    }
  }
}
