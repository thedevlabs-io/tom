import AppKit

/// The logo in the menu bar: a voice above, the text it becomes below. The part that is at work is orange.
struct MenuBarGlyph {
    enum Dictation { case none, listening, writing }
    enum Mark { case none, recording, notice }

    let dictation: Dictation
    let mark: Mark

    var image: NSImage {
        // macOS colours a template to suit the menu bar. It has to be black for that.
        let isPlain = dictation == .none && mark == .none
        let image = NSImage(size: NSSize(width: 18, height: 18), flipped: true) { _ in
            let ink = isPlain ? NSColor.black : .labelColor, quiet = ink.withAlphaComponent(0.45)
            Self.drawVoice(dictation == .listening ? Self.orange : dictation == .writing ? quiet : ink)
            Self.drawText(dictation == .writing ? Self.orange : dictation == .listening ? quiet : ink)
            switch mark {
            case .none: break
            case .recording: Self.drawDot(Self.orange)
            case .notice: Self.drawDot(.systemRed)
            }
            return true
        }
        image.isTemplate = isPlain
        return image
    }

    private static let orange = NSColor(red: 0.957, green: 0.486, blue: 0.125, alpha: 1)

    private static func drawVoice(_ color: NSColor) {
        color.setFill()
        for (x, height) in [(1.5, 3.0), (5, 7), (8.5, 9), (12, 7), (15.5, 3)] {
            NSBezierPath(roundedRect: NSRect(x: x, y: 5 - height / 2, width: 1.5, height: height), xRadius: 0.75, yRadius: 0.75).fill()
        }
    }

    private static func drawText(_ color: NSColor) {
        color.setFill()
        for (y, width) in [(11.5, 15.5), (15, 10)] {
            NSBezierPath(roundedRect: NSRect(x: 1.5, y: y, width: width, height: 1.5), xRadius: 0.75, yRadius: 0.75).fill()
        }
    }

    /// Cuts a gap around the dot, so that it doesn't touch the text lines.
    private static func drawDot(_ color: NSColor) {
        NSGraphicsContext.current?.compositingOperation = .clear
        NSBezierPath(ovalIn: NSRect(x: 10.5, y: 10, width: 8, height: 8)).fill()
        NSGraphicsContext.current?.compositingOperation = .sourceOver
        color.setFill()
        NSBezierPath(ovalIn: NSRect(x: 12, y: 11.5, width: 5.5, height: 5.5)).fill()
    }
}
