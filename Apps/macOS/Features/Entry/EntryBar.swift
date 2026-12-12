import AppCore
import SwiftUI
import TipKit

#if canImport(AppKit)
  import AppKit
#endif

/// The Mac's capsule, panel and chips have independent widths. Each is capped by the
/// available detail column and keeps 16 pt from its sides.
enum EntryBarMetrics {
  static let lineWidth: CGFloat = 520
  static let detailsWidth: CGFloat = 720
  static let templatesWidth: CGFloat = 480
  /// The tallest the ↓ panel stands before its fields scroll: the design's panel, label over
  /// control in three columns, is about 590 pt with its foot.
  static let panelMaxHeight: CGFloat = 620
  /// Room kept free between the bar and each side of the column it floats over.
  static let sideMargin: CGFloat = 16
  /// Distance between the capsule and the bottom edge of the window.
  static let bottomInset: CGFloat = 18
  /// The phone's line stands 8 pt above the keyboard it brought up, as its frame draws it.
  static let phoneBottomInset: CGFloat = 8

  static func bottomInset(idiom: LayoutIdiom) -> CGFloat {
    idiom == .phone ? phoneBottomInset : bottomInset
  }
  /// Space between the elements stacked in the bar: the panel, the chips, the caption and
  /// the capsule.
  static let spacing: CGFloat = 10
  /// Space left between the last row of the content and the top of the bar.
  static let contentGap: CGFloat = 12
  /// How far above the dock the page's colour begins to fade in under the capsule.
  static let fadeReach: CGFloat = 24

  static func columnWidth(windowWidth: CGFloat, detailWidth: CGFloat) -> CGFloat {
    fitted(lineWidth, windowWidth: windowWidth, detailWidth: detailWidth)
  }

  private static func fitted(
    _ preferred: CGFloat, windowWidth: CGFloat, detailWidth: CGFloat
  ) -> CGFloat {
    let available = isUsable(detailWidth) ? detailWidth : windowWidth
    guard isUsable(available) else { return preferred }
    return min(preferred, max(0, available - 2 * sideMargin))
  }

  static func panelWidth(
    windowWidth: CGFloat, detailWidth: CGFloat, idiom: LayoutIdiom
  ) -> CGFloat {
    switch idiom {
    case .mac:
      fitted(detailsWidth, windowWidth: windowWidth, detailWidth: detailWidth)
    case .phone:
      isUsable(windowWidth)
        ? windowWidth
        : columnWidth(windowWidth: windowWidth, detailWidth: detailWidth, idiom: idiom)
    case .pad:
      columnWidth(windowWidth: windowWidth, detailWidth: detailWidth, idiom: idiom)
    }
  }

  static func chipsWidth(
    windowWidth: CGFloat, detailWidth: CGFloat, idiom: LayoutIdiom
  ) -> CGFloat {
    idiom == .mac
      ? fitted(templatesWidth, windowWidth: windowWidth, detailWidth: detailWidth)
      : columnWidth(windowWidth: windowWidth, detailWidth: detailWidth, idiom: idiom)
  }

  /// The width of the bar on a device: the Mac's by the window (above); a phone's as wide as the
  /// column less 16 pt at each side, as its frame draws it (408 of 440); a tablet's 600, as its
  /// frame draws it, never closer than 16 pt to the sides of the column.
  static func columnWidth(
    windowWidth: CGFloat, detailWidth: CGFloat, idiom: LayoutIdiom
  ) -> CGFloat {
    let line = EntryLineMetrics.of(idiom)
    switch idiom {
    case .mac:
      return columnWidth(windowWidth: windowWidth, detailWidth: detailWidth)
    case .phone, .pad:
      let column = isUsable(detailWidth) ? detailWidth : windowWidth
      guard isUsable(column) else { return line.width ?? lineWidth }
      let room = max(0, column - 2 * line.side)
      return line.width.map { min($0, room) } ?? room
    }
  }

  /// The room the list keeps under the bar is no longer counted here. It is the height of the
  /// bar itself, and the safe area takes it (`safeAreaInset`): a height
  /// measured off the screen and handed back to the window is what made the window of
  /// Transactions loop until AppKit gave up. What that count used to say —
  /// that the capsule, the chips and the selection bar are part of the room while the ↓ panel
  /// and the caption are not — is now the shape of the view, and `MainWindowLayoutTests`
  /// holds it.
  private static func isUsable(_ width: CGFloat) -> Bool { width.isFinite && width > 0 }
}

/// The page's own colour rising from nothing to full over the dock of the entry bar, so that what
/// scrolls under the capsule fades out instead of showing through around it.
struct EntryBarFade: View {
  @Environment(\.themeSurfaces) private var surfaces
  let height: CGFloat

  var body: some View {
    LinearGradient(
      stops: [
        .init(color: surfaces.background.opacity(0), location: 0),
        .init(color: surfaces.background, location: 0.45),
        .init(color: surfaces.background, location: 1),
      ],
      startPoint: .top, endPoint: .bottom
    )
    .frame(height: height)
    .allowsHitTesting(false)
    .accessibilityHidden(true)
  }
}

extension EnvironmentValues {
  /// Width of the whole window, measured once at the root of the scene. Views deep inside a
  /// split view only see their own column, and some sizes are defined by the window.
  @Entry var windowWidth: CGFloat = 0
}

/// The floating glass capsule that is always visible in the main window. Enter saves.
/// It keeps to a column of its own — centred above the content and bounded by
/// `EntryBarMetrics` — instead of stretching from one edge of the window to the other.
/// The ↓ panel grows out of the same `GlassEffectContainer`, so the two morph into one
/// another instead of stacking glass on glass.
///
/// `accessory` is another control of the same layer, shown just above the capsule — the
/// bar of a selection in the list. It lives in the same container for the same reason.
struct EntryBar<Accessory: View>: View {
  /// Width of the whole window: the bar takes a share of it.
  let windowWidth: CGFloat
  /// Width of the column the bar floats over: the bar never reaches its sides.
  let detailWidth: CGFloat
  /// How a new operation is filled in (`EntryStyle`): the floating line with the ↓ panel above
  /// it, or the form of every field in a column of its own — no line, no suggestions, the panel
  /// always open and saved with its own button.
  var style: EntryStyle = .line
  /// The ↓ panel is open from the start. A test opens it this way: a key press needs a key
  /// window, and a test host is not always given one.
  var opensDetails: Bool = false
  /// The selection of the window's lists, for the form at the side: an operation selected there
  /// opens in the form to be edited (`EntryFormEditor`). `nil`: the form only makes new ones.
  var operations: OperationActions? = nil
  /// On the phone and the tablet the line is not on screen until the round «+» shows it, and the
  /// keyboard comes only with it: the gate says when. `nil` (the Mac): always on screen.
  var phone: PhoneEntryAccess? = nil
  /// Glass of its own, or nothing. While it is shown it stands in the bar, so the safe area
  /// grows by its height and the last rows of the list can be scrolled out from under it. It
  /// morphs in and out of the capsule only inside an animated change; the screen that owns it
  /// animates its coming and going.
  @ViewBuilder var accessory: () -> Accessory

  @Dependency(\.environment) private var environment
  @Dependency(\.store) private var store
  @Dependency(\.compute) private var compute
  /// Handed to the reimbursement sheet, which SwiftUI lays out in a host of its own.
  @Environment(\.dependencies) private var dependencies
  @Environment(\.themeSurfaces) private var surfaces
  @Environment(\.appTheme) private var theme
  @Environment(\.layoutIdiom) private var layoutIdiom
  @FocusState private var focused: Bool
  @State private var hoversTheLine = false
  @State private var picksFiles = false
  /// Which of the quiet symbols beside the line has the keyboard (full keyboard access).
  enum ExtraSymbol { case attachment, question, details }
  @FocusState private var extraFocus: ExtraSymbol?

  @State private var text = ""
  @State private var dictation = EntryDictation()
  @Environment(\.scenePhase) private var scenePhase
  @State private var showsDetails = false
  /// The top of the line on the screen, for the height of the phone's panel above it.
  @State private var lineTop: CGFloat = .infinity
  /// A field of the form has the keyboard: «Save» answers Return then, and only then — the rest
  /// of the time Return belongs to whatever else in the window has the focus.
  @State private var formFocused = false
  /// The caption above the line: why it was not saved, or what the panel asks for.
  @State private var message: EntryLineMessage?
  /// One keystroke of Return saves once, however many ways AppKit hands it over.
  @State private var returnGate = EntrySaving.ReturnGate()
  @State private var model: EntryDraftModel?
  /// Money back from a person, waiting in its confirmation.
  @State private var moneyBack: MoneyBackPrefill?
  @State private var returnQuestion: ReturnQuestion?
  @State private var clarifiedReturn: TransactionEntry?
  @State private var pendingReturn: TransactionEntry?
  /// The payment form of a debt the money back repays in another currency than the debt's:
  /// waiting for the confirmation to close, then open.
  @State private var pendingRepayment: DebtSheet?
  @State private var repayment: DebtSheet?
  /// «Это было до сверки в 14:05?», waiting for the owner's answer before the save goes on.
  @State private var countQuestion: BeforeTheCountQuestion?
  /// The picker of purchases a refund takes money back from, while it is open.
  @State private var refundRequest: RefundPickerRequest?
  /// «Такая же операция уже записана — добавить ещё?», waiting for the owner's answer.
  @State private var repeatQuestion: RepeatQuestion?
  /// «Запись или план?» for an operation dated after today, waiting for the owner's answer.
  @State private var aheadQuestion: AheadQuestion?
  @State private var recordedReview: RecordedInputReview?
  @State private var awaitsRecordedReview = false
  /// What the owner's rules and the tags typed say about the line, under it (`EntryLineRules`).
  @State private var ruleHint: String?
  /// The chips under the line.
  @State private var templates = TemplatesModel()
  /// The quick line of the form: whether «Будет записано» is up.
  @State private var quick = QuickEntryFlow()
  @State private var inputHints = InputHintRun()
  @State private var keepsHintsWhenClearingLine = false
  /// The form at the side: the kind of the next operation has been chosen, and its fields are
  /// shown. After a save the form starts again from the kinds.
  @State private var kindChosen = false
  /// The form at the side: the saved operation selected in a list, edited in the form.
  @State private var editing: TransactionEditorModel?
  /// A transfer selected in a list of the window, edited in the form like an operation.
  @State private var editingTransfer: TransferEntry?
  /// «Сверх платежа X — уменьшить срок или платёж?», waiting for the owner's answer.
  @State private var prepayQuestion: PrepayQuestion?
  /// «Подождать?» before a big purchase, waiting for the owner's answer.
  @State private var pauseQuestion: PauseQuestion?
  /// «Сколько проехали с прошлой заправки?», waiting for the owner's answer.
  @State private var mileageQuestion: MileageQuestion?
  /// A thing bought in instalments, returned: the sheet that asks how the bank gives it back.
  @State private var instalmentReturn: InstalmentReturnRequest?
  /// «Распределить…» under the line, after an income.
  @State private var allocation: AllocationRequest?
  /// «Включить…» of the offer to count the tax of self-employment.
  @State private var settingUpSelfEmployment = false
  /// Quick entry: a pasted text of a bank, «ой, 350», places, the parts of a «;» line, drafts.
  @State private var fast = QuickEntryModel()
  /// The question mode of the line: Enter asks instead of writing (`QuestionLineModel`).
  @State private var questions = QuestionLineModel()
  @Namespace private var glass

  private var interpreter: any LineInterpreter {
    // The «#tags» of the line are taken out before it is read (`TaggingInterpreter`).
    TaggingInterpreter(
      base: CoreLineInterpreter(
        vocabulary: environment.vocabulary, calendar: environment.calendar,
        catalog: environment.currencyCatalog))
  }

