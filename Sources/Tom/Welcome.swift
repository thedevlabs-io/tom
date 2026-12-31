import AppKit
import AVFAudio

/// Says where Tom is and how to use it, then asks for the microphone. It runs in a process of its own, so the menu
/// bar app never holds a window in memory.
enum Welcome {
    static func run() {
        NSApplication.shared.setActivationPolicy(.accessory)
        let shortcuts = Language.allCases.map { "Hold \($0.shortcutName) and speak \($0.name)." }

        let alert = NSAlert()
        alert.messageText = "Tom is in your menu bar"
        alert.informativeText = """
            Look for the microphone at the top of your screen.

            \(shortcuts.joined(separator: "\n"))
            Let go, then press ⌘V to paste the text.

            Tom can also paste for you. Turn that on in its menu.
            """
        alert.window.level = .floating
        NSApp.activate()
        alert.runModal()

        AVAudioApplication.requestRecordPermission { _ in _exit(0) }
        RunLoop.main.run()
    }
}
