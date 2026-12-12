import AppCore
import SwiftUI
import UniformTypeIdentifiers

#if os(iOS)
  import PhotosUI
  import UIKit
#endif

extension View {
  /// The receipt reader over the main window: «Файл» → «Чек по QR…» or a picture dropped on the
  /// window. Like every question the app raises by itself, never over the cover of the locked app.
  func receiptSheet(_ deps: AppDependencies) -> some View {
    modifier(ReceiptPresenter(deps: deps)).shareInbox(deps)
  }
}

struct ReceiptPresenter: ViewModifier {
  let deps: AppDependencies

  /// Pictures a camera or a screenshot gives.
  static func pictures(in urls: [URL]) -> [URL] {
    urls.filter { url in
      UTType(filenameExtension: url.pathExtension.lowercased())?.conforms(to: .image) ?? false
    }
  }

  func body(content: Content) -> some View {
    let environment = deps.environment
    content.sheet(item: environment.lock.presenting(Bindable(environment).receiptRequest)) {
      request in
      ReceiptSheet(urls: request.urls).appDependencies(deps)
    }
  }
}

/// «Чек по QR»: the sum, the day and the time of a cash receipt, read from the code on a photo or
/// on the camera. The lines of the receipt are not in the code and nothing goes to the network.
struct ReceiptSheet: View {
  let urls: [URL]
  var sharedPhoto: ReceiptPhoto? = nil

  @Dependency(\.environment) private var environment
  @Dependency(\.store) private var store
  @Dependency(\.compute) private var compute
  @Environment(\.dismiss) private var dismiss
  @Environment(\.dependencies) private var dependencies

  @State private var model: ReceiptModel?
  @State private var picking = false
  @State private var isDropTarget = false
  @State private var scanning = false
  @State private var searchesScreenshot = false
  @State private var continuity = ContinuityCameraHandle()
  #if os(iOS)
    @State private var pickedPhotos: [PhotosPickerItem] = []
    @State private var takingPhoto = false
  #endif

  private func t(_ key: String) -> String { ReceiptText.t(key, environment) }

  /// The files the sheet reads a receipt from: pictures and PDFs. A PDF dropped on the window
  /// itself goes to the statements; inside this sheet it is an electronic receipt.
  static func receiptFiles(in urls: [URL]) -> [URL] {
    urls.filter { url in
      guard let type = UTType(filenameExtension: url.pathExtension.lowercased()) else {
        return false
      }
      return type.conforms(to: .image) || type.conforms(to: .pdf)
    }
  }

  var body: some View {
    VStack(spacing: 0) {
      header
      Divider()
      if let model {
        content(model).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
      } else {
        ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
      }
    }
    .sheetFrame(minWidth: 520, idealWidth: 560, minHeight: 380, idealHeight: 420)
    .task {
      guard model == nil else { return }
      let made = ReceiptModel(
        environment: environment, store: store, dataset: { compute.snapshot?.dataset })
      model = made
      if let sharedPhoto {
        await made.read(data: sharedPhoto.data, filename: sharedPhoto.filename)
      } else if !urls.isEmpty {
        await made.start(urls.map(ReceiptInput.file))
      }
    }
    .fileImporter(
      isPresented: $picking, allowedContentTypes: [.image, .pdf], allowsMultipleSelection: true
    ) { result in
      guard case .success(let chosen) = result, let model, !chosen.isEmpty else { return }
      Task { await model.start(chosen.map(ReceiptInput.file)) }
    }
    .dropDestination(for: URL.self) { dropped, _ in
      let files = Self.receiptFiles(in: dropped)
      guard let model, !files.isEmpty, !model.isQueueRunning else { return false }
      Task { await model.start(files.map(ReceiptInput.file)) }
      return true
    } isTargeted: {
      isDropTarget = $0
    }
    .overlay {
      if isDropTarget {
        RoundedRectangle(cornerRadius: 12).strokeBorder(Color.accentColor, lineWidth: 2)
          .padding(6).allowsHitTesting(false)
      }
    }
    #if os(iOS)
      .fullScreenCover(isPresented: $takingPhoto) {
        AttachmentCamera { data in
          takingPhoto = false
          guard let data, let model else { return }
          Task { await model.read(data: data, filename: "receipt.jpg") }
        }
        .ignoresSafeArea()
      }
      .fullScreenCover(isPresented: $scanning) {
        ReceiptScannerScreen(
          onCodes: { payloads in
            scanning = false
            guard let model else { return }
            Task { await model.start(payloads.map(ReceiptInput.payload)) }
          },
          onClose: { scanning = false })
      }
      .onChange(of: pickedPhotos) { _, items in
        guard !items.isEmpty, let model else { return }
        Task {
          var inputs: [ReceiptInput] = []
          for item in items {
            // A picture that cannot be loaded is still one of the queue: it ends as unread.
            let data = (try? await item.loadTransferable(type: Data.self)) ?? Data()
            inputs.append(.data(data, filename: "receipt.jpg"))
          }
          pickedPhotos = []
          await model.start(inputs)
        }
      }
    #endif
    .accessibilityIdentifier("receipt.sheet")
    .sheet(isPresented: $searchesScreenshot) {
      ScreenshotOperationSheet(
        data: model?.photo?.data, fileName: model?.photo?.filename ?? "screenshot.png"
      ) { id in
        searchesScreenshot = false
        dismiss()
        OperationReveal.ask(id)
      }.handingOver(dependencies)
    }
  }

