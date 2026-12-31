import AppKit
import TomCore

/// The part of Tom that is always running. It only watches the shortcuts and shows an icon; dictations, meetings and
/// the window run in processes of their own.
final class MenuBarApp: NSObject, NSApplicationDelegate {
    /// Even a long last piece takes well under a second.
    private static let longestWaitForText = 15.0
    private static let longestWaitForMeeting = 120.0
    /// Shorter presses of a key are accidents.
    private static let shortestHold = 0.3
    /// Someone who wants to stop may press the key just after Tom stopped by itself. That must not start again.
    private static let pauseAfterOwnStop = 5.0

    private let settings = Settings()
    private let shortcuts = Shortcuts()
    private lazy var status = StatusItem(settings: settings)
    private var dictation: (process: HelperProcess, action: ShortcutAction, start: Date)? {
        didSet { if dictation == nil, mustRegisterShortcuts { registerShortcuts() } }
    }
    private var mustRegisterShortcuts = false
    private var meeting: HelperProcess?
    private var window: HelperProcess?
    private var lastOwnStop: [ShortcutAction: Date] = [:]

    static func run() {
        let app = NSApplication.shared
        let delegate = MenuBarApp()
        app.delegate = delegate
        app.setActivationPolicy(.accessory)
        withExtendedLifetime(delegate) { app.run() }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        quitOtherCopies()
        status.onOpenWindow = { [unowned self] in openWindow() }
        status.onStartOrStopMeeting = { [unowned self] in startOrStopMeeting() }
        status.onAskToPaste = { [unowned self] in askToPaste() }
        shortcuts.isHeld = { [settings] in $0.language != nil && settings.holdsToTalk }
        shortcuts.onPress = { [unowned self] in press($0) }
        shortcuts.onRelease = { [unowned self] in release($0) }
        shortcuts.onCancel = { [unowned self] in cancelDictation($0) }
        registerShortcuts()
        if !wasOpenedAtLogin { openWindow() }
    }

    /// Two copies would both answer the same keys, such as an old one and the one on a disk image. The newest stays.
    private func quitOtherCopies() {
        let copies = NSRunningApplication.runningApplications(withBundleIdentifier: Bundle.main.bundleIdentifier ?? "")
        for copy in copies where copy != .current { copy.terminate() }
    }

    private var wasOpenedAtLogin: Bool {
        let event = NSAppleEventManager.shared().currentAppleEvent
        return event?.paramDescriptor(forKeyword: keyAEPropData)?.enumCodeValue == keyAELaunchedAsLogInItem
    }

