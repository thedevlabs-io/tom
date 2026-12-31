import AppKit
import TomCore
import TomWindow

/// Tom's logo in the menu bar, and its menu.
final class StatusItem: NSObject, NSMenuDelegate {
    var onOpenWindow: () -> Void = {}
    var onStartOrStopMeeting: () -> Void = {}
    var onAskToPaste: () -> Void = {}

    /// What a dictation is doing right now.
    var dictation = MenuBarGlyph.Dictation.none { didSet { showIcon() } }
    var isRecordingMeeting = false { didSet { showIcon() } }
    var notice: String? { didSet { showIcon() } }
    var isMicrophoneOff = false
    var areOthersNotHeard = false
    var canPaste = CGPreflightPostEventAccess()

    private let settings: Settings
    private var settingsObserver: AnyObject?
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)

    init(settings: Settings) {
        self.settings = settings
        super.init()
        let menu = NSMenu()
        menu.delegate = self
        item.menu = menu
        showIcon()
        settingsObserver = settings.whenLookChanges { [unowned self] in showIcon() }
    }

    private func showIcon() {
        // Nobody should overlook that a meeting is being recorded, so that mark wins over a notice.
        let mark: MenuBarGlyph.Mark = isRecordingMeeting ? .recording : notice != nil ? .notice : .none
        item.button?.image = MenuBarGlyph(dictation: dictation, mark: mark, accent: NSColor(settings.accentColor.color)).image
        item.button?.setAccessibilityLabel(isRecordingMeeting ? "Tom, recording a meeting" : "Tom")
    }

    // MARK: - Menu

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        if let notice {
            menu.addItem(withTitle: notice, action: nil, keyEquivalent: "")
            menu.addItem(.separator())
        }
        addAction("Open Tom", #selector(openWindow), to: menu)
        let record = "Record Meeting in \(settings.meetingLanguage.name)"
        addAction(isRecordingMeeting ? "Stop Recording Meeting" : record, #selector(startOrStopMeeting), to: menu)
        menu.addItem(.separator())
        for action in ShortcutAction.allCases {
            guard let language = action.language, SpeechModel.of(language).isInstalled, let shortcut = settings.shortcut(for: action)
            else { continue }
            let verb = settings.holdsToTalk ? "Hold" : "Press"
            menu.addItem(withTitle: "\(verb) \(shortcut.name) for \(language.name)", action: nil, keyEquivalent: "")
        }
        menu.addItem(.separator())
        if isMicrophoneOff { addAction("Open Microphone Settings…", #selector(openMicrophoneSettings), to: menu) }
        if areOthersNotHeard { addAction("Open System Audio Settings…", #selector(openSystemSoundSettings), to: menu) }
        if !canPaste { addAction("Let Tom Paste for You…", #selector(askToPaste), to: menu) }
        menu.addItem(withTitle: "Quit Tom", action: #selector(NSApplication.terminate), keyEquivalent: "q")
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
