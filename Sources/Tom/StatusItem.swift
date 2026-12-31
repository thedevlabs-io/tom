import AppKit
import AVFAudio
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
    var areOthersNotHeard = false
    /// The newest dictation, which is on the clipboard until something else is copied.
    private var lastText: (text: String, clipboardVersion: Int?)?
    private var permissions: Permissions?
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

    func remember(_ text: String, isOnClipboard: Bool = true) {
        lastText = (text, isOnClipboard ? NSPasteboard.general.changeCount : nil)
    }

    private func showIcon() {
        // Nobody should overlook that a meeting is being recorded, so that mark wins over a notice.
        let mark: MenuBarGlyph.Mark = isRecordingMeeting ? .recording : notice != nil ? .notice : .none
        item.button?.image = MenuBarGlyph(dictation: dictation, mark: mark, accent: NSColor(settings.accentColor.color)).image
        item.button?.setAccessibilityLabel(isRecordingMeeting ? "Tom, recording a meeting" : "Tom")
    }

    // MARK: - Menu

    func menuNeedsUpdate(_ menu: NSMenu) {
        fill(menu)
        Permissions.check { [weak self] permissions in
            guard let self, permissions != self.permissions else { return }
            self.permissions = permissions
            fill(menu)
        }
    }

    private func fill(_ menu: NSMenu) {
        menu.removeAllItems()
        if let notice {
            menu.addItem(withTitle: notice, action: nil, keyEquivalent: "")
            menu.addItem(.separator())
        }
        if let lastText {
            let item = addAction("“\(Self.beginning(of: lastText.text))”", #selector(copyLastText), to: menu)
            let isOnClipboard = NSPasteboard.general.changeCount == lastText.clipboardVersion
            item.subtitle = isOnClipboard ? "On the clipboard. Press ⌘V to paste it." : "Click to copy it again."
            menu.addItem(.separator())
        }
        addAction("Open Tom", #selector(openWindow), to: menu)
        let record = "Record Meeting in \(settings.meetingLanguage.name)"
        addAction(isRecordingMeeting ? "Stop Recording Meeting" : record, #selector(startOrStopMeeting), to: menu)
        menu.addItem(.separator())
        addMissingPermissions(to: menu)
        menu.addItem(withTitle: "Quit Tom", action: #selector(NSApplication.terminate), keyEquivalent: "q")
    }

    private func addMissingPermissions(to menu: NSMenu) {
        let count = menu.numberOfItems
        if let permissions, permissions.microphone != .allowed { addAction("Allow the Microphone…", #selector(askForMicrophone), to: menu) }
        if areOthersNotHeard { addAction("Allow System Audio…", #selector(openSystemSoundSettings), to: menu) }
        if permissions?.canPaste == false { addAction("Let Tom Paste for You…", #selector(askToPaste), to: menu) }
        if menu.numberOfItems > count { menu.addItem(.separator()) }
    }

    private static func beginning(of text: String) -> String {
        let text = text.trimmingCharacters(in: .whitespaces)
        return text.count > 40 ? text.prefix(40).trimmingCharacters(in: .whitespaces) + "…" : text
    }

    func menuDidClose(_ menu: NSMenu) {
        notice = nil
    }

    @discardableResult private func addAction(_ title: String, _ action: Selector, to menu: NSMenu) -> NSMenuItem {
        let item = menu.addItem(withTitle: title, action: action, keyEquivalent: "")
        item.target = self
        return item
    }

    @objc private func openWindow() { onOpenWindow() }
    @objc private func startOrStopMeeting() { onStartOrStopMeeting() }
    @objc private func askToPaste() { onAskToPaste() }
    @objc private func askForMicrophone() {
        // macOS shows its question only once. After a no, the user has to change it in System Settings.
        guard permissions?.microphone == .notAsked else { return PrivacySettings.open(.microphone) }
        AVAudioApplication.requestRecordPermission { _ in }
    }

    @objc private func copyLastText() {
        guard let text = lastText?.text else { return }
        Clipboard.copy(text)
        remember(text)
    }
    @objc private func openSystemSoundSettings() { PrivacySettings.open(.systemSound) }
}
