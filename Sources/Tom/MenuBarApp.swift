import AppKit
import TomCore

/// The part of Tom that is always running. It only watches the shortcuts and shows an icon; each dictation runs in
/// a process of its own.
final class MenuBarApp: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private enum Icon: String {
        case idle = "mic"
        case listening = "mic.fill"
        case writing = "ellipsis"
        case copied = "doc.on.clipboard"
        case problem = "exclamationmark.triangle"
    }

    /// Shorter presses are accidents.
    private static let shortestHold = 0.3
    private static let welcomedKey = "hasBeenWelcomed"

    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
    private let shortcuts = Shortcuts()
    private var dictation: (process: DictationProcess, language: Language, start: Date)?
    private var notice: (text: String, icon: Icon)?
    private var isMicrophoneOff = false
    private var canPaste = CGPreflightPostEventAccess()

    static func run() {
        let app = NSApplication.shared
        let delegate = MenuBarApp()
        app.delegate = delegate
        app.setActivationPolicy(.accessory)
        withExtendedLifetime(delegate) { app.run() }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        let menu = NSMenu()
        menu.delegate = self
        item.menu = menu
        show(.idle)

        shortcuts.onPress = { [unowned self] in start($0) }
        shortcuts.onRelease = { [unowned self] in finish($0) }
        let refused = shortcuts.register().map(\.shortcutName)
        if !refused.isEmpty {
            notify("macOS didn’t accept the shortcut \(refused.joined(separator: " or ")).", .problem)
        }
        if !UserDefaults.standard.bool(forKey: Self.welcomedKey) { welcome() }
    }

    /// Opening Tom while it is running shows where it is.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        welcome()
        return false
    }

    private func welcome() {
        do {
            _ = try DictationProcess(arguments: ["--welcome"])
            UserDefaults.standard.set(true, forKey: Self.welcomedKey)
        } catch {
            notify("Tom couldn’t show its welcome message: \(error.localizedDescription)", .problem)
        }
    }

    // MARK: - Dictation

    private func start(_ language: Language) {
        guard dictation == nil else { return }
        notice = nil
        do {
            let process = try DictationProcess(arguments: ["--dictate", language.rawValue])
            process.onEvent = { [unowned self, unowned process] in handle($0, from: process) }
            dictation = (process, language, .now)
        } catch {
            notify("Tom couldn’t start a dictation: \(error.localizedDescription)", .problem)
        }
    }

    private func finish(_ language: Language) {
        guard let current = dictation, current.language == language else { return }
        dictation = nil
        if Date.now.timeIntervalSince(current.start) < Self.shortestHold {
            current.process.cancel()
            show(.idle)
        } else {
            current.process.finish()
            show(.writing)
        }
    }

    private func handle(_ event: DictationEvent, from process: DictationProcess) {
        let isCurrent = dictation?.process === process
        if event == .listening {
            isMicrophoneOff = false
            if isCurrent { show(.listening) }
            return
        }
        // Any other event means this dictation is over, even if its shortcut is still held.
        if isCurrent { dictation = nil }
        switch event {
        case .listening, .askingForMicrophone:
            break
        case .nothingHeard:
            notice = ("Tom didn’t hear any words.", .problem)
        case .pasted:
            canPaste = true
        case .copied:
            notice = ("The text is on the clipboard. Press ⌘V to paste it.", .copied)
        case .microphoneOff:
            isMicrophoneOff = true
            notice = ("Tom isn’t allowed to use the microphone.", .problem)
        case .problem(let message):
            notice = (message, .problem)
        }
        if dictation == nil { show(notice?.icon ?? .idle) }
    }

    private func notify(_ text: String, _ icon: Icon) {
        notice = (text, icon)
        show(icon)
    }

    private func show(_ icon: Icon) {
        item.button?.image = NSImage(systemSymbolName: icon.rawValue, accessibilityDescription: "Tom")
        item.button?.contentTintColor = icon == .listening ? .systemRed : nil
    }

    // MARK: - Menu

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        if let notice {
            menu.addItem(withTitle: notice.text, action: nil, keyEquivalent: "")
            menu.addItem(.separator())
        }
        for language in Language.allCases {
            menu.addItem(withTitle: "Hold \(language.shortcutName) for \(language.name)", action: nil, keyEquivalent: "")
        }
        menu.addItem(.separator())
        if isMicrophoneOff { addAction("Open Microphone Settings…", #selector(openMicrophoneSettings), to: menu) }
        if !canPaste { addAction("Let Tom Paste for You…", #selector(askToPaste), to: menu) }
        menu.addItem(withTitle: "Quit Tom", action: #selector(NSApplication.terminate), keyEquivalent: "q")
    }

    func menuDidClose(_ menu: NSMenu) {
        guard notice != nil, dictation == nil else { return }
        notice = nil
        show(.idle)
    }

    private func addAction(_ title: String, _ action: Selector, to menu: NSMenu) {
        menu.addItem(withTitle: title, action: action, keyEquivalent: "").target = self
    }

    @objc private func openMicrophoneSettings() {
        openPrivacySettings("Privacy_Microphone")
    }

    @objc private func askToPaste() {
        CGRequestPostEventAccess()
        openPrivacySettings("Privacy_Accessibility")
    }

    private func openPrivacySettings(_ section: String) {
        let address = "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?\(section)"
        if let url = URL(string: address) { NSWorkspace.shared.open(url) }
    }
}