  /// The first half of `body`, apart so that the iOS compiler checks the chain in time.
  private var observedBody: some View {
    Group {
      switch style {
      case .line:
        if let phone, !phone.isShown {
          collapsedBody
        } else {
          lineBody
            .transition(.move(edge: .bottom).combined(with: .opacity))
        }
      case .form: formBody
      }
    }
    .onAppear {
      // A screen appearing never opens the keyboard on the phone: only the owner's act does.
      focused = style == .line && phone == nil
      prepareModel()
      templates.attach(environment.references)
      fast.drafts.attach(SettingsDraftStore(settings: environment.settings))
      arrangeTheChips()
      if opensDetails || style == .form { showsDetails = true }
    }
    .onReceive(NotificationCenter.default.publisher(for: .focusEntryLine)) { _ in
      if let phone {
        // ⌘N on a hardware keyboard, or the palette: the line comes up and takes the keyboard.
        if phone.gate.send(.newEntryRequested), phone.isShown { focusTheLineSoon() }
        return
      }
      startNewOperation()
    }
    // ↑ on the newest row of the list, or Esc in it: the keyboard comes back to the line.
    .onReceive(NotificationCenter.default.publisher(for: .returnToEntryLine)) { _ in
      if let phone, !phone.isShown { return }
      focused = style == .line
    }
    // The line going away takes the keyboard and the open panel with it.
    .onChange(of: phone?.isShown) { _, shown in
      guard shown == false else { return }
      inputHints.cancel()
      dictation.stop()
      focused = false
      showsDetails = false
      message = nil
      #if os(iOS)
        UIApplication.shared.sendAction(
          #selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
      #endif
    }
    // Goals and debts made in Planning or Debts belong in the pickers of the ↓ panel at once
    // (review of the app, 19.09): read again when the panel opens and after each write. The
    // defaults are laid as it opens too: an operation entered in the panel alone never passes
    // through the line, and is not saved without the default payment method.
    .onChange(of: showsDetails) { _, shown in
      guard shown else { return }
      model?.prepareForPanel(today: environment.today)
      readTheLineIntoThePanel()
    }
    // The open panel shows what the line says as it is typed, not only after Enter. The notice
    // that an operation became a plan has said what it had to: the next line starts clean.
    .onChange(of: text) { old, new in
      inputHints.cancel()
      if keepsHintsWhenClearingLine && new.isEmpty {
        keepsHintsWhenClearingLine = false
      } else {
        model?.clearAppleHints(retract: true)
      }
      dictation.lineChanged(to: new)
      if message?.isNotice == true { message = nil }
      // A question is not read as an operation: no bank text, no panel, no rules.
      if questions.isActive {
        questions.textChanged()
        return
      }
      // A text of a bank pasted into the line is read; any other paste stays as it came.
      if let replaced = fast.lineChanged(
        old: old, new: new, environment: environment, compute: compute)
      {
        text = replaced
        return
      }
      readTheLineIntoThePanel()
      scheduleInputHints()
      refreshRuleHint()
    }
    .modifier(
      CarriesBankFields(bank: fast.bank?.message, finishing: fast.drafts.finishing, model: model)
    )
    // The form at the side follows the selection of the window's lists: one operation selected
    // is edited in it, anything else brings the new operation back.
    .onChange(of: operations?.selection, initial: true) { _, selection in
      followTheSelection(selection ?? [])
    }
    .onAppear { offerTheFormForEditing() }
  }

  var body: some View {
    observedBody
      .onChange(of: environment.entryAppleHintsEnabled) { _, enabled in
        inputHints.cancel()
        model?.clearAppleHints(retract: true)
        if enabled {
          readTheLineIntoThePanel()
          scheduleInputHints()
        }
      }
      .onDisappear {
        inputHints.cancel()
        dictation.stop()
        if style == .form { operations?.opensEditor = nil }
      }
      .modifier(
        DictationStops(
          dictation: dictation, scenePhase: scenePhase,
          language: environment.language.resolvedCode, style: style)
      )
      .onChange(of: compute.generation) { _, _ in
        inputHints.cancel()
        model?.clearAppleHints(retract: true)
        followTheEditedOperation()
        if showsDetails || environment.entryAppleHintsEnabled { model?.reload() }
        readTheLineIntoThePanel()
        scheduleInputHints()
        // The chips too: a restore or an archive brought in replaces them.
        templates.reload()
        fast.drafts.reload()
        questions.askWaiting(compute: compute)
      }
      .returnQuestion(
        $returnQuestion,
        onDismiss: {
          if let saved = pendingReturn {
            pendingReturn = nil
            clarifiedReturn = saved
            var draft = TransactionDraft(entry: saved)
            draft.kind = .reimbursement
            draft.parts = [PartDraft(amount: draft.amount)]
            moneyBack = MoneyBackPrefill(draft: draft, savedRefund: saved)
          }
        },
        fromPerson: { pendingReturn = $0 }
      )
      // Cancelled, the confirmation leaves the line as it was; recorded, it clears it like a
      // save. A person who owes nothing, or owes on a debt, sends the money back to the line as
      // income or as that debt's repayment.
      .sheet(
        item: $moneyBack,
        onDismiss: {
          // One sheet at a time: the payment form of the debt opens once the confirmation is gone.
          repayment = pendingRepayment
          pendingRepayment = nil
          clarifiedReturn = nil
        }
      ) { prefill in
        MoneyBackConfirmSheet(
          prefill: prefill,
          recordAsIncome: { recordMoneyBack(.income, from: $0) },
          recordAsDebtRepayment: { recordMoneyBack(.debtRepayment($0), from: $1) },
          recorded: {
            if prefill.savedRefund == nil, let model { finishSaving(model) }
          }
        )
        .handingOver(dependencies)
      }
      // Written there, the repayment clears the line like a save; cancelled, the line stays.
      .sheet(item: $repayment) { form in
        DebtSheetView(sheet: form, onDone: { if let model { finishSaving(model) } })
          .handingOver(dependencies)
      }
      // A thing bought in instalments, returned: written there, split as the owner says, the line
      // clears like a save; cancelled, the line stays.
      .sheet(item: $instalmentReturn) { request in
        InstalmentReturnSheet(refund: request.refund, debt: request.debt) { written in
          if written, let model { finishSaving(model) }
        }
        .handingOver(dependencies)
      }
      .sheet(item: $allocation) { request in
        AllocationSheetView(request: request)
          .handingOver(dependencies)
      }
      .sheet(isPresented: $settingUpSelfEmployment) {
        SelfEmploymentSetupSheet()
          .handingOver(dependencies)
      }
      .quickEntrySheets(fast, text: $text)
      // The ↓ panel asks for the picker through the model: read here, in the body, so the ask
      // is seen, and handed to the sheet.
      .onChange(of: model?.refundPicking) { _, request in
        guard let request else { return }
        model?.refundPicking = nil
        refundRequest = request
      }
      // A refund picks the purchase it takes money back from; asked by Enter, the save goes on
      // once one is picked — or «Без покупки».
      .sheet(item: $refundRequest) { request in
        if let model {
          RefundPicker(entry: model) {
            guard request.savesAfterChoice else { return }
            Task { @MainActor in commit(model) }
          }
          .handingOver(dependencies)
        }
      }
      // The answers date the operation before or after each count of its day, and the save
      // goes on at the moment they give.
      .beforeTheCountQuestions($countQuestion) { moment in
        guard let model else { return }
        model.stampCount(moment)
        commit(model)
      }
      // A transfer is written from the panel, as an operation is: its questions — the counts of
      // its day, money left on an archived account — are asked over the bar, open panel or not.
      .transferQuestions(model?.transfer)
      // A transfer the line wrote at once and was refused: the panel opens on the reason.
      .onChange(of: model?.transfer?.refusal) { _, refusal in
        guard refusal != nil, style == .line, !showsDetails else { return }
        withAnimation(.snappy) { showsDetails = true }
      }
      // Two questions before a new operation is written, each on a view of its own: a record or a
      // plan, for a date after today; and «такая же уже записана», for a repeat of the last minutes.
      .background {
        Color.clear.confirmationDialog(
          aheadQuestion.map { $0.title(environment) } ?? "",
          isPresented: Binding(
            get: { aheadQuestion != nil },
            set: { if !$0 { aheadQuestion = nil; finishRecordedReviewAfterDismissal() } }),
          titleVisibility: .visible, presenting: aheadQuestion
        ) { question in
          if question.isFar(environment) {
            Button(
              environment.language(question.recordKey(environment), table: "Entry"), role: .cancel
            ) {
              recordAhead()
            }
            Button(environment.language("entry.ahead.today", table: "Entry")) {
              moveRecordedEntryToToday()
            }
            if question.canPlan {
              Button(environment.language(question.planKey, table: "Entry")) {
                makeAPlan(of: question)
              }
            }
          } else {
            Button(environment.language("entry.ahead.record", table: "Entry"), role: .cancel) {
              recordAhead()
            }
            Button(environment.language(question.planKey, table: "Entry")) {
              makeAPlan(of: question)
            }
          }
        } message: { _ in
          Text(
            verbatim: environment.language(
              "entry.ahead.recorded",
              table: "Entry"))
        }
      }
      .background {
        Color.clear.confirmationDialog(
          environment.language("entry.repeat.title", table: "Entry"),
          isPresented: Binding(
            get: { repeatQuestion != nil },
            set: { if !$0 { repeatQuestion = nil; finishRecordedReviewAfterDismissal() } }),
          titleVisibility: .visible, presenting: repeatQuestion
        ) { _ in
          Button(environment.language("entry.repeat.keep", table: "Entry"), role: .cancel) {
            addTheRepeat()
          }
          Button(environment.language("entry.repeat.remove", table: "Entry"), role: .destructive) {
            removeTheRecordedRepeat()
          }
        } message: { question in
          Text(verbatim: question.message(environment))
        }
      }
      .background {
        Color.clear
          .pauseDialog($pauseQuestion) { recordAfterPause() }
          .mileageAlert($mileageQuestion) { asked, km in answerMileage(asked, km: km) }
        Color.clear.confirmationDialog(
          prepayQuestion.map { $0.title(environment) } ?? "",
          isPresented: Binding(
            get: { prepayQuestion != nil }, set: { if !$0 { prepayQuestion = nil } }),
          titleVisibility: .visible, presenting: prepayQuestion
        ) { question in
          ForEach(question.choices, id: \.self) { choice in
            Button(environment.language(PrepayQuestion.key(of: choice), table: "Entry")) {
              answerPrepay(choice)
            }
          }
          Button(environment.language("action.cancel"), role: .cancel) {}
        } message: { _ in
          Text(verbatim: environment.language("entry.prepay.message", table: "Entry"))
        }
      }
  }

  /// «Записать» of «Подождать?»: the purchase is written; the question is not asked again.
  private func recordAfterPause() {
    guard let model else { return }
    AppLog.info("entry.pauseRecorded", .ui, "a big purchase was recorded without the pause")
    model.pauseAnswered = true
    continueSaving(model)
  }

  /// The mileage typed, or «Не помню»: the fill-up is written with what was said.
  private func answerMileage(_ asked: MileageQuestion, km: Int?) {
    guard let model else { return }
    model.answerMileage(km, previous: asked.previous)
    continueSaving(model)
  }

  /// «Уменьшить срок», «Уменьшить платёж» or «Это платёж вперёд»: the payment is written with
  /// the answer.
  private func answerPrepay(_ choice: PrepayChoice) {
    guard let model else { return }
    model.prepayChoice = choice
    continueSaving(model)
  }

  /// «Очистить» of the form: what was typed is dropped and the defaults are laid again.
  private func clearTheForm() {
    inputHints.cancel()
    dictation.stop()
    guard let model else { return }
    model.reset()
    model.reload()
    model.prepareForPanel(today: environment.today)
    message = nil
    kindChosen = false
    quick.dismiss()
    model.focusRequest = .control(.quick)
  }

  /// Double click and «Изменить» of a list open the operation in the form, not in a sheet.
  private func offerTheFormForEditing() {
    guard style == .form, let operations else { return }
    operations.opensEditor = { entry in operations.selection = [entry.id] }
    operations.opensTransferEditor = { transfer in operations.selection = [transfer.id] }
  }

  /// One operation selected in a list of the window is edited in the form; nothing, several rows
  /// or a transfer bring the new operation back. An edit not saved goes with the selection, as
  /// it goes when the edit sheet is closed.
  private func followTheSelection(_ selection: Set<UUID>) {
    guard style == .form else { return }
    guard let entry = EntryFormSelection.operation(selection, find: findOperation) else {
      if editing != nil { editing = nil }
      followTheSelectedTransfer(selection)
      return
    }
    editingTransfer = nil
    guard editing?.id != entry.id else { return }
    editing = TransactionEditorModel(
      entry: entry, environment: environment, tree: compute.snapshot?.ledger.tree ?? CategoryTree())
    AppLog.info("entry.formEdits", .ui, "an operation selected in a list opened in the form")
  }

  /// One transfer selected is edited in the form; anything else leaves the form to a new
  /// operation.
  private func followTheSelectedTransfer(_ selection: Set<UUID>) {
    guard selection.count == 1, let id = selection.first,
      let found = TransferEditing.find(id, in: store)
    else {
      if editingTransfer != nil { editingTransfer = nil }
      return
    }
    guard editingTransfer?.form.previous?.id != found.id else { return }
    editingTransfer = TransferEntry(form: found.form(calendar: environment.calendar))
    AppLog.info("entry.formEditsTransfer", .ui, "a transfer selected in a list opened in the form")
  }

  private func findOperation(_ id: UUID) -> TransactionEntry? {
    store.entry(id: id) ?? compute.snapshot?.ledger.entry(id)
  }

  /// The data changed under the operation being edited: as the inspector follows it.
  private func followTheEditedOperation() {
    guard let current = editing else { return }
    switch current.follow(findOperation(current.id)) {
    case .stay: break
    case .close: stopEditing()
    case .reopen(let fresh):
      editing = TransactionEditorModel(
        entry: fresh, environment: environment,
        tree: compute.snapshot?.ledger.tree ?? CategoryTree())
    }
  }

  /// «Отмена», Esc or a save in the form's editing: the selection goes, and with it the editing;
  /// the form stands ready for a new operation.
  private func stopEditing() {
    editing = nil
    editingTransfer = nil
    operations?.selection = []
    model?.focusRequest = .control(.quick)
  }

  /// The transfer the line named: its accounts, amount, day and note in the fields of a transfer
  /// (`TransferForm.fromTheLine`) — written at once when nothing is left to choose, else the
  /// panel opens on them, nothing written.
  private func startTransfer(fromTheLine reading: TransferReading, model: EntryDraftModel) {
    var form = TransferForm(
      fromTheLine: reading, draft: model.draft, accounts: model.paymentMethods,
      calendar: environment.calendar)
    model.takeBankFee(into: &form)
    let atOnce = form.savesAtOnce(reading)
    AppLog.info(
      "entry.transferFromLine", .ui, "the line named a transfer",
      [LogPair("complete", .flag(reading.isComplete)), LogPair("atOnce", .flag(atOnce))])
    message = nil
    let transfer = TransferEntry(form: form, fromTheLine: true)
    model.transfer = transfer
    if atOnce {
      saveTheTransfer(transfer, model)
      return
    }
    // Something is left to choose: the fields of the transfer, with what the line said.
    kindChosen = true
    if !showsDetails { withAnimation(.snappy) { showsDetails = true } }
  }

  /// The transfer of the panel written — the questions of its save asked on the way —; the line,
  /// the panel and the draft start over as after an operation. Refused, the reason stands under
  /// its fields and nothing is cleared.
  private func saveTheTransfer(_ transfer: TransferEntry, _ model: EntryDraftModel) {
    message = nil
    transfer.save(TransferActions(environment: environment, store: store)) {
      if transfer.fromTheLine { GuideStore.shared.report(GuideEvent.transferFromLine) }
      finishSaving(model)
    }
  }

  /// What the line says goes into the fields of the open transfer (`TransferForm.take`); false
  /// when its number is no amount.
  @discardableResult
  private func take(
    _ reading: InputLineReading, into transfer: TransferEntry, model: EntryDraftModel
  ) -> Bool {
    let parsed = reading.parsed
    var amount: AmountE4?
    if let typed = parsed.amount {
      guard let read = try? AmountE4(decimal: typed) else { return false }
      amount = read
    }
    transfer.form.take(
      line: parsed.transfer, amount: amount, currency: parsed.currency, day: parsed.date,
      accounts: model.paymentMethods)
    return true
  }

  /// Return with a transfer in the panel: the line, when it says something, goes into its fields
  /// first; then the transfer is saved.
  private func saveTheTransfer(
    _ transfer: TransferEntry, line trimmed: String, model: EntryDraftModel
  ) {
    if !trimmed.isEmpty {
      let reading = interpreter.read(trimmed, today: environment.today, kind: model.draft.kind)
      if let problem = reading.parsed.dateProblem {
        message = .date(problem)
        return
      }
      if let problem = reading.timeProblem {
        message = .time(problem)
        return
      }
      guard take(reading, into: transfer, model: model) else {
        message = .error("entry.error.amountTooLarge")
        return
      }
    }
    saveTheTransfer(transfer, model)
  }

  private func recordAhead() {
    aheadQuestion = nil
    recordedReview = nil
    finishRecordedReviewAfterDismissal()
  }

  private func moveRecordedEntryToToday() {
    guard let review = recordedReview else { return }
    do {
      let change = try review.todayChange(environment: environment)
      guard store.apply(change) else {
        message = .error("entry.error.notSaved")
        return
      }
      aheadQuestion = nil
      recordedReview = nil
      finishRecordedReviewAfterDismissal()
    } catch {
      message = .error(EntryCommit.errorKey(of: error))
    }
  }

  private func makeAPlan(of question: AheadQuestion) {
    guard let review = recordedReview else { return }
    guard store.apply(review.planChange(question, environment: environment)) else {
      message = .error("entry.error.notSaved")
      return
    }
    aheadQuestion = nil
    recordedReview = nil
    finishRecordedReviewAfterDismissal()
    message = .planned(question.plan, question.day)
  }

  private func addTheRepeat() {
    repeatQuestion = nil
    recordedReview = nil
    finishRecordedReviewAfterDismissal()
  }

  private func removeTheRecordedRepeat() {
    guard let review = recordedReview else { return }
    guard store.delete(id: review.entry.id) else {
      message = .error("entry.error.notSaved")
      return
    }
    repeatQuestion = nil
    recordedReview = nil
    finishRecordedReviewAfterDismissal()
  }

  private func finishRecordedReviewAfterDismissal() {
    Task { @MainActor in
      await Task.yield()
      guard awaitsRecordedReview, aheadQuestion == nil, repeatQuestion == nil else { return }
      awaitsRecordedReview = false
      recordedReview = nil
      if let next = fast.nextPart() {
        text = next
        saveTheLine()
      } else {
        if style == .form {
          NotificationCenter.default.post(name: .entryFormSaved, object: nil)
        }
        phone?.gate.send(.saved)
      }
    }
  }

  /// The save goes on after the dialog that asked has gone: the next question it may ask — the
  /// counts of the day — is presented by a window that has just closed one, and a window takes
  /// the next only once the first is gone.
  private func continueSaving(_ model: EntryDraftModel) {
    Task { @MainActor in
      try? await Task.sleep(for: .milliseconds(300))
      commit(model)
    }
  }

  /// The phone with no line on screen: only what stands with it — the bar of a selection.
  private var collapsedBody: some View {
    GlassEffectContainer(spacing: 12) {
      accessory()
        .glassEffectID("accessory", in: glass)
    }
    .frame(
      width: EntryBarMetrics.columnWidth(
        windowWidth: windowWidth, detailWidth: detailWidth, idiom: idiom))
  }

  /// The line is up on the phone: it asks for the keyboard once it is in the view, and again a
  /// moment later (the field may not be in the window yet).
  private func focusTheLineSoon() {
    focused = true
    Task { @MainActor in
      try? await Task.sleep(for: .milliseconds(150))
      if phone?.isShown == true { focused = true }
    }
  }

  /// The native editor keeps its keyboard handling apart from the capsule's controls.
  private var entryTextField: some View {
    TextField(
      text: $text,
      prompt: Text(
        verbatim: questions.isActive
          ? QuestionsText.t("questions.prompt", environment)
          : environment.language(
            idiom == .phone ? "entry.phone.placeholder" : "entry.placeholder",
            table: "Entry"))
    ) {
      Text(verbatim: environment.language("entry.amount", table: "Entry"))
    }
    .textFieldStyle(.plain)
    .appFont(AppFont.system(size: line.text))
    .focused($focused)
    // The line was shown by the owner's «+» (or ⌘N): the keyboard comes with it.
    .onAppear { if phone != nil { focusTheLineSoon() } }
    .accessibilityIdentifier("entry.line")
    .onSubmit(save)
    // ↓ walks the list of operations from the newest, and only while the line has
    // focus: a window-wide shortcut would swallow arrow keys meant for the list.
    // It opens nothing — the panel opens with Tab and the chevron.
    .onKeyPress(.downArrow) { press(.down) }
    .onKeyPress(.upArrow) { press(.up) }
    // Esc closes the panel and keeps the draft. With the panel closed it is not
    // ours, so it goes on to whatever else wants it.
    .onKeyPress(.escape) { press(.escape) }
    // Tab opens the panel and goes to the first field of the owner's order, and with the
    // panel open it goes there too, Shift-Tab to the last; with the panel closed
    // Shift-Tab is the window's.
    .onKeyPress(keys: [.tab, PanelTabOrder.backTab]) { key in tab(key) }
    // Last, over the field and its keys: where the guide frames the line.
    .guideTarget("entry.line")
    .entryImportPaste(environment, focused: focused)
  }

  /// The floating glass capsule with the chips above it and the ↓ panel over them.
  private var lineBody: some View {
    GlassEffectContainer(spacing: 12) {
      VStack(alignment: idiom == .mac ? .center : .leading, spacing: EntryBarMetrics.spacing) {
        if environment.entryChipsShown {
          TemplatesStrip(
            model: templates,
            currencyOf: { Templates.currency(of: $0, in: environment, model: model) }
          ) { template in
            // A chip with a blank («Такси до работы — ? ₽») puts its words in and waits for the sum.
            text = QuickSuggest.lineForBlank(template) ?? templateLine(for: template)
            focused = true
          }
          .frame(
            width: EntryBarMetrics.chipsWidth(
              windowWidth: windowWidth, detailWidth: detailWidth, idiom: idiom)
          )
          .accessibilityIdentifier("entry.templates")
        }

        if let model {
          AppleInputHintPreview(model: model, environment: environment) {
            showsDetails = true
          }
        }

        accessory()
          .glassEffectID("accessory", in: glass)

        GlassCapsule(insets: capsuleInsets) {
          HStack(spacing: line.gap) {
            if idiom == .phone && !text.isEmpty {
              // The design's «+» before a typed line writes it, as Return does.
              Button(action: save) {
                Text(verbatim: "+")
                  .appFont(AppFont.system(size: 18, weight: .medium))
                  .foregroundStyle(surfaces.onAccent)
                  .frame(width: 32, height: 32)
                  .background(surfaces.accent, in: Circle())
                  .frame(width: sendTouchTarget, height: sendTouchTarget)
                  .contentShape(Rectangle())
              }
              .buttonStyle(.plain)
              .disabled(!EntrySaving.isOffered(line: text, showsDetails: showsDetails))
              .accessibilityLabel(
                Text(verbatim: environment.language("entry.save", table: "Entry"))
              )
              .accessibilityIdentifier("entry.line.write")
            } else if idiom == .phone {
              Text(verbatim: "✦")
                .appFont(AppFont.system(size: line.text, weight: .semibold))
                .foregroundStyle(theme.accentContent)
                .frame(width: line.icon + 2, height: line.icon + 2)
                .accessibilityHidden(true)
            } else {
              // The sparkles in the accent, as the design draws the start of the line.
              Image(systemName: "sparkles")
                .appFont(AppFont.system(size: line.icon, weight: .medium))
                .foregroundStyle(surfaces.accent)
                .frame(width: line.icon + 2, height: line.icon + 2)
                .accessibilityHidden(true)
                // The tip hangs on the symbol beside the line, not on the field: the field keeps
                // its keys — Tab into the panel — to itself.
                .popoverTip(EntryLineTip(), arrowEdge: .top)
            }
            entryTextField
              // The native editor may shrink when another action is added to the capsule.
              // Its intrinsic prompt width must not push the quiet symbols outside the bar.
              .frame(minWidth: 0, maxWidth: .infinity)

            // At rest on the Mac the three stay in the tree and the key loop, folded to nothing:
            // VoiceOver and Tab reach them, and focus on one shows them all.
            HStack(spacing: symbolGap) {
              EntryAttachmentButton(
                environment: environment, iconSize: line.icon, picking: $picksFiles,
                touchTarget: idiom == .phone ? EntryLineMetrics.phoneTouchTarget : nil
              )
              .focused($extraFocus, equals: .attachment)
              .frame(
                width: idiom == .phone ? EntryLineMetrics.phoneTouchTarget : line.icon + 2,
                height: idiom == .phone ? EntryLineMetrics.phoneTouchTarget : line.icon + 2
              )
              .modifier(FoldedWhileTyping(folded: idiom == .phone || foldsStartSymbols))

              // «Вопрос»: the line asks about the data instead of writing; the mode is this button's,
              // never the text's. A quiet symbol of the line, as the design draws its symbols.
              Button(action: toggleQuestionMode) {
                lineSymbol(questions.isActive ? "questionmark.bubble.fill" : "questionmark.bubble")
              }
              .buttonStyle(.plain)
              .foregroundStyle(questions.isActive ? surfaces.accent : surfaces.secondary)
              .help(QuestionsText.t("questions.mode.help", environment))
              .accessibilityLabel(
                Text(verbatim: QuestionsText.t("questions.mode.label", environment))
              )
              .accessibilityAddTraits(questions.isActive ? [.isSelected] : [])
              .focused($extraFocus, equals: .question)
              .accessibilityIdentifier("entry.question.toggle")
              .modifier(FoldedWhileTyping(folded: idiom == .phone || foldsStartSymbols))

              if idiom != .phone {
                Button(action: toggleDetails) {
                  lineSymbol(showsDetails ? "chevron.up" : "chevron.down")
                    // The closed panel still holds choices the next line will keep: a dot says
                    // so, and the help and VoiceOver say what it means.
                    .overlay(alignment: .topTrailing) {
                      if carriesChoices {
                        Circle()
                          .fill(surfaces.accent)
                          .frame(width: 6, height: 6)
                          .offset(x: 3, y: -1)
                          .accessibilityHidden(true)
                      }
                    }
                }
                .buttonStyle(.plain)
                .foregroundStyle(surfaces.secondary)
                .help(
                  environment.language(
                    carriesChoices ? "entry.detailsCarried" : "entry.details", table: "Entry")
                )
                .accessibilityLabel(
                  Text(verbatim: environment.language("entry.details", table: "Entry"))
                )
                .accessibilityValue(
                  Text(
                    verbatim: carriesChoices
                      ? environment.language("entry.detailsCarried", table: "Entry") : "")
                )
                .disabled(questions.isActive)
                .focused($extraFocus, equals: .details)
                .accessibilityIdentifier("entry.details.toggle")
                .guideTarget("entry.details.toggle")
              }

            }
            // Folded by width alone: an opacity of 0 would take them out of accessibility.
            .frame(width: showsExtraSymbols ? nil : 0)
            .padding(.leading, showsExtraSymbols ? 0 : -line.gap)
            .clipped()
            .allowsHitTesting(showsExtraSymbols)

            dictationButton
              .modifier(FoldedWhileTyping(folded: idiom == .phone && !text.isEmpty))
              .padding(.leading, showsPhoneDictation ? symbolGap - line.gap : 0)

            // «Записать» (or «Спросить»): the send arrow at the end of the line, in the accent
            // while there is something to send, quiet while there is not.
            let sendable =
              questions.isActive
              ? !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
              : EntrySaving.isOffered(line: text, showsDetails: showsDetails)
            Button {
              if chevronOpensDetails { toggleDetails() } else { save() }
            } label: {
              if idiom == .phone && !text.isEmpty {
                Image(systemName: "chevron.down")
                  .appFont(AppFont.system(size: 13, weight: .medium))
                  .foregroundStyle(surfaces.secondary)
                  .frame(width: line.send, height: line.send)
                  .background(theme.surfaceSegmented, in: Circle())
                  .frame(width: sendTouchTarget, height: sendTouchTarget)
                  .contentShape(Rectangle())
              } else if idiom == .phone {
                Image(systemName: "arrow.up")
                  .appFont(AppFont.system(size: 16, weight: .semibold))
                  .foregroundStyle(surfaces.onAccent)
                  .frame(width: line.send, height: line.send)
                  .background(surfaces.accent, in: Circle())
                  .frame(width: sendTouchTarget, height: sendTouchTarget)
                  .contentShape(Rectangle())
              } else {
                Image(systemName: "arrow.up.circle")
                  .appFont(AppFont.system(size: sendGlyph, weight: .medium))
                  .frame(width: sendGlyph, height: sendGlyph)
                  .frame(width: line.send, height: line.send)
                  .frame(width: sendTouchTarget, height: sendTouchTarget)
                  .contentShape(Rectangle())
              }
            }
            .buttonStyle(.plain)
            .foregroundStyle(sendable ? surfaces.accent : surfaces.secondary)
            .help(
              questions.isActive
                ? QuestionsText.t("questions.ask", environment)
                : environment.language("entry.save", table: "Entry")
            )
            .accessibilityLabel(
              Text(
                verbatim: questions.isActive
                  ? QuestionsText.t("questions.ask", environment)
                  : environment.language(
                    chevronOpensDetails ? "entry.details" : "entry.save", table: "Entry"))
            )
            // While the panel is open Return saves wherever the focus is — a menu, the date,
            // a checkbox — as Enter in the line does. An open menu takes Return itself.
            .keyboardShortcut(showsDetails && !chevronOpensDetails ? .defaultAction : nil)
            .disabled(chevronOpensDetails ? false : !sendable)
            .accessibilityIdentifier(
              chevronOpensDetails ? "entry.details.toggle" : "entry.line.send"
            )
            .padding(.leading, symbolGap - line.gap)
          }
          .frame(minHeight: line.height - 2 * line.vertical)
        }
        .accessibilityElement(children: .contain)
        // Whatever the capsule folds away at rest stays one VoiceOver action away.
        .accessibilityAction(
          named: Text(verbatim: QuestionsText.t("questions.mode.label", environment))
        ) {
          toggleQuestionMode()
        }
        .accessibilityAction(
          named: Text(verbatim: environment.language("entry.details", table: "Entry"))
        ) { if !questions.isActive { toggleDetails() } }
        .accessibilityAction(
          named: Text(verbatim: environment.language("import.attachment.add", table: "Import"))
        ) { if EntryImportReceiving.isAllowed(environment) { picksFiles = true } }
        .accessibilityAction(
          named: Text(
            verbatim: environment.language(
              dictation.isActive ? "entry.dictation.stop" : "entry.dictation.start",
              table: "Entry"
            ))
        ) { toggleDictation() }
        .accessibilityIdentifier("entry.line.capsule")
        .entryImportDrop(environment)
        .contextMenu {
          if idiom == .phone {
            Button(environment.language("import.attachment.add", table: "Import")) {
              if EntryImportReceiving.isAllowed(environment) { picksFiles = true }
            }
            Button(QuestionsText.t("questions.mode.label", environment)) {
              toggleQuestionMode()
            }
            Button(environment.language("entry.details", table: "Entry")) { toggleDetails() }
            let dictationKey =
              dictation.isActive ? "entry.dictation.stop" : "entry.dictation.start"
            Button(environment.language(dictationKey, table: "Entry")) {
              toggleDictation()
            }
          }
        }
        .onHover { hoversTheLine = $0 }
        .glassEffectID("capsule", in: glass)
        // Above the capsule, not under it: the capsule keeps its place at the bottom of the
        // window while the result of a formula or an error comes and goes. It hangs over the
        // capsule instead of standing in the stack so that it adds nothing to the height —
        // otherwise the list would be nudged by every keystroke that changes what a formula
        // comes to.
        .overlay(alignment: .top) {
          standing(
            above: VStack(alignment: .leading, spacing: 6) {
              if questions.isActive {
                QuestionPanel(model: questions) { again in
                  text = again
                  askTheQuestion()
                }
              } else {
                if !showsDetails {
                  QuickEntryStrip(
                    model: fast, text: $text, applyCorrection: applyTheCorrection,
                    refocus: { focused = true })
                }
                questionNudge
              }
              dictationHint
              caption
            })
        }
      }
      // The ↓ panel stands above the whole bar and adds nothing to its height either. The
      // room the list keeps under the bar is the safe area's, and the safe area takes it from
      // what stands in this stack — a panel counted in would shove the whole list down the
      // moment somebody pressed ↓. It stays inside the same `GlassEffectContainer`, so it
      // still morphs out of the capsule.
      .overlay(alignment: .top) {
        standing(
          above: Group { if showsDetails, let model { detailsPanel(model) } },
          width: EntryBarMetrics.panelWidth(
            windowWidth: windowWidth, detailWidth: detailWidth, idiom: idiom)
        )
      }
    }
    // Where the line stands on the screen: the phone's panel takes no more than the room above it.
    .onGeometryChange(for: CGFloat.self) {
      $0.frame(in: .global).minY
    } action: {
      // geometry: the line's top only caps the panel above it; it never sizes the line itself.
      lineTop = $0
    }
    // The capsule sets the dock's width; the wider panel stays centered over it and the
    // narrower templates strip is centered within it, in the same glass container.
    .frame(
      width: EntryBarMetrics.columnWidth(
        windowWidth: windowWidth, detailWidth: detailWidth, idiom: idiom)
    )
    // The space the last row of the list keeps above the bar, and the space the bar keeps
    // above the bottom of the window. Together with the bar itself they are the whole of the
    // safe area it asks for.
    .padding(.top, EntryBarMetrics.contentGap)
    .padding(.bottom, EntryBarMetrics.bottomInset(idiom: idiom))
    // The rows that scroll under the bar fade out into the page instead of running behind the
    // capsule (the Mac's and the tablet's capsule floats over a scrolling column).
    .background(alignment: .bottom) {
      if idiom != .phone {
        EntryBarFade(
          height: line.height + EntryBarMetrics.contentGap + EntryBarMetrics.bottomInset
            + EntryBarMetrics.fadeReach
        )
        .frame(width: detailWidth.isFinite && detailWidth > 0 ? detailWidth : windowWidth)
      }
    }
  }

  private var dictationButton: some View {
    let key = dictation.isActive ? "entry.dictation.stop" : "entry.dictation.start"
    return Button {
      toggleDictation()
    } label: {
      lineSymbol(dictation.isActive ? "stop.circle.fill" : "mic")
    }
    .buttonStyle(.plain)
    .foregroundStyle(dictation.isActive ? surfaces.accent : surfaces.secondary)
    .help(environment.language(key, table: "Entry"))
    .accessibilityLabel(Text(verbatim: environment.language(key, table: "Entry")))
    .accessibilityAddTraits(dictation.isActive ? [.isSelected] : [])
    .accessibilityIdentifier("entry.dictation.toggle")
    .frame(
      width: idiom == .phone ? EntryLineMetrics.phoneTouchTarget : nil,
      height: idiom == .phone ? EntryLineMetrics.phoneTouchTarget : nil
    )
    .contentShape(Rectangle())
    .onDisappear { dictation.stop() }
  }

  private func toggleDictation() {
    let lineBinding = $text
    Task {
      await dictation.toggle(
        interfaceCode: environment.language.resolvedCode,
        readLine: { lineBinding.wrappedValue },
        writeLine: { lineBinding.wrappedValue = $0 })
    }
  }

  @ViewBuilder
  private var dictationHint: some View {
    if let key = dictation.state.hintKey {
      Label {
        Text(verbatim: environment.language(key, table: "Entry"))
      } icon: {
        Image(systemName: dictation.state == .listening ? "mic.fill" : "info.circle")
      }
      .appFont(.caption)
      .foregroundStyle(surfaces.secondary)
      .fixedSize(horizontal: false, vertical: true)
      .accessibilityIdentifier("entry.dictation.hint")
    }
  }

  /// The Mac's capsule rests as the design draws it (Figma 346:118360): the sparkles, the words,
  /// the microphone and the send arrow. The attachment, the question mode and the panel's chevron
  /// come while the line is used — hovered, typed in, or with the panel or the question mode
  /// open — so nothing they do is lost (the line is focused from the start, so focus alone
  /// would show them always, and the design's resting capsule would never be seen). The phone and the tablet keep them always.
  private var showsExtraSymbols: Bool {
    idiom != .mac || hoversTheLine || extraFocus != nil || !text.isEmpty || showsDetails
      || questions.isActive || carriesChoices
  }

  /// The design of the device the line is drawn by.
  private var idiom: LayoutIdiom { LayoutIdiom.resolved(layoutIdiom) }

  /// The bottom of the status bar of the screen the line is on: the phone's panel stays under it.
  private var screenTop: CGFloat {
    #if os(iOS)
      UIApplication.shared.connectedScenes
        .compactMap { ($0 as? UIWindowScene)?.keyWindow }.first?.safeAreaInsets.top ?? 0
    #else
      0
    #endif
  }

  /// The room between the symbols at the end of the line. A phone's are 44 pt to the touch each,
  /// far wider than they are drawn: put side by side with the design's gap on top, five of them
  /// left the words of the line 49 pt of a 402 pt screen.
  private var symbolGap: CGFloat { idiom == .phone ? 0 : line.gap }

  private var showsPhoneDictation: Bool { idiom != .phone || text.isEmpty }

  /// The attachment and the question mode start a line: on a phone they fold away once something
  /// is typed (not in the question mode), and the words get their room.
  private var foldsStartSymbols: Bool {
    idiom == .phone && !text.isEmpty && !questions.isActive
  }

  /// The numbers of the line on this device.
  private var line: EntryLineMetrics { EntryLineMetrics.of(idiom) }

  /// On a phone the typed line's chevron opens the sheet of the details; the «+» before the line
  /// writes it.
  private var chevronOpensDetails: Bool {
    idiom == .phone && !text.isEmpty && !questions.isActive
  }

  private var sendTouchTarget: CGFloat {
    idiom == .phone ? EntryLineMetrics.phoneTouchTarget : line.send
  }

  /// The room inside the capsule: the design's, its edge counted in the height.
  private var capsuleInsets: EdgeInsets {
    let phoneInset = text.isEmpty ? line.leading : EntryLineMetrics.phoneTypingInset
    return EdgeInsets(
      top: line.vertical, leading: idiom == .phone ? phoneInset : line.leading,
      bottom: line.vertical,
      trailing: idiom == .phone && !text.isEmpty
        ? EntryLineMetrics.phoneTypingInset : line.trailing)
  }

  /// The send symbol: 24 on the Mac, 18 in the tablet's 32 and 28 in the phone's 28 circle.
  private var sendGlyph: CGFloat {
    switch idiom {
    case .mac: line.send
    case .pad: 18
    case .phone: line.send
    }
  }

  /// A quiet symbol of the line — the question mode, the panel —, as large as the design's.
  private func lineSymbol(_ name: String) -> some View {
    Image(systemName: name)
      .appFont(AppFont.system(size: line.icon - 2, weight: .medium))
      .frame(width: line.icon + 2, height: line.icon + 2)
      .frame(
        width: idiom == .phone ? EntryLineMetrics.phoneTouchTarget : line.icon + 2,
        height: idiom == .phone ? EntryLineMetrics.phoneTouchTarget : line.icon + 2
      )
      .contentShape(Rectangle())
  }

  /// The form at the side of the window (`EntryStyle.form`): every field of the panel, always
  /// open, with a button of its own to save and one to clear. No line, no chips, no suggestions.
  @ViewBuilder
  private var formBody: some View {
    if let editingTransfer {
      TransferEditorColumn(entry: editingTransfer, close: stopEditing)
        .id(ObjectIdentifier(editingTransfer))
    } else if let editing {
      EntryFormEditor(editor: editing, close: stopEditing)
        // Another operation selected: a form of its own, not the last one's fields.
        .id(ObjectIdentifier(editing))
    } else if let model {
      EntryFormColumn(
        model: model, focusedInside: $formFocused, save: save, clear: clearTheForm,
        quickLine: { focus in AnyView(quickEntry(model, focus: focus)) },
        kindChosen: $kindChosen
      ) {
        caption
      }
    } else {
      Spacer()
    }
  }

  /// The line of quick entry of the form (`QuickEntryFlow`): it fills the fields below as it is
  /// typed, and the first Return only shows what will be written.
  @ViewBuilder
  private func quickEntry(
    _ model: EntryDraftModel, focus: FocusState<PanelFocus?>.Binding
  ) -> some View {
    VStack(alignment: .leading, spacing: 8) {
      HStack(spacing: 8) {
        TextField(
          text: $text,
          prompt: Text(verbatim: environment.language("entry.quick.prompt", table: "Entry"))
        ) {
          Text(verbatim: environment.language("entry.quick", table: "Entry"))
        }
        .textFieldStyle(.roundedBorder)
        .focused(focus, equals: .quick)
        .onSubmit { submitQuick() }
        // Return here is the quick line's alone: the panel around it saves on Return of its own
        // fields, and the first Return of this line writes nothing.
        .submitScope()
        .onExitCommand {
          quick.dismiss()
          text = ""
        }
        .onChange(of: text) { _, _ in quick.dismiss() }
        .accessibilityIdentifier("entry.quick")
        .guideTarget("entry.quick")
        dictationButton
      }
      dictationHint
      AppleInputHintPreview(model: model, environment: environment) {
        quick.dismiss()
        model.focusRequest = .first
      }
      if quick.confirming {
        VStack(alignment: .leading, spacing: 8) {
          Text(verbatim: environment.language("entry.quick.willWrite", table: "Entry"))
            .appFont(.caption)
            .secondaryInk()
          Text(verbatim: QuickEntrySummary.text(of: model, environment: environment))
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityIdentifier("entry.quick.summary")
          HStack {
            Button(environment.language("entry.quick.change", table: "Entry")) {
              quick.dismiss()
              keepsHintsWhenClearingLine = true
              text = ""
              model.focusRequest = .first
            }
            .accessibilityIdentifier("entry.quick.change")
            Spacer()
            Button(environment.language("entry.quick.write", table: "Entry")) { submitQuick() }
              .buttonStyle(.borderedProminent)
              .accessibilityIdentifier("entry.quick.write")
          }
        }
        .padding(10)
        .background(surfaces.background, in: RoundedRectangle(cornerRadius: 12))
      } else {
        quickSuggestions
      }
    }
  }

  /// The templates and the latest operations like the line: a click puts their line in the field.
  @ViewBuilder
  private var quickSuggestions: some View {
    let similar =
      environment.entryHistoryHintsShown
      ? QuickEntrySuggestions.lines(
        typed: text, entries: compute.snapshot?.dataset.entries ?? [], money: environment.money)
      : []
    let chips = environment.entryChipsShown ? Array(templates.templates.prefix(4)) : []
    if !similar.isEmpty || !chips.isEmpty {
      FlowRow(spacing: 6, lineSpacing: 6) {
        ForEach(similar, id: \.self) { line in
          Button(line) {
            text = line
            model?.focusRequest = .control(.quick)
          }
        }
        ForEach(chips, id: \.id) { template in
          Button(template.text) {
            text = templateLine(for: template)
            templates.use(template)
            model?.focusRequest = .control(.quick)
          }
        }
      }
      .buttonStyle(.bordered)
      .controlSize(.small)
    }
  }

  /// Return in the quick line, or «Записать»: the card first, the save on the second.
  private func submitQuick() {
    dictation.stop()
    let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
    let reading = interpreter.read(trimmed, today: environment.today, kind: model?.draft.kind)
    let parsed = reading.parsed
    let readable =
      !trimmed.isEmpty && parsed.dateProblem == nil && reading.timeProblem == nil
      && parsed.amount != nil
    switch quick.submit(lineIsReadable: readable) {
    case .refuse:
      if let problem = parsed.dateProblem {
        message = .date(problem)
      } else if let problem = reading.timeProblem {
        message = .time(problem)
      } else if !trimmed.isEmpty {
        message = .error(parsed.missingAmountErrorKey)
      }
    case .confirm:
      message = nil
      // What the line says stands in the fields below: the kind counts as chosen.
      kindChosen = true
      // A transfer the line names stands in the fields of a transfer, written by «Записать».
      if let named = parsed.transfer, let model, model.transfer == nil {
        let amount = parsed.amount.flatMap { try? AmountE4(decimal: $0) } ?? model.draft.amount
        model.apply(reading, amount: amount, today: environment.today, text: trimmed)
        model.transfer = TransferEntry(
          form: TransferForm(
            fromTheLine: named, draft: model.draft, accounts: model.paymentMethods,
            calendar: environment.calendar), fromTheLine: true)
      }
      readTheLineIntoThePanel()
    case .save:
      save()
    }
  }

  /// Money back of a person who owes nothing is income; of one who owes on a debt, that debt's
  /// repayment. The line saves it that way at once, as the confirmation held it: a repayment of
  /// a debt kept in another currency comes already in the debt's currency, at the rate the
  /// confirmation showed, with the money as the account received it — and like every repayment
  /// it closes the debt once covered, the rest income in «Доплаты» (`EntrySave`). Only money the
  /// confirmation could not convert — an account that holds the debt's currency — opens the
  /// payment form of the debt instead, on the account the money came to.
  private func recordMoneyBack(
    _ route: EntryDraftModel.MoneyBackInstead, from sheet: TransactionDraft
  ) {
    if let saved = clarifiedReturn {
      clarifyReturn(saved, route: route, from: sheet)
      return
    }
    guard let model else { return }
    if case .debtRepayment(let debtId) = route,
      let form = MoneyBackConfirmation.repaymentForm(
        of: debtId, money: Money(amount: sheet.amount, currency: sheet.currency),
        account: sheet.paymentMethodId,
        among: (try? environment.references?.debts()) ?? model.debts)
    {
      pendingRepayment = form
      return
    }
    model.recordMoneyBackInstead(
      route, from: sheet,
      fromNote: { environment.language.format("moneyBack.fromNote", table: "Entry", $0) },
      today: environment.today)
    // The owner has just confirmed a form: nothing more is asked about the category.
    Task { @MainActor in commit(model, askingForGaps: false) }
  }

  /// A sender chosen after saving edits the saved row, never writes a second receipt.
  /// With no outstanding parts it still remains money back, not earned income (0081).
  private func clarifyReturn(
    _ saved: TransactionEntry, route: EntryDraftModel.MoneyBackInstead,
    from sheet: TransactionDraft
  ) {
    guard sheet.parts.first?.forPersonId != nil else {
      message = .error("moneyBack.choosePerson")
      return
    }
    var draft = sheet
    draft.kind = .reimbursement
    if case .debtRepayment(let id) = route {
      guard let debt = (try? environment.references?.debts())?.first(where: { $0.id == id }),
        debt.currency == draft.currency
      else {
        message = .error("entry.error.debtCurrency")
        return
      }
      draft.debtId = id
    }
    do {
      var updated = try draft.materialize(
        id: saved.id, rublesConverter: environment.rublesConverter(for: draft))
      updated.transaction.createdAt = saved.transaction.createdAt
      if let part = saved.parts.first { updated.parts[0].id = part.id }
      guard store.saveEdit(updated, calendar: environment.calendar) == .saved else {
        message = .error("entry.error.notSaved")
        return
      }
    } catch {
      message = .error(EntryCommit.errorKey(of: error))
    }
  }

  /// Hangs a view over the top edge of whatever it is put on, one `spacing` clear of it, and
  /// takes none of its height. The alignment guide is what does it: an overlay aligned `.top`
  /// puts its own top guide on the content's top edge, so a top guide redefined to be the
  /// overlay's own bottom edge leaves the overlay standing above.
  private func standing(above view: some View, width: CGFloat? = nil) -> some View {
    let barWidth = EntryBarMetrics.columnWidth(
      windowWidth: windowWidth, detailWidth: detailWidth, idiom: idiom)
    let horizontalOffset = width.map { idiom == .phone ? (barWidth - $0) / 2 : 0 } ?? 0
    return
      view
      .frame(width: width, alignment: .leading)
      .frame(maxWidth: width == nil ? .infinity : nil, alignment: .leading)
      .offset(x: horizontalOffset)
      // The overlay is proposed the height of what it hangs over; the panel is far taller and
      // must take the height it asks for instead of being squeezed into that proposal.
      .fixedSize(horizontal: false, vertical: true)
      .alignmentGuide(.top) { $0[.bottom] + EntryBarMetrics.spacing }
  }

  /// The ↓ panel: the same fields the edit sheet shows, on glass of its own above the capsule.
  private func detailsPanel(_ model: EntryDraftModel) -> some View {
    GlassPanel(
      padding: idiom == .phone ? PhoneEntryPanelMetrics.padding : EntryPanelMetrics.padding,
      cornerRadius: idiom == .phone ? PhoneEntryPanelMetrics.radius : EntryPanelMetrics.radius,
      // Opaque on every device, as the design draws it: the fields on it must stay readable.
      fill: surfaces.card
    ) {
      VStack(alignment: .leading, spacing: 4) {
        ScrollView {
          // Return in a field of the panel saves, as Return in the line does. The close button
          // stands at the end of the row of the kinds, as the design draws it: it belongs to the
          // floating panel, not to `DetailsPanel`, whose edit sheet has buttons of its own.
          DetailsPanel(
            model: model, phoneSheet: idiom == .phone, newRecordSheet: idiom == .phone,
            submit: save, offersTransfer: true,
            headerTrailing: AnyView(panelCloseCluster), showsSave: true
          )
          .padding(.trailing, idiom == .phone ? 0 : 4)
        }
        .frame(maxHeight: panelHeight)
        .accessibilityIdentifier("entry.details.scroll")
      }
      // Esc while a control inside the panel has focus. Esc on the line itself is
      // handled by the line, so neither reaches the list behind.
      .onExitCommand(perform: closeDetails)
    }
    .accessibilityElement(children: .contain)
    .accessibilityIdentifier("entry.details.panel")
    .glassEffectID("details", in: glass)
  }

  /// The tallest the panel's fields stand before they scroll: the design's, and on a phone never
  /// more than the room between the line and the top of the screen. Over the keyboard that room
  /// is some 400 pt, and the 620 of the design hung the panel's top, its kinds and its close
  /// button, past the top of the screen.
  private var panelHeight: CGFloat {
    guard idiom == .phone, lineTop.isFinite, lineTop > 0 else {
      return EntryBarMetrics.panelMaxHeight
    }
    return EntryPanelRoom.height(lineTop: lineTop, screenTop: screenTop)
  }

  /// The caption under the line stands in from the capsule's rounded ends; the form has its own
  /// margin.
  private var captionInset: CGFloat { style == .form ? 0 : 14 }

  /// The caption, and under it — in the small hours, with the record still dated today — the
  /// offer «Записать за вчера?» with the button that sets the day.
  @ViewBuilder
  private var caption: some View {
    VStack(alignment: .leading, spacing: 2) {
      captionLines
      // Before the first keystroke there is no draft yet: it will be dated now, so the offer
      // stands as soon as the clock is in the small hours.
      if model.map({ $0.offersYesterday(now: environment.now()) })
        ?? AfterMidnight.isSmallHours(environment.now(), calendar: environment.calendar)
      {
        HStack(spacing: 8) {
          Label {
            Text(verbatim: environment.language("entry.yesterday.offer", table: "Entry"))
          } icon: {
            Image(systemName: "moon.stars")
          }
          .secondaryInk()
          Button(environment.language("entry.yesterday.action", table: "Entry")) {
            prepareModel()
            model?.useYesterday(now: environment.now(), today: environment.today)
          }
          .buttonStyle(.link)
          .accessibilityIdentifier("entry.yesterday.action")
        }
        .appFont(.caption)
        .padding(.horizontal, captionInset)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("entry.yesterday")
      }
    }
  }

  @ViewBuilder
  private var captionLines: some View {
    if let message, message.isError {
      Text(verbatim: message.text(environment))
        .appFont(.caption)
        .foregroundStyle(surfaces.negative)
        .padding(.horizontal, captionInset)
        .accessibilityIdentifier("entry.caption")
    } else if let message {
      // A question, not an error: a symbol and words, in the secondary colour — and what it
      // offers to do, a button beside it.
      HStack(spacing: 8) {
        Label {
          Text(verbatim: message.text(environment))
        } icon: {
          Image(systemName: message.symbol)
        }
        .secondaryInk()
        .accessibilityIdentifier("entry.caption")
        if let action = message.actionKey {
          Button(environment.language(action, table: "Entry")) { act(on: message) }
            .buttonStyle(.link)
            .accessibilityIdentifier("entry.caption.action")
        }
      }
      .appFont(.caption)
      .padding(.horizontal, captionInset)
    } else if preview != nil || ruleHint != nil || termsHint != nil {
      VStack(alignment: .leading, spacing: 2) {
        // «Гарантия до 29 октября 2028»: the span the line names, counted to a day before Enter.
        if let termsHint {
          Label(termsHint, systemImage: "checkmark.shield")
            .appFont(.caption)
            .secondaryInk()
            .accessibilityIdentifier("entry.terms.hint")
        }
        if let preview {
          // "Результат виден сразу": the amount a formula comes to, before Enter.
          Text(verbatim: preview)
            .appFont(.caption.monospacedDigit())
            .secondaryInk()
        }
        // «По правилу «Пятёрочка»: Продукты · #еда»: nothing happens silently.
        if let ruleHint {
          Label(ruleHint, systemImage: "line.3.horizontal.decrease.circle")
            .appFont(.caption)
            .secondaryInk()
            .accessibilityIdentifier("entry.rule.hint")
        }
      }
      .padding(.horizontal, captionInset)
    }
  }

  /// The tags the entry carries — typed in the line or the panel, or named by a rule — go on
  /// the parts of the operation just written, as one step of ⌘Z of their own.
  private func attachTags(to entry: TransactionEntry, model: EntryDraftModel) {
    let state = model.ruleState
    let ruleTags = state.ruleTags.map(\.value)
    guard !state.typedTags.isEmpty || !ruleTags.isEmpty else { return }
    store.tag(
      parts: entry.parts.map(\.id), names: state.typedTags, ruleTagIds: ruleTags)
  }

  /// What the rules say about the line as typed, and the tags in it, for under the line.
  private func refreshRuleHint() {
    let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !trimmed.isEmpty, let dataset = compute.snapshot?.dataset else {
      ruleHint = nil
      return
    }
    let tagged = TagText.extract(from: trimmed)
    let wording = RuleWording(environment: environment, names: RuleNames(dataset: dataset))
    var verdict = RuleVerdict()
    if showsDetails, let model, model.transfer == nil {
      // The open panel has read the line already: its verdict is the one that will be saved.
      verdict = model.ruleState.verdict
    } else if !dataset.rules.isEmpty, model?.editsSavedOperation != true {
      let reading = interpreter.read(trimmed, today: environment.today, kind: model?.draft.kind)
      guard reading.parsed.dateProblem == nil, reading.timeProblem == nil else {
        ruleHint = EntryLineRules.tagsCaption(tagged.tags)
        return
      }
      let tree = CategoryTree(dataset.categories)
      let subject = EntryLineRules.subject(
        reading: reading, noteWords: "",
        places: Dictionary(
          dataset.places.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first }),
        fallback: model?.draft, tree: tree, calendar: environment.calendar, now: Date())
      verdict = RuleEngine.evaluate(subject, rules: dataset.rules, tree: tree)
    }
    let sentence = EntryLineRules.hint(verdict, rules: dataset.rules, wording: wording)
    let parts = [EntryLineRules.tagsCaption(tagged.tags), sentence].compactMap { $0 }
    ruleHint = parts.isEmpty ? nil : parts.joined(separator: "  ·  ")
  }

