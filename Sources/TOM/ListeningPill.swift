import AppKit
import TomCore

/// A small pill near the bottom of the screen that moves with the voice, so the user sees that TOM listens. It belongs
/// to the dictation process, and is gone with it.
final class ListeningPill {
    private static let size = NSSize(width: 116, height: 40)
    private static let barCount = 9
    private static let orange = NSColor(red: 0.957, green: 0.486, blue: 0.125, alpha: 1).cgColor
    private static let white = NSColor(red: 0.957, green: 0.953, blue: 0.945, alpha: 1).cgColor

    // Made when it is first shown, so that it doesn't delay the microphone.
    private lazy var panel = NSPanel(
        contentRect: NSRect(origin: .zero, size: Self.size), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false
    )
    private var bars: [CALayer] = []
    private var levels = [Double](repeating: 0, count: barCount)

    func show() {
        panel.level = .statusBar
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary]
        panel.ignoresMouseEvents = true
        panel.isOpaque = false
        panel.backgroundColor = .clear
        let view = NSView(frame: NSRect(origin: .zero, size: Self.size))
        view.wantsLayer = true
        view.layer = pill()
        panel.contentView = view
        moveToScreenWithPointer()
        panel.orderFrontRegardless()
    }

    /// Adds the newest sound on the right, and moves the rest along.
    func hear(_ sound: [Float]) {
        let loudness = (sound.reduce(0) { $0 + $1 * $1 } / Float(max(sound.count, 1))).squareRoot()
        levels.removeFirst()
        levels.append(min(1, Double(loudness) * 9))
        for (bar, level) in zip(bars, levels) { bar.bounds.size.height = 4 + 20 * level }
    }

    /// The voice becomes text, as in the logo.
    func showWriting() {
        let lines = [(y: 24.0, width: 52.0), (y: 16.0, width: 34.0)]
        for (index, bar) in bars.enumerated() {
            guard index < lines.count else { bar.opacity = 0; continue }
            bar.backgroundColor = Self.white
            bar.bounds.size = CGSize(width: lines[index].width, height: 4)
            bar.position = CGPoint(x: 32 + lines[index].width / 2, y: lines[index].y)
        }
    }

    private func pill() -> CALayer {
        let pill = CALayer()
        pill.frame = CGRect(origin: .zero, size: Self.size)
        pill.backgroundColor = NSColor(red: 0.055, green: 0.055, blue: 0.063, alpha: 0.96).cgColor
        pill.cornerRadius = Self.size.height / 2
        pill.borderWidth = 1
        pill.borderColor = NSColor(white: 1, alpha: 0.14).cgColor
        bars = (0..<Self.barCount).map { index in
            let bar = CALayer()
            bar.bounds = CGRect(x: 0, y: 0, width: 4, height: 4)
            bar.position = CGPoint(x: 26 + Double(index) * 8, y: 20)
            bar.cornerRadius = 2
            bar.backgroundColor = Self.orange
            pill.addSublayer(bar)
            return bar
        }
        return pill
    }

    private func moveToScreenWithPointer() {
        let screen = NSScreen.screens.first { $0.frame.contains(NSEvent.mouseLocation) } ?? NSScreen.main
        guard let area = screen?.visibleFrame else { return }
        panel.setFrameOrigin(NSPoint(x: area.midX - Self.size.width / 2, y: area.minY + 28))
    }
}
