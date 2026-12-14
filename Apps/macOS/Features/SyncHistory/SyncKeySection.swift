import AppCore
import SwiftUI

/// «Шифрование» in the settings of the exchange: the files in iCloud are encrypted with a key
/// that lives in the owner's iCloud Keychain and comes to every device of the same Apple ID by
/// itself (0715). Nothing to show, print or type; while a device waits for the key, it says how
/// to get it.
struct SyncKeySection: View {
  @Dependency(\.environment) private var environment
  let coordinator: SyncCoordinator

  private func t(_ key: String) -> String { environment.language(key, table: "SyncHistory") }

  var body: some View {
    Section {
      if coordinator.status == .needsRecoveryKey {
        Label {
          Text(verbatim: ConflictText.t("sync.key.recoveryHint", environment))
        } icon: {
          Image(systemName: "key.icloud")
        }
        .appFont(.callout)
        .accessibilityIdentifier("recovery.required")
      }
    } header: {
      Text(verbatim: t("recovery.key.header"))
    } footer: {
      Text(verbatim: t("recovery.key.hint")).secondaryInk()
    }
  }
}
