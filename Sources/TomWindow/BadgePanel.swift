import AppKit
import TomCore

/// The floating window around a badge. It stays above other windows, also in full screen, and never takes the focus.
final class BadgePanel {
    let view: NSView
    private let panel: NSPanel

    init(width: Double) {
        let frame = NSRect(x: 0, y: 0, width: width, height: BadgePosition.height)
        panel = NSPanel(contentRect: frame, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        view = NSView(frame: frame)
        view.wantsLayer = true
        view.layer?.backgroundColor = NSColor(red: 0.055, green: 0.055, blue: 0.063, alpha: 0.97).cgColor
        view.layer?.cornerRadius = BadgePosition.height / 2
        view.layer?.borderWidth = 1
        view.layer?.borderColor = NSColor(white: 1, alpha: 0.16).cgColor
        panel.contentView = view
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        // Notifications appear above it, so it never hides one.
        panel.level = .floating
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary]
        panel.hidesOnDeactivate = false
        panel.isReleasedWhenClosed = false
        panel.isMovableByWindowBackground = true
    }

    /// Appears on the screen with the pointer. `row` 1 leaves room for another badge at the edge.
    func show(at position: BadgePosition, row: Int = 0) {
        let screen = NSScreen.screens.first { $0.frame.contains(NSEvent.mouseLocation) } ?? NSScreen.main
        guard let area = screen?.visibleFrame else { return }
        panel.setFrameOrigin(position.origin(width: view.frame.width, in: area, row: row))
        panel.orderFrontRegardless()
    }

    /// The screen it was on may have been unplugged.
    var isOffScreen: Bool { panel.screen == nil }

    func close() {
        panel.close()
    }
}
