import TomCore

/// Floats on the screen during a dictation. The voice becomes text when it ends.
public final class DictationBadge {
    private static let width = 116.0

    private let panel = BadgePanel(width: width)
    private lazy var voice = VoiceBars(count: 9, startingAt: 26, interval: 0.08, in: panel.view)

    public init() {}

    public func show(at position: BadgePosition, isBesideMeeting: Bool) {
        panel.show(at: position, row: isBesideMeeting ? 1 : 0)
    }

    public func hear(_ sound: [Float]) {
        voice.hear(sound)
    }

    public func showWriting() {
        voice.becomeText(inWidth: Self.width)
    }
}
