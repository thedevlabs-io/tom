import AppKit
import TomCore

/// The voice from Tom's logo, moving with the sound.
final class VoiceBars {
    private static let thickness = 3.0
    private static let spacing = 6.0
    private static let highest = 14.0
    /// In decibels, so that a quiet voice moves the bars too.
    private static let silence = -55.0
    private static let range = 40.0

    private let bars: [CALayer]
    private var levels: [Double]
    private var loudest = 0.0
    private var timer: Timer?

    /// `x` is the left end, and `interval` the time between two movements, in seconds.
    init(count: Int, startingAt x: Double, interval: Double, in view: NSView) {
        levels = [Double](repeating: 0, count: count)
        bars = (0..<count).map { index in
            let bar = CALayer()
            bar.bounds = CGRect(x: 0, y: 0, width: Self.thickness, height: Self.thickness)
            bar.position = CGPoint(x: x + Self.thickness / 2 + Double(index) * Self.spacing, y: view.bounds.midY)
            bar.cornerRadius = Self.thickness / 2
            view.layer?.addSublayer(bar)
            return bar
        }
        useChosenColor()
        timer = .scheduledTimer(withTimeInterval: interval, repeats: true) { [weak self] _ in self?.move() }
    }

    func useChosenColor() {
        for bar in bars { bar.backgroundColor = NSColor(Settings().accentColor.color).cgColor }
    }

    func hear(_ sound: [Float]) {
        guard !sound.isEmpty else { return }
        let loudness = (sound.reduce(0) { $0 + $1 * $1 } / Float(sound.count)).squareRoot()
        loudest = max(loudest, min(1, (20 * log10(Double(max(loudness, 1e-6))) - Self.silence) / Self.range))
    }

    func stop() {
        timer?.invalidate()
    }

    /// The voice becomes two lines of text in the middle of the badge, as in the logo.
    func becomeText(inWidth width: Double) {
        stop()
        let lines = [(y: 15.0, width: 34.0), (y: 9.0, width: 22.0)], left = (width - 34) / 2
        for (index, bar) in bars.enumerated() {
            guard index < lines.count else { bar.opacity = 0; continue }
            bar.backgroundColor = NSColor(red: 0.957, green: 0.953, blue: 0.945, alpha: 1).cgColor
            bar.bounds.size = CGSize(width: lines[index].width, height: Self.thickness)
            bar.position = CGPoint(x: left + lines[index].width / 2, y: lines[index].y)
        }
    }

    /// Adds the newest sound on the right, and moves the rest along.
    private func move() {
        levels.removeFirst()
        levels.append(loudest)
        loudest = 0
        withoutAnimation {
            for (bar, level) in zip(bars, levels) { bar.bounds.size.height = Self.thickness + (Self.highest - Self.thickness) * level }
        }
    }
}

/// An animation makes macOS redraw the screen without a pause. For a whole meeting, that took a quarter of a processor core.
func withoutAnimation(_ change: () -> Void) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    change()
    CATransaction.commit()
}
