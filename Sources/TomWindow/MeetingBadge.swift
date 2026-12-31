import AppKit
import TomCore

/// Floats on the screen for as long as a meeting is recorded: a blinking dot and the voices. The time and a stop button
/// are there if the user wants them.
public final class MeetingBadge: NSObject {
    private static let width = 73.0
    private static let endOfVoice = 63.0

    private let panel = BadgePanel(width: width)
    private lazy var voice = VoiceBars(count: 7, startingAt: 24, interval: 0.2, in: panel.view)
    private let dot = CALayer()
    private let time = NSTextField(labelWithString: "0:00")
    private let button = StopButton()
    private let settings = Settings()
    private let start = Date.now
    private let onStop: () -> Void
    private var position: BadgePosition
    private var timer: Timer?
    private var settingsObserver: AnyObject?

    public init(onStop: @escaping () -> Void) {
        self.onStop = onStop
        position = settings.badgePosition
        super.init()
        dot.frame = CGRect(x: 10, y: 9, width: 6, height: 6)
        dot.cornerRadius = 3
        panel.view.layer?.addSublayer(dot)
        time.font = .monospacedDigitSystemFont(ofSize: 11, weight: .medium)
        time.textColor = .white
        panel.view.addSubview(time)
        button.target = self
        button.action = #selector(stop)
        panel.view.addSubview(button)
    }

    public func show() {
        followSettings()
        panel.show(at: position)
        timer = .scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in self?.showTime() }
        settingsObserver = settings.whenLookChanges { [weak self] in self?.followSettings() }
        NotificationCenter.default.addObserver(
            self, selector: #selector(stayOnScreen), name: NSApplication.didChangeScreenParametersNotification, object: nil)
    }

    public func hear(_ sound: [Float]) {
        voice.hear(sound)
    }

    public func showSaving() {
        stopUpdating()
        for part in [time, button] { part.isHidden = true }
        dot.isHidden = true
        panel.width = Self.width
        voice.becomeText(inWidth: Self.width)
    }

    func close() {
        stopUpdating()
        NotificationCenter.default.removeObserver(self)
        panel.close()
    }

    private func stopUpdating() {
        timer?.invalidate()
        voice.stop()
        settingsObserver = nil
    }

    private func showTime() {
        let seconds = Date.now.timeIntervalSince(start), digits = time.stringValue.count
        withoutAnimation { dot.opacity = Int(seconds) % 2 == 0 ? 1 : 0.35 }
        time.stringValue = Duration.seconds(seconds).formatted(.time(pattern: seconds < 3600 ? .minuteSecond : .hourMinuteSecond))
        if time.stringValue.count != digits { arrange() }
    }

    private func followSettings() {
        dot.backgroundColor = NSColor(settings.accentColor.color).cgColor
        voice.useChosenColor()
        time.isHidden = !settings.badgeShowsTime
        button.isHidden = !settings.badgeShowsStopButton
        arrange()
        // It stays where the user dragged it, unless they chose another place.
        guard settings.badgePosition != position else { return }
        position = settings.badgePosition
        panel.show(at: position)
    }

    /// Puts the visible parts beside the voices, and makes the badge wide enough for them.
    private func arrange() {
        time.sizeToFit()
        time.setFrameOrigin(NSPoint(x: Self.endOfVoice + 7, y: (BadgePosition.height - time.frame.height) / 2))
        let end = time.isHidden ? Self.endOfVoice : time.frame.maxX
        button.frame = NSRect(x: end + 7, y: 3, width: 18, height: 18)
        panel.width = button.isHidden ? end + 10 : button.frame.maxX + 3
    }

    @objc private func stop() { onStop() }

    /// The screen that it was on may have been unplugged.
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
            .withSymbolConfiguration(.init(pointSize: 8, weight: .bold))
        contentTintColor = .white
        wantsLayer = true
        layer?.backgroundColor = NSColor(white: 1, alpha: 0.14).cgColor
        layer?.cornerRadius = Corner.mark
        toolTip = "Stop recording and save the meeting"
        setAccessibilityLabel("Stop recording")
    }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}
