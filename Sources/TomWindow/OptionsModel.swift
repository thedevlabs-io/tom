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
    @Published private(set) var microphoneAccess = AVAudioApplication.shared.recordPermission
    let microphones = InputDevice.all
    let canPaste = CGPreflightPostEventAccess()

    private let settings: Settings
    private var keyMonitor: Any?

    init(settings: Settings = Settings()) {
        self.settings = settings
        // The user may come back from System Settings.
        NotificationCenter.default.addObserver(forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main) {
            [weak self] _ in self?.microphoneAccess = AVAudioApplication.shared.recordPermission
        }
    }

    // MARK: - Shortcuts

    func shortcut(for action: ShortcutAction) -> Shortcut { settings.shortcut(for: action) }

    func pickShortcut(for action: ShortcutAction) {
        stopPicking()
        picking = action
        shortcutProblem = nil
        MenuBarLink.send(.pauseShortcuts)
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [unowned self] event in
            pick(Shortcut(event), for: action)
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
            shortcutProblem = (action, "Add Control, Option or Command.")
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

    var holdsToTalk: Bool {
        get { settings.holdsToTalk }
        set { change { settings.holdsToTalk = newValue } }
    }

    var historyLength: HistoryLength {
        get { settings.historyLength }
        set { change { settings.historyLength = newValue } }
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
                    loginProblem = "macOS didn’t change this: \(error.localizedDescription)"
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
