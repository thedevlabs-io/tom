import AppKit
import Carbon.HIToolbox
import TomCore

/// Puts the text on the clipboard and, if macOS allows it, where the cursor is. The text always stays on the clipboard.
/// Putting back what was there before could lose the text, and could take hundreds of megabytes for a copied picture.
enum Paster {
    private static let longestWaitForRelease = 1.0

    static func paste(_ text: String) -> HelperEvent {
        // Otherwise macOS would offer the text to the user's iPhone and other Macs.
        NSPasteboard.general.prepareForNewContents(with: .currentHostOnly)
        NSPasteboard.general.setString(text, forType: .string)
        guard CGPreflightPostEventAccess(), shortcutIsReleased() else { return .copied }
        pressCommandV()
        return .pasted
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