  /// The button of a notice under the line: the sheet it offers.
  private func act(on notice: EntryLineMessage) {
    switch notice {
    case .allocate(let incomeId, _):
      allocation = AllocationRequest(incomeId: incomeId)
      AppLog.info("entry.allocateOpened", .ui, "the allocation of an income was opened")
    case .offerSelfEmployment:
      settingUpSelfEmployment = true
    default:
      return
    }
    message = nil
  }

  /// «Esc» and the close button at the end of the row of the kinds.
  private var panelCloseCluster: some View {
    HStack(spacing: 8) {
      // A key to press: a phone has none.
      if idiom != .phone {
        Text(verbatim: "Esc")
          .appFont(EntryType.label)
          .secondaryInk()
          .accessibilityHidden(true)
      }
      closeButton
    }
  }

  /// A plain button: the panel is glass already, and glass is never put on glass.
  private var closeButton: some View {
    Button(action: closeDetails) {
      if idiom == .phone {
        Image(systemName: "xmark")
          .appFont(AppFont.system(size: 12, weight: .medium))
          .foregroundStyle(theme.contentSecondary)
          .frame(width: 32, height: 32)
          .background(theme.surfaceSegmented, in: Circle())
          .frame(
            width: PhoneEntryPanelMetrics.touchTarget,
            height: PhoneEntryPanelMetrics.touchTarget
          )
          .contentShape(Rectangle())
      } else {
        Image(systemName: "xmark")
      }
    }
    .buttonStyle(.borderless)
    .help(environment.language("action.close"))
    .accessibilityLabel(Text(verbatim: environment.language("action.close")))
    .accessibilityIdentifier("entry.details.close")
  }