  // MARK: Header

  private var header: some View {
    VStack(alignment: .leading, spacing: 2) {
      Text(verbatim: t("receipt.title")).appFont(.headline)
      Text(verbatim: t("receipt.subtitle")).appFont(.callout).secondaryInk()
    }
    .frame(maxWidth: .infinity, alignment: .leading)
    .padding(16)
  }

  // MARK: Content

  @ViewBuilder
  private func content(_ model: ReceiptModel) -> some View {
    VStack(alignment: .leading, spacing: 14) {
      switch model.stage {
      case .waiting:
        inputs(model)
      case .reading:
        HStack(spacing: 8) {
          ProgressView().controlSize(.small)
          Text(verbatim: readingText(model)).secondaryInk()
        }
      case .noCode:
        notice("receipt.noCode", symbol: "qrcode.viewfinder")
        Button(t("screenshot.title")) { searchesScreenshot = true }
          .accessibilityIdentifier("screenshot.open")
        inputs(model)
      case .notReceipt:
        notice("receipt.notReceipt", symbol: "questionmark.circle")
        inputs(model)
      case .bill:
        notice("receipt.bill", symbol: "list.bullet.rectangle")
        inputs(model)
      case .found:
        found(model)
      case .alreadyRecorded(let id):
        alreadyRecorded(id, model)
      case .linkOnly:
        notice("receipt.linkOnly", symbol: "link")
        inputs(model)
      case .queueDone(let tally):
        queueDone(tally, model)
      case .done(let kind):
        done(kind, model)
      case .failed(let failure):
        notice(failureKey(failure), symbol: "exclamationmark.triangle")
        buttons(model)
      }
    }
    .padding(16)
  }

  /// «Чек 2 из 5…» in a queue, else «Читаем…».
  private func readingText(_ model: ReceiptModel) -> String {
    guard let queue = model.queue else { return t("receipt.reading") }
    return ReceiptText.format(
      "receipt.queue.reading", environment, min(queue.position + 1, queue.total), queue.total)
  }

