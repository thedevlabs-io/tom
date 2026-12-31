import AppKit
import Carbon.HIToolbox
import TomCore

/// Puts the text where the cursor is, in whichever app is in front.
enum Paster {
    private static let longestWaitForRelease = 1.0
    /// Apps read the clipboard a moment after ⌘V arrives.
    private static let timeToReadClipboard = 0.5
    /// Tells clipboard history apps to skip the text.
    private static let temporary = NSPasteboard.PasteboardType("org.nspasteboard.TransientType")

    /// Without permission to press ⌘V, the text stays on the clipboard for the user to paste.
    static func paste(_ text: String, report: (DictationEvent) -> Void) {
        let clipboard = NSPasteboard.general
        let canPressKeys = CGPreflightPostEventAccess()
        let previous = canPressKeys ? ClipboardContents(of: clipboard) : nil

        clipboard.clearContents()
        clipboard.setString(text, forType: .string)
        guard canPressKeys else { return report(.copied) }
        if previous != nil { clipboard.setString("", forType: temporary) }

        let ourChange = clipboard.changeCount
        waitForShortcutRelease()
        pressCommandV()
        report(.pasted)

        guard let previous else { return }
        Thread.sleep(forTimeInterval: timeToReadClipboard)
        if clipboard.changeCount == ourChange { previous.putBack(on: clipboard) }
    }

    /// Control and Shift are often still down when the text is ready, and would turn ⌘V into another shortcut.
    private static func waitForShortcutRelease() {
        let deadline = Date.now + longestWaitForRelease
        while !CGEventSource.flagsState(.hidSystemState).isDisjoint(with: [.maskControl, .maskShift]), Date.now < deadline {
            Thread.sleep(forTimeInterval: 0.01)
        }
    }

    private static func pressCommandV() {
        for isKeyDown in [true, false] {
            let event = CGEvent(keyboardEventSource: nil, virtualKey: CGKeyCode(kVK_ANSI_V), keyDown: isKeyDown)
            event?.flags = .maskCommand
            event?.post(tap: .cghidEventTap)
        }
    }
}