    /// Opening Tom while it is running shows the window.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        openWindow()
        return false
    }

    // MARK: - Shortcuts

    private func registerShortcuts() {
        // Doing it now would miss that the key of the dictation is let go.
        mustRegisterShortcuts = dictation != nil
        guard !mustRegisterShortcuts else { return }
        settings.synchronise()
        let refused = shortcuts.register(usableShortcut).map(\.name)
        if !refused.isEmpty { notify("macOS didn’t accept the shortcut \(refused.joined(separator: " or ")).") }
    }

    /// The key of a language that isn't downloaded stays free. People press the right ⌘ for other reasons too.
    private func usableShortcut(for action: ShortcutAction) -> Shortcut? {
        if let language = action.language, settings.usableModel(for: language) == nil { return nil }
        return settings.shortcut(for: action)
    }

    private func press(_ action: ShortcutAction) {
        if let stop = lastOwnStop[action], Date.now.timeIntervalSince(stop) < Self.pauseAfterOwnStop { return }
        if action == .recordMeeting {
            startOrStopMeeting()
        } else if !settings.holdsToTalk, dictation?.action == action {
            finishDictation()
        } else {
            startDictation(action)
        }
    }

    private func release(_ action: ShortcutAction) {
        guard settings.holdsToTalk, let current = dictation, current.action == action else { return }
        if Date.now.timeIntervalSince(current.start) < Self.shortestHold {
            cancelDictation(action)
        } else {
            finishDictation()
        }
    }

    // MARK: - Dictations

    private func startDictation(_ action: ShortcutAction) {
        guard dictation == nil, let language = action.language, hasModel(for: language) else { return }
        status.notice = nil
        do {
            let place = meeting == nil ? [] : ["--beside-meeting"]
            let process = try run(["--dictate"] + place + [language.rawValue]) { [unowned self] in handleDictation($0, from: $1) }
            dictation = (process, action, .now)
        } catch {
            notify("Tom couldn’t start a dictation: \(error.localizedDescription)")
        }
    }

    private func finishDictation() {
        dictation?.process.finish(within: Self.longestWaitForText)
        dictation = nil
        status.dictation = .writing
    }

    private func cancelDictation(_ action: ShortcutAction) {
        guard let current = dictation, current.action == action else { return }
        current.process.cancel()
        dictation = nil
        status.dictation = .none
    }

    private func handleDictation(_ event: HelperEvent, from process: HelperProcess) {
        let current = dictation?.process === process ? dictation : nil
        if event == .listening {
            if current != nil { status.dictation = .listening }
            return
        }
        // Any other event means this dictation is over, even if its key is still held.
        if let current {
            if Date.now.timeIntervalSince(current.start) >= Dictation.longest { lastOwnStop[current.action] = .now }
            dictation = nil
        }
        if dictation == nil { status.dictation = .none }
        switch event {
        case .pasted(let text):
            status.remember(text)
        case .copied(let text):
            status.remember(text)
            tellWindow(.notice("The text is on the clipboard. Press ⌘V to paste it."))
        case .kept(let text):
            status.remember(text, isOnClipboard: false)
            notify("You copied something else, so Tom didn’t paste. The text is in this menu.")
        case .nothingHeard: notify("Tom didn’t hear any words.")
        default: handleMicrophoneAndProblems(event)
        }
        tellWindow(.dictationsChanged)
    }

    // MARK: - Meetings

    private func startOrStopMeeting() {
        if let meeting {
            meeting.finish(within: Self.longestWaitForMeeting)
            return
        }
        settings.synchronise()
        guard hasModel(for: settings.meetingLanguage) else { return }
        status.notice = nil
        do {
            let language = settings.meetingLanguage.rawValue
            meeting = try run(["--meeting", language]) { [unowned self] event, _ in handleMeeting(event) }
        } catch {
            notify("Tom couldn’t record the meeting: \(error.localizedDescription)")
        }
    }

    private func handleMeeting(_ event: HelperEvent) {
        if event == .listening { status.isRecordingMeeting = true }
        if event.isFinal {
            meeting = nil
            status.isRecordingMeeting = false
            status.areOthersNotHeard = false
        }
        switch event {
        case .othersNotHeard:
            status.areOthersNotHeard = true
            notify("Tom hasn’t heard the others yet. If someone is speaking, allow Tom to record system audio.")
        case .warning(let message): notify(message)
        case .meetingSaved: tellWindow(.notice("The meeting is saved."))
        case .callEnded: notifyOwnStop("The call ended, so Tom stopped recording and saved the meeting.")
        case .meetingWentQuiet: notifyOwnStop("Nobody spoke for 10 minutes, so Tom stopped recording and saved the meeting.")
        case .nothingHeard: notify("Tom heard no words in the meeting, so it saved nothing.")
        default: handleMicrophoneAndProblems(event)
        }
        tellWindow(.meetingsChanged)
    }

    private func notifyOwnStop(_ text: String) {
        lastOwnStop[.recordMeeting] = .now
        notify(text)
    }

    // MARK: - Window

    private func openWindow(showing update: WindowUpdate = .comeToFront) {
        if window == nil {
            do {
                let process = try HelperProcess(arguments: ["--window"])
                process.onLine = { [unowned self] in WindowRequest(rawValue: $0).map(handle) }
                process.onEnd = { [unowned self] in
                    window = nil
                    // The window may have closed while the user was picking a shortcut.
                    registerShortcuts()
                }
                window = process
            } catch {
                return notify("Tom couldn’t open its window: \(error.localizedDescription)")
            }
        }
        tellWindow(update)
    }

    private func handle(_ request: WindowRequest) {
        switch request {
        case .startMeeting: if meeting == nil { startOrStopMeeting() }
        case .stopMeeting: if meeting != nil { startOrStopMeeting() }
        case .useNewShortcuts: registerShortcuts()
        case .pauseShortcuts:
            if dictation != nil { finishDictation() }
            shortcuts.unregister()
        case .askToPaste: askToPaste()
        }
    }

    private func tellWindow(_ update: WindowUpdate) {
        window?.send(update.line)
    }

    // MARK: - Shared

    private func run(
        _ arguments: [String], _ handle: @escaping (HelperEvent, HelperProcess) -> Void
    ) throws -> HelperProcess {
        let process = try HelperProcess(arguments: arguments)
        process.onLine = { [unowned process] line in
            guard let event = HelperEvent(line: line) else { return }
            process.isExpectedToEnd = event.isFinal
            handle(event, process)
        }
        process.onEnd = { [unowned self, unowned process] in
            if !process.isExpectedToEnd { handle(.problem("Tom stopped unexpectedly. Please try again."), process) }
            // A meeting counts as being recorded until its process has gone.
            tellWindow(.meetingsChanged)
        }
        return process
    }

    /// Without the language, the window opens where the user can download it.
    private func hasModel(for language: Language) -> Bool {
        if settings.usableModel(for: language) != nil { return true }
        openWindow(showing: .showModels)
        return false
    }

    private func handleMicrophoneAndProblems(_ event: HelperEvent) {
        switch event {
        case .microphoneOff:
            notify("Tom isn’t allowed to use the microphone.")
        case .problem(let message):
            notify(message)
        default:
            break
        }
    }

    /// Marks Tom's icon, for something that the user might miss.
    private func notify(_ text: String) {
        status.notice = text
        tellWindow(.notice(text))
    }

    private func askToPaste() {
        CGRequestPostEventAccess()
        PrivacySettings.open(.pressingKeys)
    }
}