  private func toggleDetails() {
    if showsDetails {
      closeDetails()
    } else {
      prepareModel()
      withAnimation(.snappy) { showsDetails = true }
    }
  }

  /// «+» in the toolbar and ⌘N: a new operation.
  ///
  /// Asking for the focus was all this used to do, and the line holds that focus already —
  /// the bar takes it the moment it appears, and a click on a toolbar button does not take
  /// it away. A `@FocusState` set to the value it already holds changes nothing, so «+» drew
  /// nothing at all and the owner reported a dead button (21.09). A new operation therefore
  /// opens the ↓ panel — the same whole form ↓ opens — which is something to see.
  ///
  /// Opened, never toggled: ⌘N twice in a row must not close the form it just opened.
  ///
  /// The focus is asked for twice, the way ⌘F asks for the search field
  /// (`OperationsScreen.takeSearchFocus`): a click on a toolbar can move the first
  /// responder on its way in, after the action has already run.
  private func startNewOperation() {
    dictation.stop()
    message = nil
    prepareModel()
    // The form is always open: a new operation puts the keyboard on its first field.
    if style == .form {
      // An operation being edited in the form gives way to the new one.
      if editing != nil || editingTransfer != nil { stopEditing() }
      // The quick line over the fields, asked through the panel's own focus.
      model?.focusRequest = .control(.quick)
      return
    }
    if !showsDetails { withAnimation(.snappy) { showsDetails = true } }
    focused = true
    Task { @MainActor in
      try? await Task.sleep(for: .milliseconds(150))
      focused = true
    }
  }

