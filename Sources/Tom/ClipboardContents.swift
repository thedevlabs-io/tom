import AppKit

/// What was on the clipboard before Tom borrowed it for a paste.
struct ClipboardContents {
    /// Password managers mark what they copy with this, and clear it themselves after a while. Putting a password
    /// back would stop them from doing that.
    private static let secret = NSPasteboard.PasteboardType("org.nspasteboard.ConcealedType")

    private let items: [NSPasteboardItem]

    /// Nil when macOS would interrupt the user to ask, or when the clipboard holds a secret.
    init?(of clipboard: NSPasteboard) {
        guard Self.canRead(clipboard), clipboard.types?.contains(Self.secret) != true else { return nil }
        items = (clipboard.pasteboardItems ?? []).map { original in
            let copy = NSPasteboardItem()
            for type in original.types {
                if let data = original.data(forType: type) { copy.setData(data, forType: type) }
            }
            return copy
        }
    }

    func putBack(on clipboard: NSPasteboard) {
        clipboard.clearContents()
        clipboard.writeObjects(items)
    }

    private static func canRead(_ clipboard: NSPasteboard) -> Bool {
        guard #available(macOS 15.4, *) else { return true }
        return clipboard.accessBehavior == .alwaysAllow
    }
}
