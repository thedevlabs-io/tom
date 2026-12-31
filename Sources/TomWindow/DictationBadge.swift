import AppKit
import TomCore

/// Floats on the screen during a dictation. The voice becomes text when it ends, as in the logo.
public final class DictationBadge {
    private let panel = BadgePanel(width: 116)
    private lazy var voice = VoiceBars(count: 9, startingAt: 26, in: panel.view)

    public init() {}

    public func show(at position: BadgePosition, isBesideMeeting: Bool) {
        panel.show(at: position, row: isBesideMeeting ? 1 : 0)
    }

    public func hear(_ sound: [Float]) {
        voice.hear(sound)
    }

    public func showWriting() {
        voice.stop()
        let lines = [(y: 24.0, width: 52.0), (y: 16.0, width: 34.0)]
        for (index, bar) in voice.bars.enumerated() {
            guard index < lines.count else { bar.opacity = 0; continue }
            bar.backgroundColor = NSColor(red: 0.957, green: 0.953, blue: 0.945, alpha: 1).cgColor
            bar.bounds.size = CGSize(width: lines[index].width, height: 4)
            bar.position = CGPoint(x: 32 + lines[index].width / 2, y: lines[index].y)
        }
    }

    func close() {
        voice.stop()
        panel.close()
    }
}