  /// Tab and Shift-Tab of the line: into the panel. Tab opens a closed panel on its first field;
  /// Shift-Tab with the panel closed is not ours.
  private func tab(_ key: KeyPress) -> KeyPress.Result {
    let backwards = key.key == PanelTabOrder.backTab || key.modifiers.contains(.shift)
    if !showsDetails {
      guard !backwards else { return .ignored }
      prepareModel()
      withAnimation(.snappy) { showsDetails = true }
    }
    guard let model else { return .ignored }
    model.focusRequest = backwards ? .last : .first
    return .handled
  }

  private func press(_ key: DetailsPanelKey) -> KeyPress.Result {
    // Esc on the phone's line, the panel closed: the line goes away with its keyboard.
    if key == .escape, let phone, !showsDetails {
      phone.gate.send(.escaped)
      return .handled
    }
    // While Enter's stop for a category stands, ↓ and ↑ choose in the menu it asked for: the
    // panel is open already, and without «Навигация с клавиатуры» the focus never reaches a menu.
    if showsDetails, key != .escape, let model,
      model.stepTheAskedMenu(by: key == .down ? 1 : -1, today: environment.today)
    {
      return .handled
    }
    // ↓ is the list's: it walks the operations from the newest and leaves the panel as it is.
    if key == .down {
      NotificationCenter.default.post(name: .walkOperationsList, object: nil)
      return .handled
    }
    let outcome = key.outcome(showing: showsDetails)
    guard outcome.handled else { return .ignored }
    if !outcome.showing { closeDetails() }
    return .handled
  }

