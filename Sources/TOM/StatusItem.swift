import AppKit
import TomCore

/// The icon in the menu bar, and its menu.
final class StatusItem: NSObject, NSMenuDelegate {
    enum Icon: String {
        case idle = "mic"
        case listening = "mic.fill"
        case writing = "ellipsis"
        case recordingMeeting = "record.circle"
        case copied = "doc.on.clipboard"
        case saved = "checkmark.circle"
        case problem = "exclamationmark.triangle"
    }

    struct Notice {
        let text: String
        let icon: Icon
    }

    var onOpenWindow: () -> Void = {}
    var onStartOrStopMeeting: () -> Void = {}
    var onAskToPaste: () -> Void = {}

    /// What a dictation is doing right now.
    var dictationIcon: Icon? { didSet { showIcon() } }
    var notice: Notice? { didSet { showIcon() } }
    var isRecordingMeeting = false { didSet { showIcon() } }
    var isMicrophoneOff = false
    var areOthersNotHeard = false
    var canPaste = CGPreflightPostEventAccess()

    private let settings: Settings
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)

    init(settings: Settings) {
        self.settings = settings
        super.init()
        let menu = NSMenu()
        menu.delegate = self
        item.menu = menu
        showIcon()
    }

    private func showIcon() {
        let icon = dictationIcon ?? notice?.icon ?? (isRecordingMeeting ? .recordingMeeting : .idle)
        item.button?.image = NSImage(systemSymbolName: icon.rawValue, accessibilityDescription: "TOM")
        item.button?.contentTintColor = [.listening, .recordingMeeting].contains(icon) ? .systemRed : nil
    }

    // MARK: - Menu

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        if let notice {
            menu.addItem(withTitle: notice.text, action: nil, keyEquivalent: "")
            menu.addItem(.separator())
        }
        addAction("Open TOM", #selector(openWindow), to: menu)
        addAction(isRecordingMeeting ? "Stop Recording Meeting" : "Record Meeting", #selector(startOrStopMeeting), to: menu)
        menu.addItem(.separator())
        for action in ShortcutAction.allCases where action.language != nil {
            menu.addItem(withTitle: "\(settings.shortcut(for: action).name)  \(action.name)", action: nil, keyEquivalent: "")
        }
        menu.addItem(.separator())
        if isMicrophoneOff { addAction("Open Microphone Settings…", #selector(openMicrophoneSettings), to: menu) }
        if areOthersNotHeard { addAction("Open System Audio Settings…", #selector(openSystemSoundSettings), to: menu) }
        if !canPaste { addAction("Let TOM Paste for You…", #selector(askToPaste), to: menu) }
        menu.addItem(withTitle: "Quit TOM", action: #selector(NSApplication.terminate), keyEquivalent: "q")
    }

    func menuDidClose(_ menu: NSMenu) {
        notice = nil
    }

    private func addAction(_ title: String, _ action: Selector, to menu: NSMenu) {
        menu.addItem(withTitle: title, action: action, keyEquivalent: "").target = self
    }

    @objc private func openWindow() { onOpenWindow() }
    @objc private func startOrStopMeeting() { onStartOrStopMeeting() }
    @objc private func askToPaste() { onAskToPaste() }
    @objc private func openMicrophoneSettings() { PrivacySettings.open(.microphone) }
    @objc private func openSystemSoundSettings() { PrivacySettings.open(.systemSound) }
}
