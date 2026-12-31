import AppKit
import AVFAudio
import Carbon.HIToolbox
import ServiceManagement
import TomCore

/// Shortcuts and settings.
final class OptionsModel: ObservableObject {
    /// The shortcut that the user is picking right now.
    @Published private(set) var picking: ShortcutAction?
    @Published private(set) var shortcutProblem: (action: ShortcutAction, text: String)?
    @Published private(set) var loginProblem: String?
    @Published private(set) var historyProblem: String?
    @Published private(set) var microphoneAccess = AVAudioApplication.shared.recordPermission
    let microphones = InputDevice.all
    @Published private(set) var canPaste = CGPreflightPostEventAccess()
    /// The user went to System Settings to let Tom paste, but macOS doesn't allow it yet.
    @Published private(set) var isWaitingToPaste = false

    private let settings: Settings
    private let history = DictationHistory.standard
    private var keyMonitor: Any?
    private var badgePreview: MeetingBadge?
    /// A modifier key that was pressed alone, and may turn out to be the whole shortcut.
    private var modifierKey: UInt16?

    init(settings: Settings = Settings()) {
        self.settings = settings
        // The user may come back from System Settings.
        NotificationCenter.default.addObserver(forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main) {
            [weak self] _ in
            self?.microphoneAccess = AVAudioApplication.shared.recordPermission
            self?.checkPasting()
        }
        // Otherwise the shortcuts would stay off while the user is in another app.
        NotificationCenter.default.addObserver(forName: NSApplication.didResignActiveNotification, object: nil, queue: .main) {
            [weak self] _ in self?.stopPicking()
        }
    }

    // MARK: - Shortcuts

    func shortcut(for action: ShortcutAction) -> Shortcut? { settings.shortcut(for: action) }

