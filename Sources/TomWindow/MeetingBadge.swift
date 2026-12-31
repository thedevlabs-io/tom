import AppKit
import TomCore

/// Floats on the screen for as long as a meeting is recorded: a blinking dot, the voices, the time and a stop button.
public final class MeetingBadge: NSObject {
    private let panel = BadgePanel(width: 214)
    private lazy var voice = VoiceBars(count: 7, startingAt: 44, in: panel.view)
    private let time = NSTextField(labelWithString: "0:00")
    private let button = StopButton()
    private let dot = CALayer()
    private let start = Date.now
    private let onStop: () -> Void
    private var timer: Timer?
    private var position = Settings().badgePosition
    private var lookChanges: [NSKeyValueObservation] = []

    public init(onStop: @escaping () -> Void) {
        self.onStop = onStop
        super.init()
        addDot()
        time.font = .monospacedDigitSystemFont(ofSize: 13, weight: .medium)
        time.textColor = .white
        time.alignment = .right
        time.frame = NSRect(x: 100, y: 11, width: 64, height: 17)
        panel.view.addSubview(time)
        button.frame = NSRect(x: 174, y: 6, width: 28, height: 28)
        button.target = self
        button.action = #selector(stop)
        panel.view.addSubview(button)
    }

    public func show() {
        panel.show(at: position)
        timer = .scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in self?.showTime() }
        lookChanges = Settings().whenLookChanges { [weak self] in self?.followSettings() }
        NotificationCenter.default.addObserver(
            self, selector: #selector(stayOnScreen), name: NSApplication.didChangeScreenParametersNotification, object: nil)
    }

    public func hear(_ sound: [Float]) {
        voice.hear(sound)
    }

    public func showSaving() {
        timer?.invalidate()
        voice.stop()
        time.stringValue = "Saving…"
        button.isHidden = true
    }

    private func showTime() {
        let seconds = Date.now.timeIntervalSince(start)
        time.stringValue = Duration.seconds(seconds).formatted(.time(pattern: seconds < 3600 ? .minuteSecond : .hourMinuteSecond))
    }

    private func followSettings() {
        dot.backgroundColor = NSColor(Settings().accentColor.color).cgColor
        voice.useChosenColor()
        // Stays where the user dragged it if only the colour changed.
        guard Settings().badgePosition != position else { return }
        position = Settings().badgePosition
        panel.show(at: position)
    }

    private func addDot() {
        dot.frame = CGRect(x: 17, y: 15.5, width: 9, height: 9)
        dot.cornerRadius = 4.5
        dot.backgroundColor = NSColor(Settings().accentColor.color).cgColor
        let blink = CABasicAnimation(keyPath: "opacity")
        blink.fromValue = 1
        blink.toValue = 0.3
        blink.duration = 0.9
        blink.autoreverses = true
        blink.repeatCount = .infinity
        dot.add(blink, forKey: nil)
        panel.view.layer?.addSublayer(dot)
    }

    @objc private func stop() { onStop() }

    @objc private func stayOnScreen() {
        if panel.isOffScreen { panel.show(at: position) }
    }
}

/// Works with the first click, although Tom isn't the active app.
private final class StopButton: NSButton {
    convenience init() {
        self.init(frame: .zero)
        isBordered = false
        title = ""
        image = NSImage(systemSymbolName: "stop.fill", accessibilityDescription: nil)?
            .withSymbolConfiguration(.init(pointSize: 11, weight: .bold))
        contentTintColor = .white
        wantsLayer = true
        layer?.backgroundColor = NSColor(white: 1, alpha: 0.14).cgColor
        layer?.cornerRadius = Corner.control
        toolTip = "Stop recording and save the meeting"
        setAccessibilityLabel("Stop recording")
    }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}