  /// The count at the end of a queue.
  private func queueDone(_ tally: ReceiptQueueTally, _ model: ReceiptModel) -> some View {
    VStack(alignment: .leading, spacing: 14) {
      Label(
        ReceiptText.format(
          "receipt.queue.summary", environment, tally.recorded, tally.repeated, tally.unread),
        systemImage: "checkmark.circle"
      )
      .appFont(.title3)
      .accessibilityIdentifier("receipt.queue.summary")
      if tally.left > 0 {
        Text(verbatim: ReceiptText.format("receipt.queue.left", environment, tally.left))
          .secondaryInk()
      }
      if tally.created > 0 {
        if model.createdUndone {
          Text(verbatim: t("receipt.queue.createdUndone")).secondaryInk()
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityIdentifier("receipt.queue.createdUndone")
        } else {
          Text(verbatim: ReceiptText.format("receipt.queue.created", environment, tally.created))
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityIdentifier("receipt.queue.created")
          Button(t("receipt.queue.undoCreated")) { model.undoCreated() }
            .accessibilityIdentifier("receipt.queue.undoCreated")
        }
      }
      if tally.recorded > 0 {
        Text(verbatim: t("receipt.done.undo")).secondaryInk()
      }
      Spacer(minLength: 0)
      HStack {
        Spacer()
        Button(t("receipt.anotherReceipt")) { model.reset() }
        Button(t("receipt.done")) { dismiss() }.keyboardShortcut(.defaultAction)
      }
    }
  }

  private func notice(_ key: String, symbol: String) -> some View {
    Label {
      Text(verbatim: t(key)).fixedSize(horizontal: false, vertical: true)
    } icon: {
      Image(systemName: symbol).accessibilityHidden(true)
    }
    .secondaryInk()
  }

  private func failureKey(_ failure: ReceiptModel.FailureKind) -> String {
    switch failure {
    case .notWritten: "receipt.failed.notWritten"
    case .gone: "receipt.failed.gone"
    case .noCategory: "receipt.failed.noCategory"
    }
  }

  // MARK: Ways to bring a picture

  @ViewBuilder
  private func inputs(_ model: ReceiptModel) -> some View {
    VStack(alignment: .leading, spacing: 10) {
      FlowRow(spacing: 10, lineSpacing: 10) {
        #if os(macOS)
          Button {
            continuity.showMenu(hint: t("receipt.iphone.menuHint"))
          } label: {
            Label(t("receipt.iphone"), systemImage: "iphone.gen3.radiowaves.left.and.right")
          }
          .background(
            ContinuityCameraReceiver(handle: continuity) { image, photo in
              Task { await model.read(image: image, photo: photo) }
            }
          )
          .accessibilityIdentifier("receipt.iphone")
        #else
          if UIImagePickerController.isSourceTypeAvailable(.camera) {
            Button {
              takingPhoto = true
            } label: {
              Label(t("receipt.takePhoto"), systemImage: "camera")
            }
            .accessibilityIdentifier("receipt.takePhoto")
          }
          Button {
            scanning = true
          } label: {
            Label(t("receipt.scan"), systemImage: "qrcode.viewfinder")
          }
          .accessibilityIdentifier("receipt.scan")
          PhotosPicker(selection: $pickedPhotos, matching: .images) {
            Label(t("receipt.photos"), systemImage: "photo")
          }
        #endif
        Button {
          picking = true
        } label: {
          Label(t("receipt.choose"), systemImage: "photo.on.rectangle")
        }
        .accessibilityIdentifier("receipt.choose")
      }
      #if os(macOS)
        Text(verbatim: t("receipt.iphone.hint")).appFont(.caption).secondaryInk()
        Text(verbatim: t("receipt.drop")).appFont(.caption).secondaryInk()
      #endif
    }
  }

  // MARK: A receipt was read