  /// Closing only hides the panel: the draft stays for the next ↓, and typing goes on in
  /// the line.
  private func closeDetails() {
    // The form has no line to go back to, and nothing to close.
    guard style == .line else { return }
    withAnimation(.snappy) { showsDetails = false }
    focused = true
  }

  /// The panel is closed over a draft whose choices the next line will keep (Esc keeps the
  /// draft): the ↓ button shows a dot.
  private var carriesChoices: Bool {
    !showsDetails && (model?.carriesChoices ?? false)
  }

  /// The days the warranty and the return term of the line come to («гарантия 2г», «возврат
  /// 14д»), counted from the day the line names or today; `nil` for a line without them.
  private var termsHint: String? {
    let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !trimmed.isEmpty else { return nil }
    let reading = interpreter.read(trimmed, today: environment.today, kind: model?.draft.kind)
    let discount = reading.discount.flatMap { try? AmountE4(decimal: $0) }.flatMap {
      $0.raw > 0 ? $0 : nil
    }
    guard reading.warranty != nil || reading.returnTerm != nil || discount != nil,
      reading.parsed.kind == .expense
    else { return nil }
    let day = reading.parsed.date ?? environment.today
    let terms = WarrantyText.hint(
      warranty: reading.warranty.map { WarrantyTerms.end(of: $0, from: day) },
      returnUntil: reading.returnTerm.map { WarrantyTerms.end(of: $0, from: day) }, environment)
    let off = discount.map {
      PurchaseHookText.f(
        "purchase.discount.hint", environment,
        environment.money.exact(
          $0, currency: EntryPreview.currency(of: reading.parsed, model: model, in: environment)))
    }
    return [terms, off].compactMap { $0 }.joined(separator: " · ")
  }

  /// What the line currently comes to, shown above the capsule while it is being typed.
  /// Only a formula is worth showing, a number not written the way the app writes numbers —
  /// «1500,5 = 1,500.50 ₽», «0,500 = 0.50 ₽» — and a point that may be taken for thousands,
  /// «1.500 = 1.50 ₽». A plain «250» or «1,500» already reads as itself.
  private var preview: String? {
    let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !trimmed.isEmpty else { return nil }
    let parsed = interpreter.interpret(trimmed, today: environment.today)
    if let transfer = parsed.transfer { return transferPreview(transfer, parsed) }
    // An amount in another currency: grey «≈ 1,240 ₽» at the last rate, before Enter.
    if parsed.amountToPreview == nil, let amount = parsed.amount, let currency = parsed.currency,
      let value = try? AmountE4(decimal: amount),
      let approximate = ApproximateText.of(
        amount: value, currency: currency, environment: environment, compute: compute)
    {
      return environment.money.exact(value, currency: currency) + " " + approximate
    }
    guard let expression = parsed.amountToPreview, let amount = parsed.amount,
      let value = try? AmountE4(decimal: amount)
    else { return nil }
    let currency = EntryPreview.currency(of: parsed, model: model, in: environment)
    return "\(expression) = \(environment.money.exact(value, currency: currency))"
  }

  /// «Перевод: Сбер → Т-Банк, 5,000 ₽» — a side no account answers to is «?».
  private func transferPreview(_ transfer: TransferReading, _ parsed: ParsedInput) -> String {
    Self.transferPreview(
      transfer, amount: parsed.amount.flatMap { try? AmountE4(decimal: $0) },
      currency: EntryPreview.currency(of: parsed, model: model, in: environment),
      accounts: model?.paymentMethods ?? [], environment: environment)
  }

  /// The words over the line for a transfer it names, from the accounts and the amount read.
  static func transferPreview(
    _ transfer: TransferReading, amount: AmountE4?, currency: CurrencyCode,
    accounts: [PaymentMethod], environment: AppEnvironment
  ) -> String {
    func name(_ id: UUID?) -> String {
      accounts.first { $0.id == id }?.name ?? "?"
    }
    var text =
      environment.language("entry.transfer.preview", table: "Entry") + " "
      + "\(name(transfer.fromAccountId)) → \(name(transfer.toAccountId))"
    if let amount {
      text += ", " + environment.money.exact(amount, currency: currency)
    }
    return text
  }

  /// The line read into the open panel at every change of it: the amount, the currency, the
  /// date, the place and the words show there, and the chips under «Категория» follow them —
  /// before Enter, which reads the line again and saves. What the owner chose in the panel
  /// itself stays over the line (`EntryDraftModel.apply`). A line that cannot be read yet — an
  /// unfinished formula, a day the calendar does not have — leaves the panel as it is: Enter says
  /// what is wrong with it.
  private func readTheLineIntoThePanel() {
    guard let model,
      showsDetails || (environment.entryAppleHintsEnabled && inputHints.isAvailable(for: text))
    else { return }
    let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !trimmed.isEmpty else { return }
    let reading = interpreter.read(trimmed, today: environment.today, kind: model.draft.kind)
    let parsed = reading.parsed
    guard parsed.dateProblem == nil, reading.timeProblem == nil else { return }
    // The panel holds a transfer: the line fills its fields.
    if let transfer = model.transfer {
      take(reading, into: transfer, model: model)
      return
    }
    var amount = model.draft.amount
    if let typed = parsed.amount {
      guard let read = try? AmountE4(decimal: typed) else { return }
      amount = read
    }
    // The quick line of the form reads as the entry line does: history and the category model
    // file what it says, while the fields typed by hand in the form stay the owner's alone.
    let assisted = model.assisted
    if style == .form { model.assisted = true }
    defer { model.assisted = assisted }
    model.retractRules()
    model.apply(
      reading, amount: amount, today: environment.today, text: trimmed, whileTyping: true)
    model.applyRules(
      compute.snapshot?.dataset.rules ?? [], lineTags: TagText.extract(from: trimmed).tags,
      calendar: environment.calendar)
  }

  private func scheduleInputHints() {
    guard !questions.isActive, editing == nil, editingTransfer == nil,
      let model, !model.editsSavedOperation
    else { return }
    let line = text.trimmingCharacters(in: .whitespacesAndNewlines)
    let parsed = interpreter.interpret(line, today: environment.today, kind: model.draft.kind)
    let vocabulary = InputHintVocabulary(
      parser: environment.vocabulary,
      categories: model.categories.filter { $0.kind == model.draft.kind.categoryKind }
        .map { .init(id: $0.id, name: $0.name) })
    let requested = model.draft
    inputHints.schedule(
      line: line, parsed: parsed, vocabulary: vocabulary,
      enabled: environment.entryAppleHintsEnabled
    ) { merge in
      guard environment.entryAppleHintsEnabled, !questions.isActive,
        text.trimmingCharacters(in: .whitespacesAndNewlines) == line,
        self.model === model
      else { return }
      let current = InputHintVocabulary(
        parser: environment.vocabulary,
        categories: model.categories.filter { $0.kind == model.draft.kind.categoryKind }
          .map { .init(id: $0.id, name: $0.name) })
      let hints = InputHints(
        accountId: merge.parsed.paymentMethodId, paymentMethodId: merge.parsed.cardId,
        categoryId: merge.parsed.categoryId,
        merchant: vocabulary.parser.places.first { $0.id == merge.parsed.placeId }?.name,
        forWhomPersonId: merge.parsed.personId)
      model.applyAppleHints(
        InputHintMerge(parsed, line: line, hints: hints, vocabulary: current),
        requestedDraft: requested)
    }
  }

  private func prepareModel() {
    guard model == nil else { return }
    let model = EntryDraftModel(environment: environment)
    model.assisted = style.assists
    model.reload()
    self.model = model
  }

  private func save() {
    dictation.stop()
    // Return may reach the save twice — the field's own action and the default button — and a
    // held Return repeats: one keystroke is one save.
    #if os(macOS)
      let event = NSApp.currentEvent
      let isRepeat = event?.type == .keyDown && event?.isARepeat == true
    #else
      let isRepeat = false
    #endif
    guard returnGate.admits(now: ProcessInfo.processInfo.systemUptime, isRepeat: isRepeat) else {
      return
    }
    // In the question mode Enter asks and never writes, whatever the line says.
    if QuestionLineGuard.action(for: questions.mode) == .askQuestion {
      askTheQuestion()
      return
    }
    saveTheLine()
  }

  /// The line is a question: it is answered from the data and stays in the line.
  private func askTheQuestion() {
    questions.ask(text, compute: compute)
  }

  /// The button of the question mode. Switched on, the ↓ panel closes and the next Enter asks.
  private func toggleQuestionMode() {
    inputHints.cancel()
    model?.clearAppleHints(retract: true)
    questions.toggle()
    if questions.isActive {
      withAnimation(.snappy) { showsDetails = false }
      message = nil
    }
    focused = true
  }

  /// In the entry mode, a line that reads like a question offers the question mode. It only
  /// asks: the line is never taken for a question by its words.
  @ViewBuilder
  private var questionNudge: some View {
    if !showsDetails,
      QuestionLineGuard.offersQuestionMode(text: text, mode: questions.mode)
    {
      Button {
        toggleQuestionMode()
      } label: {
        Label {
          Text(verbatim: QuestionsText.t("questions.nudge", environment))
        } icon: {
          Image(systemName: "questionmark.bubble")
        }
      }
      .buttonStyle(.link)
      .appFont(.caption)
      .padding(.horizontal, captionInset)
      .accessibilityIdentifier("entry.question.nudge")
    }
  }

