import AppKit
import TomCore

/// The part of TOM that is always running. It only watches the shortcuts and shows an icon; dictations, meetings and
/// the window run in processes of their own.
final class MenuBarApp: NSObject, NSApplicationDelegate {
    /// Shorter presses are accidents.
    private static let shortestHold = 0.3
    /// Even a long last piece takes well under a second.
    private static let longestWaitForText = 15.0
    private static let longestWaitForMeeting = 120.0

    private let settings = Settings()
    private let shortcuts = Shortcuts()
    private lazy var status = StatusItem(settings: settings)
    private var dictation: (process: HelperProcess, action: ShortcutAction, start: Date)?
    private var meeting: HelperProcess?
    private var window: HelperProcess?

    static func run() {
        let app = NSApplication.shared
        let delegate = MenuBarApp()
        app.delegate = delegate
        app.setActivationPolicy(.accessory)
        withExtendedLifetime(delegate) { app.run() }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        status.onOpenWindow = { [unowned self] in openWindow() }
        status.onStartOrStopMeeting = { [unowned self] in startOrStopMeeting() }
        status.onAskToPaste = { [unowned self] in askToPaste() }
        shortcuts.onPress = { [unowned self] in press($0) }
        shortcuts.onRelease = { [unowned self] in release($0) }
        registerShortcuts()

        if !wasOpenedAtLogin { openWindow() }
    }

    private var wasOpenedAtLogin: Bool {
        let event = NSAppleEventManager.shared().currentAppleEvent
        return event?.paramDescriptor(forKeyword: keyAEPropData)?.enumCodeValue == keyAELaunchedAsLogInItem
    }

    /// Opening TOM while it is running shows the window.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        openWindow()
        return false
    }

    // MARK: - Shortcuts

    private func registerShortcuts() {
        settings.synchronise()
        let refused = shortcuts.register(settings.shortcut).map(\.name)
        if !refused.isEmpty { warn("macOS didn’t accept the shortcut \(refused.joined(separator: " or ")).") }
    }

    private func press(_ action: ShortcutAction) {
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
            current.process.cancel()
            dictation = nil
            status.dictationIcon = nil
        } else {
            finishDictation()
        }
    }

    // MARK: - Dictations

    private func startDictation(_ action: ShortcutAction) {
        guard dictation == nil, let language = action.language else { return }
        status.notice = nil
        do {
            let process = try run(["--dictate", language.rawValue]) { [unowned self] in handleDictation($0, from: $1) }
            dictation = (process, action, .now)
        } catch {
            warn("TOM couldn’t start a dictation: \(error.localizedDescription)")
        }
    }

    private func finishDictation() {
        dictation?.process.finish(within: Self.longestWaitForText)
        dictation = nil
        status.dictationIcon = .writing
    }

    private func handleDictation(_ event: HelperEvent, from process: HelperProcess) {
        let isCurrent = dictation?.process === process
        if event == .listening {
            status.isMicrophoneOff = false
            if isCurrent { status.dictationIcon = .listening }
            return
        }
        // Any other event means this dictation is over, even if its shortcut is still held.
        if isCurrent { dictation = nil }
        if dictation == nil { status.dictationIcon = nil }
        switch event {
        case .pasted:
            status.canPaste = true
        case .copied:
            status.notice = .init(text: "The text is on the clipboard. Press ⌘V to paste it.", icon: .copied)
        case .nothingHeard:
            warn("TOM didn’t hear any words.")
        default:
            handleMicrophoneAndProblems(event)
        }
        tellWindow(.dictationsChanged)
    }

    // MARK: - Meetings

    private func startOrStopMeeting() {
        if let meeting {
            meeting.finish(within: Self.longestWaitForMeeting)
            return
        }
        status.notice = nil
        settings.synchronise()
        do {
            let language = settings.meetingLanguage.rawValue
            meeting = try run(["--meeting", language]) { [unowned self] event, _ in handleMeeting(event) }
        } catch {
            warn("TOM couldn’t record the meeting: \(error.localizedDescription)")
        }
    }

    private func handleMeeting(_ event: HelperEvent) {
        if event == .listening {
            status.isMicrophoneOff = false
            status.isRecordingMeeting = true
        }
        if event.isFinal {
            meeting = nil
            status.isRecordingMeeting = false
            status.areOthersNotHeard = false
        }
        switch event {
        case .othersNotHeard:
            status.areOthersNotHeard = true
            warn("TOM hasn’t heard the others yet. If someone is speaking, allow TOM to record system audio.")
        case .warning(let message):
            warn(message)
        case .meetingSaved:
            status.notice = .init(text: "The meeting is saved. Open TOM to read it.", icon: .saved)
        case .callEnded:
            status.notice = .init(text: "The call ended, so TOM stopped recording and saved it.", icon: .saved)
        case .nothingHeard:
            warn("TOM heard no words in the meeting, so it saved nothing.")
        default:
            handleMicrophoneAndProblems(event)
        }
        tellWindow(.meetingsChanged)
    }

    // MARK: - Window

    private func openWindow() {
        guard window == nil else { return tellWindow(.comeToFront) }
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
            warn("TOM couldn’t open its window: \(error.localizedDescription)")
        }
    }

    private func handle(_ request: WindowRequest) {
        switch request {
        case .startOrStopMeeting: startOrStopMeeting()
        case .useNewShortcuts: registerShortcuts()
        case .pauseShortcuts: shortcuts.unregister()
        case .askToPaste: askToPaste()
        }
    }

    private func tellWindow(_ update: WindowUpdate) {
        window?.send(update.rawValue)
    }

    // MARK: - Shared

    private func run(
        _ arguments: [String], _ handle: @escaping (HelperEvent, HelperProcess) -> Void
    ) throws -> HelperProcess {
        let process = try HelperProcess(arguments: arguments)
        process.onLine = { [unowned process] line in
            guard let event = HelperEvent(line: line) else { return }
            process.isExpectedToEnd = process.isExpectedToEnd || event.isFinal
            handle(event, process)
        }
        process.onEnd = { [unowned process] in
            if !process.isExpectedToEnd { handle(.problem("TOM stopped unexpectedly. Please try again."), process) }
        }
        return process
    }

    private func handleMicrophoneAndProblems(_ event: HelperEvent) {
        switch event {
        case .microphoneOff:
            status.isMicrophoneOff = true
            warn("TOM isn’t allowed to use the microphone.")
        case .problem(let message):
            warn(message)
        default:
            break
        }
    }

    private func warn(_ text: String) {
        status.notice = .init(text: text, icon: .problem)
    }

    private func askToPaste() {
        CGRequestPostEventAccess()
        PrivacySettings.open(.pressingKeys)
    }
}