  @ViewBuilder
  private func found(_ model: ReceiptModel) -> some View {
    if let queue = model.queue {
      Text(
        verbatim: ReceiptText.format(
          "receipt.queue.decide", environment, min(queue.position + 1, queue.total), queue.total)
      )
      .appFont(.headline).accessibilityIdentifier("receipt.queue.decide")
    }
    Label {
      Text(
        verbatim: ReceiptText.format(
          "receipt.facts", environment, model.receiptSumText, model.receiptDayText,
          model.receiptTimeText)
      )
      .monospacedDigit()
    } icon: {
      Image(systemName: "qrcode").accessibilityHidden(true)
    }
    .appFont(.body)
    if let key = model.checkNoteKey {
      Label {
        Text(verbatim: t(key)).fixedSize(horizontal: false, vertical: true)
      } icon: {
        Image(systemName: "eye").accessibilityHidden(true)
      }
      .secondaryInk().accessibilityIdentifier("receipt.checkNote")
      if !model.numbersText.isEmpty {
        Text(verbatim: model.numbersText).monospacedDigit().appFont(.callout)
      }
    }
    if model.receipt?.isRefund == true {
      Text(verbatim: t("receipt.refund")).secondaryInk()
    }
    if model.isSupplementing, let id = model.chosenId {
      Text(verbatim: model.question(for: id)).appFont(.title3)
        .fixedSize(horizontal: false, vertical: true)
      if model.choices.count > 1 {
        Picker(
          t("receipt.choices"),
          selection: Binding(get: { model.chosenId ?? id }, set: { model.chosenId = $0 })
        ) {
          ForEach(model.choices, id: \.id) { choice in
            Text(verbatim: "\(model.title(of: choice.id)) · \(model.dayText(of: choice.id))")
              .tag(choice.id)
          }
        }
        .accessibilityIdentifier("receipt.choices")
      } else {
        Text(verbatim: model.dayText(of: id)).secondaryInk()
      }
    } else {
      Text(verbatim: model.newOperationText).appFont(.title3)
        .fixedSize(horizontal: false, vertical: true)
      if !model.merchantText.isEmpty {
        Text(verbatim: model.merchantText).accessibilityIdentifier("receipt.merchant")
      }
      Text(verbatim: t(model.canCreate ? "receipt.new.category" : "receipt.new.refundHint"))
        .secondaryInk().fixedSize(horizontal: false, vertical: true)
      if model.receipt?.isRefund != true { ReceiptSplitSection(model: model) }
      if !model.splitParts.isEmpty {
        Label {
          Text(
            verbatim: ReceiptText.format("receipt.split.title", environment, model.splitSumText)
          )
          .fixedSize(horizontal: false, vertical: true)
        } icon: {
          Image(systemName: "exclamationmark.triangle")
        }
        .foregroundStyle(.orange)
        .accessibilityIdentifier("receipt.split")
      }
      if !model.ofTheDay.isEmpty { ofTheDay(model) }
      if !model.similar.isEmpty {
        Text(verbatim: t("receipt.similar.title")).appFont(.headline)
        ForEach(model.nearby.prefix(3), id: \.candidate.id) { near in
          VStack(alignment: .leading, spacing: 2) {
            Button(
              "\(model.title(of: near.candidate.id)) · \(model.dayText(of: near.candidate.id))"
            ) {
              model.useSimilar(near.candidate.id)
            }
            .accessibilityIdentifier("receipt.similar")
            Text(verbatim: model.reason(for: near)).appFont(.caption).secondaryInk()
              .accessibilityIdentifier("receipt.similar.reason")
          }
        }
      }
    }
    Spacer(minLength: 0)
    HStack {
      Button(t("receipt.cancel")) { dismiss() }
        .keyboardShortcut(.cancelAction)
      if model.isQueueRunning {
        Button(t("receipt.queue.skip")) { Task { await model.skipCurrent() } }
          .accessibilityIdentifier("receipt.queue.skip")
      }
      Spacer()
      if model.isSupplementing {
        Button(t("receipt.otherPurchase")) { model.makeNew() }
          .accessibilityIdentifier("receipt.other")
        Button(t(model.canKeepPhoto ? "receipt.addTimePhoto" : "receipt.addTime")) {
          Task { await model.confirmAndContinue() }
        }
        .keyboardShortcut(.defaultAction)
        .accessibilityIdentifier("receipt.confirm")
      } else {
        if case .supplement = model.proposal {
          Button(t("receipt.backToFound")) { model.backToFound() }
        }
        if !model.isQueueRunning {
          Button(t("receipt.anotherReceipt")) { model.reset() }
        }
        if model.canMarkRecorded {
          // The receipt goes to the ticked operations: nothing new is written.
          Button(t("receipt.ofTheDay.confirm")) {
            Task { await model.markRecordedAndContinue() }
          }
          .keyboardShortcut(.defaultAction)
          .accessibilityIdentifier("receipt.markRecorded")
        } else {
          Button(t(model.canKeepPhoto ? "receipt.createPhoto" : "receipt.create")) {
            Task { await model.confirmAndContinue() }
          }
          .keyboardShortcut(.defaultAction)
          .disabled(!model.canCreate)
          .accessibilityIdentifier("receipt.confirm")
        }
      }
    }
  }