  /// The save of the line, past the gate of the keystroke: Return, a click, and the next part of
  /// a line with «;», which is no keystroke at all.
  private func saveTheLine() {
    inputHints.cancel()
    var trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
    prepareModel()
    guard let model else { return }

    // A correction («ой, 350»), «повторить вчера», a line of several operations («кофе 250;
    // метро 62») or a bill with a tip is answered by quick entry before the line is read.
    if !trimmed.isEmpty, model.transfer == nil {
      switch fast.intercept(trimmed, environment: environment, compute: compute) {
      case .handled:
        return
      case .proceed(let line, let replacesText):
        trimmed = line
        if replacesText { text = line }
      }
    }

    // A transfer left behind the closed panel of the line — Esc, a question not answered — goes:
    // the line is read afresh, «кофе 300» as an expense, «перевод …» as a transfer of its own.
    if model.transfer != nil, style == .line, !showsDetails {
      model.transfer = nil
    }
    // The panel holds a transfer: Return saves it, as it saves an operation.
    if let transfer = model.transfer {
      saveTheTransfer(transfer, line: trimmed, model: model)
      return
    }

    // An empty line with the panel open saves whatever the panel holds, or says why not.
    if trimmed.isEmpty {
      guard showsDetails else { return }
      if let refusal = model.saveRefusalKey {
        message = .error(refusal)
        return
      }
      commit(model)
      return
    }

    let reading = interpreter.read(trimmed, today: environment.today, kind: model.draft.kind)
    let parsed = reading.parsed
    // A day the calendar does not have, or a time no clock shows, is what was typed wrong: said
    // before anything else.
    if let problem = parsed.dateProblem {
      message = .date(problem)
      return
    }
    if let problem = reading.timeProblem {
      message = .time(problem)
      return
    }
    // A line of words alone, with the panel open over an amount, saves that amount: Return saves
    // what the panel shows. A number in the line that does not read is refused all the same.
    let takesThePanelAmount =
      parsed.amount == nil && parsed.amountProblem == nil && showsDetails
      && model.draft.amount.raw > 0
    guard parsed.amount != nil || takesThePanelAmount else {
      message = .error(parsed.missingAmountErrorKey)
      return
    }

    do {
      let amount = try parsed.amount.map { try AmountE4(decimal: $0) } ?? model.draft.amount
      model.retractRules()
      fast.collapseTip(on: model)
      model.apply(reading, amount: amount, today: environment.today, text: trimmed)
      model.applyRules(
        compute.snapshot?.dataset.rules ?? [], lineTags: TagText.extract(from: trimmed).tags,
        calendar: environment.calendar)
      fast.applyTip(to: model, environment: environment)
      // «перевод 5000 сбер т-банк» is a transfer, not an operation: written at once when both
      // accounts are known in one currency, else left in the fields of a transfer to finish.
      if let transfer = parsed.transfer {
        startTransfer(fromTheLine: transfer, model: model)
        return
      }
      if let refusal = model.saveRefusalKey {
        message = .error(refusal)
        return
      }
      commit(model)
    } catch CoreError.divisionByZero {
      message = .error("entry.error.divisionByZero")
    } catch CoreError.amountOutOfRange {
      message = .error("entry.error.amountTooLarge")
    } catch {
      message = .error("entry.error.badExpression")
    }
  }

  private func templateLine(for template: Template) -> String {
    prepareModel()
    return Templates.line(
      for: template, categories: (model?.categories ?? []) + (model?.archivedCategories ?? []),
      in: environment, model: model)
  }

  /// Nothing the owner typed is thrown away unless the operation really reached the
  /// database: a failed write used to look exactly like a successful one — the line cleared
  /// itself, the panel closed, and there was no operation.
  ///
  /// `askingForGaps`: a line that did not say the category — or whose subcategory the model
  /// left open — stops once and opens the panel on that field (`gapToAsk`); false where the
  /// owner has just confirmed a form.
  private func commit(_ model: EntryDraftModel, askingForGaps: Bool = true) {
    inputHints.cancel()
    // A date nobody chose is now, not when the draft was made; first, so the
    // rate is the one of the day the operation lands on.
    model.takeTheMomentOfSaving()
    // Asked again on every way into the save — after the picker of purchases, after the
    // question about the count, after the confirmation of money back: what they changed may
    // stop it (a purchase whose account needs «Списано со счёта» typed). The panel opens on
    // a reason it shows.
    if let refusal = model.saveRefusalKey {
      message = .error(refusal)
      if model.shownRefusalKey != nil, !showsDetails {
        withAnimation(.snappy) { showsDetails = true }
      }
      return
    }
    // A refund first says which purchase it takes money back from — or that it has none.
    if model.needsRefundPurchase {
      message = nil
      refundRequest = RefundPickerRequest(savesAfterChoice: true)
      return
    }
    // The line did not say where the money goes: nothing is saved yet, the panel opens on the
    // field, marked, and the next Return saves the operation as it stands then.
    if askingForGaps, let gap = model.gapToAsk() {
      message = .gap(gap)
      model.focusRequest = .control(gap == .category ? .category : .subcategory)
      if !showsDetails { withAnimation(.snappy) { showsDetails = true } }
      kindChosen = true
      AppLog.info(
        "entry.gapAsked", .ui, "Enter asked for a field before saving",
        [LogPair("field", .token(gap.rawValue))])
      return
    }
    // Date and duplicate reviews follow the write so dismissing them never loses an operation.
    if askingForGaps,
      let question = EntrySaveQuestions.next(
        for: model, environment: environment, money: .init(compute.snapshot), now: Date(),
        includeRecordReviews: false)
    {
      switch question {
      case .ahead, .repeated: break
      case .pause(let pause):
        pauseQuestion = pause
        AppLog.info("entry.pauseAsked", .ui, "a pause before a big purchase was asked about")
      case .mileage(let mileage):
        mileageQuestion = mileage
        AppLog.info("entry.mileageAsked", .ui, "the mileage of a fill-up was asked about")
      }
      return
    }
    // Dated on the day of counts of its balances and saved after them: whether its money was
    // already counted is asked about each count of the day, oldest first, before anything is
    // written. An answer remembered for a count («Больше не спрашивать для этой сверки») is used
    // without a question.
    switch model.countAsk(
      savedAt: Date(), balances: compute.snapshot?.planning.accounts.balances ?? .empty,
      remembered: environment.rememberedCountAnswers())
    {
    case .none:
      break
    case .answered(let stamp):
      model.stampCount(stamp)
    case .ask(let questions):
      countQuestion = BeforeTheCountQuestion(
        count: questions.count, reconciliation: questions.reconciliation, questions: questions)
      return
    }
    // A payment of a loan above what its due asks: the bank shortens the term or lowers the
    // payment, or it pays the next dues ahead, and the line says which (`DebtPrepayment`). Asked once; the answer of the last
    // time comes first.
    if askingForGaps, model.prepayChoice == nil, let question = prepayQuestion(for: model) {
      prepayQuestion = question
      AppLog.info("entry.prepayAsked", .ui, "a payment above its due was asked about")
      return
    }
    // A thing bought in instalments, returned: the bank lowers the debt or pays to the card —
    // the sheet asks, and writes it.
    if let plan = model.instalmentPlanOfTheRefund {
      do {
        instalmentReturn = InstalmentReturnRequest(
          refund: try EntrySave.refundEntry(model, environment: environment), debt: plan)
        message = nil
      } catch {
        message = .error(EntryCommit.errorKey(of: error))
      }
      return
    }
    // Money back from a person closes parts, and which ones the confirmation shows: nothing
    // is written here. Its rate and what the account received are worked out there.
    if model.recordsThroughReimbursementSheet {
      message = nil
      // Laid as a save lays it, which also asks the bank for the rate of the day when the cache
      // has none yet: the confirmation works it out again once it came.
      var money = model.draftForSaving
      environment.applyRate(to: &money)
      moneyBack = MoneyBackPrefill(draft: money)
      return
    }
    let spendNotes = SpendNotes.of(model, money: .init(compute.snapshot))
    let reviewQuestion = EntrySaveQuestions.next(
      for: model, environment: environment, money: .init(compute.snapshot), now: Date())
    do {
      guard let written = try EntrySave.write(model, environment: environment, store: store)
      else {
        message = .error("entry.error.notSaved")
        return
      }
      CategoryLearning.saved(
        written.entry, choice: model.categoryChoice(), environment: environment)
      attachTags(to: written.entry, model: model)
      if written.openedCredit != nil || written.paidDebt != nil { model.reload() }
      // A debt opened by this purchase is a name the line should know next time.
      if written.openedCredit?.isNew == true { environment.refreshVocabulary() }
      templates.remember(model.draft, categories: model.categories + model.archivedCategories)
      let notice = EntryAfterSaving.notice(
        for: written.entry, saidSelfEmployed: model.lineSaysSelfEmployed,
        tree: model.categoryTree, selfEmployment: selfEmploymentSettings(),
        allocation: compute.snapshot?.dataset.allocationSettings ?? .standard,
        money: environment.money)
      if notice == .offerSelfEmployment { SelfEmploymentOfferSheet.markOffered(environment) }
      if !spendNotes.isEmpty {
        AppLog.info("entry.spendNoted", .ui, "spending past a limit or a minimum was noted")
      }
      let question = ReturnQuestion.afterSaving(
        written.entry, unclearReturn: model.lineHasUnclearReturn)
      let review = RecordedInputReview(
        entry: written.entry, draft: TransactionDraft(entry: written.entry),
        tree: model.categoryTree,
        name: model.planName)
      let awaitsReview = reviewQuestion?.kind == .ahead || reviewQuestion?.kind == .repeated
      finishSaving(
        model, then: spendNotes.isEmpty ? notice : .spendNotes(spendNotes),
        awaitsReview: awaitsReview)
      recordedReview = awaitsReview ? review : nil
      switch reviewQuestion {
      case .ahead(let ahead): aheadQuestion = ahead
      case .repeated(let repeated): repeatQuestion = repeated
      default: break
      }
      returnQuestion = question
    } catch {
      message = .error(EntryCommit.errorKey(of: error))
    }
  }

  /// The question of a payment above its due, when there is one to ask (`DebtPrepayment`).
  private func prepayQuestion(for model: EntryDraftModel) -> PrepayQuestion? {
    guard let debt = model.debtBeingPaid, debt.currency == model.draft.currency else { return nil }
    let snapshot = compute.snapshot
    let dues = snapshot?.planning.debts.iOwe.first { $0.debt.id == debt.id }?.dues
    let journal =
      (try? environment.references?.debtEntries(debtId: debt.id))
      ?? snapshot?.dataset.planning.debtEntries.filter { $0.debtId == debt.id } ?? []
    guard
      let asked = DebtPrepayment.question(
        debt: debt, amount: model.draft.amount,
        day: environment.calendar.day(of: model.draft.occurredAt), dues: dues, journal: journal)
    else { return nil }
    return PrepayQuestion(excess: asked.excess, currency: debt.currency, suggested: asked.choice)
  }

  /// Self-employment as the database has it now: whether it is on and whether it was offered.
  private func selfEmploymentSettings() -> SelfEmploymentSettings {
    var values: [String: String] = [:]
    for key in [SelfEmploymentSettings.enabledKey, SelfEmploymentSettings.offeredKey] {
      if let value = (try? environment.settings?.string(key)) ?? nil { values[key] = value }
    }
    return SelfEmploymentSettings(storedValues: values)
  }

  /// The operation went in — here, or in the reimbursement sheet: the line, the panel and the
  /// draft start over.
  private func finishSaving(
    _ model: EntryDraftModel, then notice: EntryLineMessage? = nil, awaitsReview: Bool = false
  ) {
    awaitsRecordedReview = awaitsReview
    // A date picker of the form that kept the keyboard gives it up before the draft starts over:
    // still editing, it would hand the last operation's moment back to the fresh draft as it
    // lets go.
    #if os(macOS)
      if style == .form, let window = NSApp.keyWindow, window.firstResponder is NSDatePicker {
        window.makeFirstResponder(nil)
      }
    #endif
    // A shop of a bank text written under a place of the owner's list is offered under that
    // place from now on — whether the text was pasted or came as a draft from the bank.
    let bankMerchant =
      fast.bank?.message.merchant
      ?? fast.drafts.finishing.flatMap { AutoEntryLearning.takeMerchant(ofDraft: $0) }
    if let finishing = fast.drafts.finishing { AutoEntryLearning.forgetFields(ofDraft: finishing) }
    AutoEntryLearning.written(
      merchant: bankMerchant, placeId: model.draft.placeId, environment: environment)
    // A text the general scan read, written by the owner's hand, offers a format of its shape.
    AutoEntryFormats.offerFormat(
      pasted: fast.bank?.message, draft: fast.drafts.finishing, written: model.draft)
    model.reset()
    // The draft this line was finished from is done; the next part of a «;» line is next.
    fast.drafts.lineWritten()
    fast.tip = nil
    if fast.bank?.reconcileAfter == true { fast.showsReconcile = true }
    fast.bank = nil
    // A rating just given by hand is history now (rule 2 of the qualities): the next
    // operation described the same way should find it.
    model.reload()
    text = ""
    message = notice
    // The form stays open over a fresh draft, with the defaults laid as they are when a panel
    // opens; the line's panel closes.
    if style == .form {
      model.prepareForPanel(today: environment.today)
      // The next operation starts from the kinds, the keyboard in the quick line.
      kindChosen = false
      quick.dismiss()
      model.focusRequest = .control(.quick)
      // A form opened over the content from the «+» of a narrow window folds back into it.
      if !awaitsReview {
        NotificationCenter.default.post(name: .entryFormSaved, object: nil)
      }
    } else {
      withAnimation(.snappy) { showsDetails = false }
    }
    // The field of the panel that had the focus — Return in it, or «Save» clicked while it
    // was being typed in — goes with the panel: without this the window kept no first
    // responder and the next line was typed into nothing. `closeDetails` does the same.
    // On the phone the written line goes away (but for the next part of a «;» line).
    focused = phone == nil || fast.hasNextPart
    if let phone, !fast.hasNextPart, !awaitsReview { phone.gate.send(.saved) }
    // The next part of a line with «;» goes on where this one ended, once the bar has settled
    // (a run-loop timer, which a window under test serves like the app does).
    if !awaitsReview, let next = fast.nextPart() {
      text = next
      Timer.scheduledTimer(withTimeInterval: 0.1, repeats: false) { _ in
        MainActor.assumeIsolated { saveTheLine() }
      }
    }
  }

