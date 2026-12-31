import AppKit
import TomCore

/// The voice from Tom's logo, moving with the sound.
final class VoiceBars {
    private static let spacing = 8.0
    private static let interval = 0.08

    let bars: [CALayer]
    private var levels: [Double]
    private var loudest = 0.0
    private var timer: Timer?

    init(count: Int, startingAt x: Double, in view: NSView) {
        levels = [Double](repeating: 0, count: count)
        bars = (0..<count).map { index in
            let bar = CALayer()
            bar.bounds = CGRect(x: 0, y: 0, width: 4, height: 4)
            bar.position = CGPoint(x: x + Double(index) * Self.spacing, y: view.bounds.midY)
            bar.cornerRadius = 2
            view.layer?.addSublayer(bar)
            return bar
        }
        useChosenColor()
        timer = .scheduledTimer(withTimeInterval: Self.interval, repeats: true) { [weak self] _ in self?.move() }
    }

    func useChosenColor() {
        for bar in bars { bar.backgroundColor = NSColor(Settings().accentColor.color).cgColor }
    }

    func hear(_ sound: [Float]) {
        guard !sound.isEmpty else { return }
        let loudness = (sound.reduce(0) { $0 + $1 * $1 } / Float(sound.count)).squareRoot()
        loudest = max(loudest, min(1, Double(loudness) * 9))
    }

    func stop() {
        timer?.invalidate()
    }

    /// Adds the newest sound on the right, and moves the rest along.
    private func move() {
        levels.removeFirst()
        levels.append(loudest)
        loudest = 0
        for (bar, level) in zip(bars, levels) { bar.bounds.size.height = 4 + 18 * level }
    }
}
