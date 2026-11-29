import SwiftUI

#if os(iOS)
  import UIKit
#else
  import AppKit
#endif

/// A reason has its own explanation and a synthetic example with no personal data.
enum NotificationPermissionReason: String {
  case evening, place, sync, mac
}

@MainActor
struct NotificationPermissionSheet: View {
  let reason: NotificationPermissionReason
  let settings: Bool
  let answer: (Bool) -> Void
  private let language = AppLanguage()
  private func t(_ key: String) -> String {
    language(key, table: "MacFeatures")
  }

  var body: some View {
    VStack(spacing: 16) {
      Image(systemName: "bell.badge").appFont(.largeTitle)
      Text(
        verbatim: t(
          settings
            ? "notify.permission.settings.title" : "notify.permission.\(reason.rawValue).title")
      )
      .appFont(.title2)
      Text(
        verbatim: t(
          settings ? "notify.permission.settings.body" : "notify.permission.\(reason.rawValue).body"
        ))
      if !settings {
        GroupBox {
          Text(verbatim: t("notify.permission.\(reason.rawValue).example"))
        }
      }
      Button(t(settings ? "notify.permission.settings.open" : "notify.permission.allow")) {
        answer(true)
      }
      .buttonStyle(.borderedProminent)
      Button(role: .cancel) {
        answer(false)
      } label: {
        #if os(iOS)
          Text(verbatim: t("notify.permission.later")).frame(minHeight: 44)
        #else
          Text(verbatim: t("notify.permission.later"))
        #endif
      }
    }
    #if os(iOS)
      // A finger needs 44 pt; the regular size of the prominent button is 34.
      .controlSize(.large)
    #endif
    .appFont(.body)
    .padding(24)
    .frame(idealWidth: 420)
  }
}

@MainActor
enum NotificationPermissionPrompt {
  private static var presenting = false
  private static var waiting: [CheckedContinuation<Void, Never>] = []

  /// `true` when notices may be posted. `false` also when nothing could be shown (no window
  /// in front): callers that keep a setting on the answer use `ask`, which tells the two apart.
  static func request(
    _ reason: NotificationPermissionReason,
    center: any NotificationPermissionCenter = SystemPermissionCenter()
  ) async -> Bool {
    await ask(reason, center: center) ?? false
  }

  /// The owner's answer, or `nil` when the explanation could not be shown or went away without
  /// one (no window in front, the app was sent to the background): ask again later, and do not
  /// take it for a refusal.
  static func ask(
    _ reason: NotificationPermissionReason,
    center: any NotificationPermissionCenter = SystemPermissionCenter()
  ) async -> Bool? {
    let gate = NotificationPermissionGate(center: center)
    let step = await gate.step()
    if step == .allowed { return true }
    if presenting {
      await withCheckedContinuation { waiting.append($0) }
      return await ask(reason, center: center)
    }
    presenting = true
    defer {
      presenting = false
      let pending = waiting
      waiting.removeAll()
      for continuation in pending { continuation.resume() }
    }
    guard let allow = await show(reason, settings: step == .settings) else { return nil }
    if step == .settings {
      if allow { openSettings() }
      return false
    }
    return await gate.answer(allow: allow)
  }

  private static func openSettings() {
    #if os(iOS)
      if let url = URL(string: UIApplication.openSettingsURLString) {
        UIApplication.shared.open(url)
      }
    #else
      if let url = URL(
        string: "x-apple.systempreferences:com.apple.Notifications-Settings.extension")
      {
        NSWorkspace.shared.open(url)
      }
    #endif
  }

  private static func show(_ reason: NotificationPermissionReason, settings: Bool) async -> Bool? {
    #if os(iOS)
      guard
        let scene = UIApplication.shared.connectedScenes.compactMap({ $0 as? UIWindowScene })
          .first(where: { $0.activationState == .foregroundActive }),
        var parent = scene.windows.first(where: \.isKeyWindow)?.rootViewController
      else { return nil }
      while let next = parent.presentedViewController { parent = next }
      return await present(reason, settings: settings, on: parent)
    #else
      guard let parent = NSApp.keyWindow ?? NSApp.mainWindow else { return nil }
      return await withCheckedContinuation { continuation in
        var answered = false
        let sheet = NSWindow()
        // dependencies: none — handed its reason and answer, it reads its language itself.
        sheet.contentViewController = NSHostingController(
          rootView: NotificationPermissionSheet(
            reason: reason, settings: settings,
            answer: { allow in
              // A second click while the sheet closes must not resume the caller again.
              guard !answered else { return }
              answered = true
              parent.endSheet(sheet)
              continuation.resume(returning: allow)
            }))
        if let view = sheet.contentView { sheet.setContentSize(view.fittingSize) }
        parent.beginSheet(sheet)
      }
    #endif
  }

  #if os(iOS)
    /// Presents the explanation over `parent` and waits for the answer. The caller is resumed
    /// exactly once: a second tap while the sheet goes away is ignored, and a sheet taken away
    /// without an answer (something dismissed it, the scene went away) or never shown resumes
    /// it with `nil`.
    static func present(
      _ reason: NotificationPermissionReason, settings: Bool, on parent: UIViewController
    ) async -> Bool? {
      await withCheckedContinuation { continuation in
        var finished = false
        var chosen: Bool?
        let finish: (Bool?) -> Void = { value in
          guard !finished else { return }
          finished = true
          continuation.resume(returning: value)
        }
        let controller = makeController(reason, settings: settings) { _ in }
        controller.rootView = NotificationPermissionSheet(
          reason: reason, settings: settings,
          answer: { [weak controller] allow in
            guard chosen == nil else { return }
            chosen = allow
            guard let presenting = controller?.presentingViewController else {
              finish(allow)
              return
            }
            presenting.dismiss(animated: true) { finish(allow) }
          })
        controller.onGone = { finish(chosen) }
        parent.present(controller, animated: true)
        // UIKit refuses a presentation (parent already presenting, out of the window) with only
        // a log line: nothing would ever answer.
        if controller.presentingViewController == nil { finish(nil) }
      }
    }

    /// The hosting controller itself is presented. Its view must never be handed to a second
    /// controller: UIKit throws («A view can only be associated with at most one view
    /// controller»), and build 3.0.0 (35) died on launch that way.
    static func makeController(
      _ reason: NotificationPermissionReason, settings: Bool, answer: @escaping (Bool) -> Void
    ) -> PromptHostingController {
      let host = PromptHostingController(
        rootView: NotificationPermissionSheet(reason: reason, settings: settings, answer: answer))
      host.isModalInPresentation = true
      return host
    }
  #endif
}

#if os(iOS)
  /// Says when it has left the screen for good, so the prompt never waits for an answer that
  /// cannot come.
  final class PromptHostingController: UIHostingController<NotificationPermissionSheet> {
    var onGone: (() -> Void)?

    override func viewDidDisappear(_ animated: Bool) {
      super.viewDidDisappear(animated)
      if isBeingDismissed || presentingViewController == nil { onGone?() }
    }
  }
#endif