  /// «Исправить» under «ой, 350»: the corrected operation is written, the line is cleared.
  private func applyTheCorrection() {
    if fast.applyCorrection(environment: environment, store: store) { text = "" }
    focused = true
  }

  /// The chips come in the order of the owner's habits: what he writes at this hour on this day
  /// of the week comes first, the pinned ones before all.
  private func arrangeTheChips() {
    templates.ordering = { [environment, compute] templates in
      guard let snapshot = compute.snapshot else { return templates }
      return HabitOrdering.ordered(
        templates, history: QuickSuggest.habits(of: snapshot.dataset.entries),
        now: environment.now(), calendar: environment.calendar)
    }
    templates.reload()
  }
}

extension Notification.Name {
  static let focusEntryLine = Notification.Name("io.github.EvgenyBaulin.ohmymoney.focusEntryLine")
  /// The form at the side wrote a new operation.
  static let entryFormSaved = Notification.Name("io.github.EvgenyBaulin.ohmymoney.entryFormSaved")
}

/// The write of the entry line, once nothing is left to ask: the rate of the day, what the
/// account was charged, the operation and everything it moves — a debt opened for it, the line of
/// a debt it pays, the income over a debt owed to me, the link to an expected income — in one
/// write, so one ⌘Z takes all of it back.
@MainActor
enum EntrySave {
  /// What went in.
  struct Written {
    var entry: TransactionEntry
    /// The debt a purchase on credit opened or joined.
    var openedCredit: (debt: Debt, isNew: Bool)?
    /// The debt the operation pays or grows.
    var paidDebt: Debt?
  }

  /// Writes the draft of `model`. `nil` when the database did not take the write; a throw
  /// when the draft cannot be written as it is (`EntryCommit.errorKey` words it).
  static func write(
    _ model: EntryDraftModel, environment: AppEnvironment, store: TransactionsStore
  ) throws -> Written? {
    // A refund of a purchase keeps the purchase's rate: `applyRate` leaves it alone.
    environment.applyRate(to: &model.draft)
    if let recording = model.otherPaidRecording {
      let entry = try recording.draft.materialize(
        rublesConverter: environment.rublesConverter(for: recording.draft))
      let change = try EntryCommit.change(
        entry: entry, openedCredit: recording.debt, paidDebt: nil, expectedIncomeId: nil,
        day: environment.calendar.day(of: entry.transaction.occurredAt),
        openingLine: recording.opening(for: entry, calendar: environment.calendar))
      guard let change, store.apply(change) else { return nil }
      return Written(entry: entry, openedCredit: (recording.debt, true))
    }
    // «Списано со счёта» follows the rate the save has just laid.
    model.refreshCharge()
    // The conversion is tried before anything is written, so a missing rate cannot leave
    // a debt behind that nothing bought. A refund of a purchase is in the purchase's rubles,
    // checked against what is left of it now.
    let convert =
      model.refundTarget == nil
      ? environment.rublesConverter(for: model.draft)
      : try model.refundRubles(index: model.refundIndexNow())
    _ = try convert(model.draft.amount)
    var credit = openCreditIfNeeded(model, environment: environment)
    // What the kind has no field for stays out of what is written.
    let entry = try model.draftForSaving.materialize(rublesConverter: convert)
    // «Рассрочка частями»: the plan is made from the purchase as written — the price and the
    // markup in its first line, the parts and their days in the debt (`InstalmentPlan.make`).
    var openingLine: DebtEntry?
    if let opened = credit, opened.isNew,
      let plan = model.instalmentPlan(
        for: entry, name: opened.debt.name, calendar: environment.calendar)
    {
      credit = (plan.debt, true)
      openingLine = plan.line
    }
    let paidDebt = model.debtPaid(by: entry)
    let repayment = repaymentSetting(of: paidDebt, by: entry, environment: environment)
    let saved: Bool
    if let change = try EntryCommit.change(
      entry: entry, openedCredit: credit?.debt, creditIsNew: credit?.isNew ?? false,
      paidDebt: paidDebt, expectedIncomeId: model.expectedIncomeId,
      day: environment.calendar.day(of: model.draft.occurredAt),
      paidDebtBalance: repayment?.balance, surplus: repayment?.surplus,
      closesTerm: model.closesDebtTerm, openingLine: openingLine)
    {
      // A payment of a loan that accrues interest writes the interest it pays as an operation of
      // its own in «Кредиты», in the same change; a payment of an instalment plan, its markup.
      var parted = DebtInterestPayment.parting(change, paying: paidDebt, environment: environment)
      // A payment above its due was answered: a shorter term, a smaller payment, or ahead.
      if let paidDebt {
        parted = DebtPrepayment.marking(parted, debt: paidDebt, choice: model.prepayChoice)
      }
      if openingLine != nil {
        AppLog.info(
          "debts.instalment.created", .db, "a purchase was bought in instalments",
          [LogPair("parts", .count(credit?.debt.parts ?? 0))])
      }
      saved = store.apply(parted)
    } else {
      saved = store.save(entry)
    }
    guard saved else { return nil }
    return Written(entry: entry, openedCredit: credit, paidDebt: paidDebt)
  }

  /// The refund the draft of `model` writes, as `write` would make it — the rate of the day,
  /// what the account received, the rubles of the purchase — without writing it: the sheet of a
  /// thing bought in instalments writes it, split as the owner says (`InstalmentReturnSheet`).
  static func refundEntry(
    _ model: EntryDraftModel, environment: AppEnvironment
  ) throws -> TransactionEntry {
    environment.applyRate(to: &model.draft)
    model.refreshCharge()
    let convert = try model.refundRubles(index: model.refundIndexNow())
    _ = try convert(model.draft.amount)
    return try model.draftForSaving.materialize(rublesConverter: convert)
  }

  /// Money given back on a debt owed to me follows the one rule of repayments
  /// (`DebtRules.repayment`), as the debt's own form and the money-back sheet do: the journal
  /// takes what is left of the debt as it is read now, the debt closes once it is covered, and
  /// what came back above it is income in «Доплаты» — without that category the save is refused.
  /// Only money back: an income that names such a debt is income already, all of it, and a
  /// surplus written beside it would count its money twice — it pays the debt as it always did.
  static func repaymentSetting(
    of debt: Debt?, by entry: TransactionEntry, environment: AppEnvironment
  ) -> (balance: AmountE4, surplus: EntryCommit.SurplusSetting)? {
    guard let debt, debt.direction == .owedToMe, entry.transaction.kind == .reimbursement,
      let references = environment.references,
      let journal = try? references.debtEntries(debtId: debt.id)
    else { return nil }
    let surcharges = (try? references.category(systemRole: .surcharges, kind: .income))?.id
    return (
      DebtRules.balance(entries: journal),
      EntryCommit.SurplusSetting(
        categoryId: surcharges,
        note: environment.language("reimbursement.surplus", table: "Entry"))
    )
  }

  /// "On credit" means the expense is recorded once, now, and the debt grows by the same
  /// amount; later payments only reduce the debt, so nothing is counted twice.
  ///
  /// Only a purchase has a plan to open with (`EntryDraftModel.offersCredit`). A plan left on
  /// an income or a refund is refused before this (`saveRefusalKey`), and is handed on all the
  /// same should it get here: `EntryCommit` refuses it with a reason rather than saving the
  /// operation without the debt the owner asked for, or with one nothing bought.
  private static func openCreditIfNeeded(
    _ model: EntryDraftModel, environment: AppEnvironment
  ) -> (debt: Debt, isNew: Bool)? {
    guard let plan = model.creditPlan else { return nil }

    if let chosen = plan.debtId, let existing = model.debts.first(where: { $0.id == chosen }) {
      model.draft.creditDebtId = existing.id
      return (existing, false)
    }

    // An instalment plan: the debt is made once the purchase is (`EntryDraftModel.instalmentPlan`),
    // under the id the purchase points at now.
    if plan.instalments {
      let debt = Debt(
        direction: .iOwe, type: .installment,
        name: model.draft.note ?? environment.language("entry.instalments.name", table: "Entry"),
        currency: model.draft.currency, paymentsAreExpenses: false, origin: .purchase,
        parts: plan.payments, termsReviewed: true)
      model.draft.creditDebtId = debt.id
      return (debt, true)
    }

    // A debt of its own for this purchase: its payments are not expenses, because the
    // expense is this very operation. It is written with the purchase, not before it.
    // The count of payments chosen is in the instalment: a debt is paid off in ⌈balance ÷
    // monthly payment⌉ months, and keeps no term of its own.
    let debt = Debt(
      direction: .iOwe,
      type: .installment,
      name: model.draft.note ?? environment.language("entry.onCredit", table: "Entry"),
      currency: model.draft.currency,
      monthlyPaymentE4: plan.monthlyAmount.isZero ? nil : plan.monthlyAmount,
      paymentsAreExpenses: false,
      origin: .purchase,
      // A debt made in 1.9 has nothing to be asked about later (`DebtReview`).
      termsReviewed: true)
    model.draft.creditDebtId = debt.id
    return (debt, true)
  }
}

/// What a key of the entry line does to the ↓ panel, apart from the view so a test reads it
/// without a window: ↓ is the list's — it walks the operations from the newest and leaves the
/// panel as it is —, ↑ and Esc close an open panel (the draft stays), and with the panel closed
/// ↑ and Esc are not ours and go on to whatever else wants them. The × of the panel and Esc
/// inside it close it the same way (`closeDetails`).
/// When the bar saves («Сохранение — Enter»): a line to read, or the ↓ panel open. «Save» is
/// active exactly then, and Return — in the line, or anywhere in the open panel — saves the
/// same way (`EntryBar.save`), with the save or with the reason there is none: a Return that
/// does nothing is what the owner reported.
enum EntrySaving {
  static func isOffered(line: String, showsDetails: Bool) -> Bool {
    showsDetails || !line.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
  }

  /// One keystroke, one save. AppKit may hand one Return both to a text field's action and to
  /// the default button, and a held Return repeats; a refused save must still be retried by the
  /// next Return, so a flag cannot do this.
  struct ReturnGate {
    /// Seconds within which a second request is the same keystroke handed over twice. A person
    /// presses Return again no sooner than a fifth of a second later.
    static let window: TimeInterval = 0.15
    private(set) var lastAdmitted: TimeInterval?

    /// `now`: `ProcessInfo.processInfo.systemUptime`; `isRepeat`: the key event is an
    /// auto-repeat of a held key (false for a click, or a save asked by code).
    mutating func admits(now: TimeInterval, isRepeat: Bool) -> Bool {
      guard !isRepeat else { return false }
      if let lastAdmitted, now - lastAdmitted < Self.window, now >= lastAdmitted { return false }
      lastAdmitted = now
      return true
    }
  }
}

enum DetailsPanelKey {
  case down, up, escape

  func outcome(showing: Bool) -> (showing: Bool, handled: Bool) {
    switch self {
    case .down: (showing, true)
    case .up, .escape: showing ? (false, true) : (false, false)
    }
  }
}

/// The preview above the entry line.
enum EntryPreview {
  /// The currency the save gives a line, for the preview above it. With the line's panel it is
  /// the panel's own answer (`EntryDraftModel.currencyOnSaving`), which follows the save step by
  /// step. Without one — before the line made its panel — a fresh draft would save: the one
  /// typed; else the main currency of the account the line names; else the one the line reads
  /// an amount without a code in — the currency of the account whose screen is open, or the
  /// default one.
  @MainActor static func currency(
    of parsed: ParsedInput, model: EntryDraftModel?, in environment: AppEnvironment
  ) -> CurrencyCode {
    if let model { return model.currencyOnSaving(parsed) }
    if let typed = parsed.currency { return typed }
    if let named = parsed.paymentMethodId,
      let account = ((try? environment.references?.paymentMethods()) ?? nil)?
        .first(where: { $0.id == named })
    {
      return account.mainCurrency
    }
    return Templates.lineCurrency(in: environment)
  }
}

/// The merchant code and the commission a text of a bank named go with the line to the
/// operation: from a pasted text while it stands in the line (an emptied line takes them back),
/// and from the draft of a text when that draft is finished here. A modifier of its own for the
/// same reason as `DictationStops`.
private struct CarriesBankFields: ViewModifier {
  let bank: BankMessage?
  let finishing: UUID?
  let model: EntryDraftModel?

  func body(content: Content) -> some View {
    content
      .onChange(of: bank) { _, message in model?.bankFields = message?.storedFields }
      .onChange(of: finishing) { _, id in
        guard let id else { return }
        model?.bankFields = AutoEntryLearning.fields(ofDraft: id)
      }
  }
}

/// Ends dictation when the app leaves the foreground, the language or the entry style changes.
/// A modifier of its own: in the long chain of the bar these checks are too much for the type
/// checker.
private struct DictationStops: ViewModifier {
  let dictation: EntryDictation
  let scenePhase: ScenePhase
  let language: String
  let style: EntryStyle

  func body(content: Content) -> some View {
    content
      .onChange(of: scenePhase) { _, phase in
        // A permission dialog briefly deactivates the scene; let that request finish, and end
        // the recording itself when the app leaves the foreground.
        if phase == .background || (phase == .inactive && dictation.state == .listening) {
          dictation.stop()
        }
      }
      .onChange(of: language) { _, _ in dictation.stop() }
      .onChange(of: style) { _, _ in dictation.stop() }
  }
}

/// A symbol of the line folded to nothing: still in the tree for VoiceOver (an opacity of 0
/// would take it out), but taking no room and no touches.
private struct FoldedWhileTyping: ViewModifier {
  let folded: Bool

  func body(content: Content) -> some View {
    content
      .frame(width: folded ? 0 : nil)
      .clipped()
      .allowsHitTesting(!folded)
  }
}
