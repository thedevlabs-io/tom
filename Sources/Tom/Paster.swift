import AppKit
import Carbon.HIToolbox
import TomCore

/// Puts the text on the clipboard and, if macOS allows it, where the cursor is. The text always stays on the clipboard.
/// Putting back what was there before could lose the text, and could take hundreds of megabytes for a copied picture.
enum Paster {
    /// The user may already hold the key for the next dictation. The menu bar app gives a dictation 15 s to finish.
    private static let longestWaitForRelease = 10.0

    /// `app` is where the user finished speaking. Returns what happened, and what the user should know about it.
    static func paste(_ text: String, into app: NSRunningApplication?) -> [HelperEvent] {
        Clipboard.copy(text)
        let version = NSPasteboard.general.changeCount
        let mayPaste = CGPreflightPostEventAccess(), isReleased = mayPaste && shortcutIsReleased()
        // The user may have copied something or gone to another app while Tom waited.
        guard NSPasteboard.general.changeCount == version else {
            return [.kept(text), .problem("You copied something else, so Tom didn’t paste. The text is in Tom’s menu.")]
        }
        guard mayPaste else { return [.copied(text)] }
        guard isReleased else {
            return [.copied(text), .problem("A key stayed down, so Tom didn’t paste the last text. It’s under Dictations.")]
        }
        guard NSWorkspace.shared.frontmostApplication == app else {
            return [.copied(text), .problem("You went to another app, so Tom didn’t paste. The text is on the clipboard.")]
        }
        pressCommandV()
        return [.pasted(text)]
    }

    /// The keys of the shortcut may still be down when the text is ready, and would turn ⌘V into another shortcut.
    private static func shortcutIsReleased() -> Bool {
        let deadline = Date.now + longestWaitForRelease
        while !CGEventSource.flagsState(.hidSystemState).isDisjoint(with: [.maskControl, .maskShift, .maskAlternate, .maskCommand]) {
            guard Date.now < deadline else { return false }
            Thread.sleep(forTimeInterval: 0.01)
        }
        return true
    }

    private static func pressCommandV() {
        for isKeyDown in [true, false] {
            let event = CGEvent(keyboardEventSource: nil, virtualKey: CGKeyCode(kVK_ANSI_V), keyDown: isKeyDown)
            event?.flags = .maskCommand
            event?.post(tap: .cghidEventTap)
        }
        // macOS can drop key presses whose sender has already gone, and this process ends right after.
        Thread.sleep(forTimeInterval: 0.1)
    }
}
