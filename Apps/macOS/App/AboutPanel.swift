import AppKit
import SwiftUI

/// «О программе»: the standard About panel of macOS — name, version, copyright — with the
/// libraries and their terms under them. No payment link: an app in the App Store may not send
/// people to pay its developer outside the store.
@MainActor
enum AboutPanel {
  /// «Благодарности»: each library with its version and the terms it is given under.
  static func acknowledgements(_ language: AppLanguage) -> NSAttributedString {
    let small = NSFont.systemFont(ofSize: NSFont.smallSystemFontSize - 2)
    let heading = NSFont.boldSystemFont(ofSize: NSFont.smallSystemFontSize)
    let text = NSMutableAttributedString(
      string: language("about.acknowledgements") + "\n",
      attributes: [.font: heading, .foregroundColor: NSColor.labelColor])
    for library in Licenses.all {
      text.append(
        NSAttributedString(
          string: "\n\(library.name) \(library.version) — MIT\n\(library.license)\n",
          attributes: [.font: small, .foregroundColor: NSColor.secondaryLabelColor]))
    }
    return text
  }

  /// What the panel shows under the name and the version.
  static func panelText(_ language: AppLanguage) -> NSAttributedString {
    acknowledgements(language)
  }

  static func show(_ language: AppLanguage) {
    NSApp.orderFrontStandardAboutPanel(options: [.credits: panelText(language)])
    NSApp.activate()
  }
}

/// The About item of the application menu, opening the panel with the credits.
struct AboutCommands: Commands {
  let environment: AppEnvironment

  var body: some Commands {
    CommandGroup(replacing: .appInfo) {
      Button(environment.language("about.menu")) { AboutPanel.show(environment.language) }
    }
  }
}