    func pickShortcut(for action: ShortcutAction) {
        stopPicking()
        picking = action
        shortcutProblem = nil
        MenuBarLink.send(.pauseShortcuts)
        modifierKey = nil
        var modifiers = ModifiersDown()
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .flagsChanged]) { [unowned self] event in
            if event.type == .keyDown {
                modifierKey = nil
                pick(Shortcut(event), for: action)
                return nil
            }
            let isAlone = modifiers.pressesAlone(event.keyCode, event.modifierFlags)
            if modifierKey == event.keyCode { pick(Shortcut(key: UInt32(event.keyCode), modifiers: 0), for: action) }
            modifierKey = isAlone ? event.keyCode : nil
            return nil
        }
    }

    func stopPicking() {
        guard picking != nil else { return }
        keyMonitor.map(NSEvent.removeMonitor)
        keyMonitor = nil
        picking = nil
        settings.synchronise()
        MenuBarLink.send(.useNewShortcuts)
    }

    func useDefaultShortcuts() {
        shortcutProblem = nil
        change { settings.useDefaultShortcuts() }
        MenuBarLink.send(.useNewShortcuts)
    }

    var usesDefaultShortcuts: Bool { ShortcutAction.allCases.allSatisfy { shortcut(for: $0) == $0.defaultShortcut } }

    private func pick(_ shortcut: Shortcut, for action: ShortcutAction) {
        let isCancel = shortcut.key == UInt32(kVK_Escape) && shortcut.modifiers == 0
        let otherUse = ShortcutAction.allCases.first { $0 != action && self.shortcut(for: $0) == shortcut }
        if isCancel {
            shortcutProblem = nil
        } else if !shortcut.isUsable {
            shortcutProblem = (action, "You need \(shortcut.name) for typing. Try a key like Right ⌥, or add ⌃, ⌥ or ⌘.")
            return
        } else if let otherUse {
            shortcutProblem = (action, "\(shortcut.name) is already used for “\(otherUse.name)”.")
            return
        } else if shortcut.isUsedByMacOS {
            shortcutProblem = (action, "macOS already uses \(shortcut.name).")
            return
        } else {
            shortcutProblem = nil
            settings.setShortcut(shortcut, for: action)
        }
        stopPicking()
    }

    // MARK: - Settings

    var isSetUp: Bool {
        get { settings.isSetUp }
        set { change { settings.isSetUp = newValue } }
    }

    var holdsToTalk: Bool {
        get { settings.holdsToTalk }
        set { change { settings.holdsToTalk = newValue } }
    }

    /// A shorter history that would delete dictations, until the user agrees.
    @Published var pendingHistory: (length: HistoryLength, count: Int)?

    var historyLength: HistoryLength {
        get { settings.historyLength }
        set {
            let count = (try? history.countOld(keeping: newValue)) ?? 0
            if count > 0 { pendingHistory = (newValue, count) } else { change { settings.historyLength = newValue } }
        }
    }

    func confirmPendingHistory() {
        guard let length = pendingHistory?.length else { return }
        change { settings.historyLength = length }
        do { try history.deleteOld(keeping: length) } catch { historyProblem = error.localizedDescription }
        WindowModel.shared.dictations.load()
    }

    var appearance: Appearance {
        get { settings.appearance }
        set {
            change { settings.appearance = newValue }
            useAppearance()
        }
    }

    func useAppearance() {
        NSApp.appearance = switch settings.appearance {
        case .system: nil
        case .light: NSAppearance(named: .aqua)
        case .dark: NSAppearance(named: .darkAqua)
        }
    }

    var accentColor: AccentColor {
        get { settings.accentColor }
        set { change { settings.accentColor = newValue } }
    }

    var badgePosition: BadgePosition {
        get { settings.badgePosition }
        set {
            change { settings.badgePosition = newValue }
            previewBadge()
        }
    }

    var badgeShowsTime: Bool {
        get { settings.badgeShowsTime }
        set {
            change { settings.badgeShowsTime = newValue }
            previewBadge()
        }
    }

    var badgeShowsStopButton: Bool {
        get { settings.badgeShowsStopButton }
        set {
            change { settings.badgeShowsStopButton = newValue }
            previewBadge()
        }
    }

    /// Shows the badge of a meeting for a moment. While one is recorded there is a real badge, which changes by itself.
    private func previewBadge() {
        badgePreview?.close()
        guard !WindowModel.shared.meetings.isRecording else { return }
        let badge = MeetingBadge {}
        badgePreview = badge
        badge.show()
        for step in 0..<15 {
            DispatchQueue.main.asyncAfter(deadline: .now() + Double(step) * 0.2) { badge.hear([.random(in: 0.02...0.1)]) }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 3) { badge.close() }
    }

    var microphone: String? {
        get { settings.microphone }
        set { change { settings.microphone = newValue } }
    }

    var opensAtLogin: Bool {
        get { SMAppService.mainApp.status == .enabled }
        set {
            change {
                do {
                    if newValue { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
                    loginProblem = nil
                } catch {
                    // macOS remembers the exact build that was turned on, and refuses every other one.
                    loginProblem = "macOS refused this. If Tom is already in its list of login items, remove it there and try again."
                }
            }
        }
    }

    func askForMicrophone() {
        AVAudioApplication.requestRecordPermission { [weak self] _ in
            DispatchQueue.main.async { self?.microphoneAccess = AVAudioApplication.shared.recordPermission }
        }
    }

    func askToPaste() {
        MenuBarLink.send(.askToPaste)
        isWaitingToPaste = true
        checkPasting()
    }

    /// macOS gives a process the same answer for as long as it lives, so a new one has to ask.
    private func checkPasting() {
        let process = Process()
        process.executableURL = Bundle.main.executableURL
        process.arguments = ["--can-paste"]
        process.terminationHandler = { [weak self] process in
            DispatchQueue.main.async { self?.usePastingAnswer(process.terminationStatus == 0) }
        }
        try? process.run()
    }

    private func usePastingAnswer(_ isAllowed: Bool) {
        canPaste = isAllowed
        if isAllowed { isWaitingToPaste = false }
        guard isWaitingToPaste else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in self?.checkPasting() }
    }

    private func change(_ work: () -> Void) {
        objectWillChange.send()
        work()
        settings.synchronise()
    }
}

private extension Shortcut {
    init(_ event: NSEvent) {
        let codes: [(NSEvent.ModifierFlags, Int)] = [
            (.control, controlKey), (.option, optionKey), (.shift, shiftKey), (.command, cmdKey),
        ]
        let modifiers = codes.filter { event.modifierFlags.contains($0.0) }.reduce(0) { $0 | $1.1 }
        self.init(key: UInt32(event.keyCode), modifiers: UInt32(modifiers))
    }
}