  /// «Уже записано?»: every operation of the receipt's day, to tick those that are this
  /// purchase; what the ticked ones add up to against the receipt below.
  @ViewBuilder
  private func ofTheDay(_ model: ReceiptModel) -> some View {
    Text(verbatim: t("receipt.ofTheDay.title")).appFont(.headline)
    Text(verbatim: t("receipt.ofTheDay.hint")).appFont(.caption).secondaryInk()
      .fixedSize(horizontal: false, vertical: true)
    ScrollView {
      VStack(alignment: .leading, spacing: 6) {
        ForEach(model.ofTheDay, id: \.id) { choice in
          Toggle(
            isOn: Binding(
              get: { model.ticked.contains(choice.id) },
              set: { _ in model.toggleTicked(choice.id) })
          ) {
            Text(
              verbatim: "\(model.title(of: choice.id)) · "
                + environment.money.exact(choice.amountE4, currency: choice.currency)
            )
            .monospacedDigit()
          }
          .accessibilityIdentifier("receipt.ofTheDay")
        }
      }
      .frame(maxWidth: .infinity, alignment: .leading)
    }
    // A short list scrolls instead of pushing the buttons out of the sheet.
    .frame(maxHeight: 160)
    if !model.tickedText.isEmpty {
      Text(verbatim: model.tickedText).monospacedDigit().secondaryInk()
        .accessibilityIdentifier("receipt.ofTheDay.sum")
    }
  }

  private func done(_ kind: ReceiptModel.DoneKind, _ model: ReceiptModel) -> some View {
    VStack(alignment: .leading, spacing: 14) {
      switch kind {
      case .timeAdded(let time):
        Label(
          ReceiptText.format("receipt.done.time", environment, time),
          systemImage: "checkmark.circle")
      case .created:
        Label(t("receipt.done.created"), systemImage: "checkmark.circle")
      case .attached(let count, let time):
        Label(
          ReceiptText.format("receipt.done.attached", environment, count, time),
          systemImage: "checkmark.circle")
      }
      Text(verbatim: t("receipt.done.undo")).secondaryInk()
      Spacer(minLength: 0)
      HStack {
        Spacer()
        Button(t("receipt.anotherReceipt")) { model.reset() }
        Button(t("receipt.done")) { dismiss() }.keyboardShortcut(.defaultAction)
      }
    }
  }

  /// The receipt is on an operation already: which one, and nothing to write.
  private func alreadyRecorded(_ id: UUID, _ model: ReceiptModel) -> some View {
    VStack(alignment: .leading, spacing: 14) {
      Label {
        Text(verbatim: model.alreadyRecordedText(id)).fixedSize(horizontal: false, vertical: true)
      } icon: {
        Image(systemName: "checkmark.circle").accessibilityHidden(true)
      }
      .appFont(.title3)
      .accessibilityIdentifier("receipt.already")
      Text(verbatim: t("receipt.already.hint")).secondaryInk()
        .fixedSize(horizontal: false, vertical: true)
      Spacer(minLength: 0)
      HStack {
        Spacer()
        Button(t("receipt.anotherReceipt")) { model.reset() }
        Button(t("receipt.done")) { dismiss() }.keyboardShortcut(.defaultAction)
      }
    }
  }

  private func buttons(_ model: ReceiptModel) -> some View {
    HStack {
      Spacer()
      Button(t("receipt.anotherReceipt")) { model.reset() }
      Button(t("receipt.cancel")) { dismiss() }.keyboardShortcut(.cancelAction)
    }
  }
}
