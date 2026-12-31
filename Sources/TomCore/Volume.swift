import Foundation

/// Makes quiet speech as loud as tinyasr needs it. Someone far from the microphone would otherwise get many wrong words.
public enum Volume {
    private static let frame = PieceCutter.sampleRate / 20
    /// The loudest moments tell how loud the speech is, but a single knock on the table must not count.
    private static let loudFrames = 5
    private static let wanted: Float = 0.3
    /// More would turn the noise of a silent room into something like speech.
    private static let mostGain: Float = 30

    public static func raised(_ samples: [Float]) -> [Float] {
        let levels = stride(from: 0, to: samples.count, by: frame).map { start in
            let part = samples[start..<min(start + frame, samples.count)]
            return (part.reduce(0) { $0 + $1 * $1 } / Float(part.count)).squareRoot()
        }
        guard let level = levels.sorted(by: >).prefix(loudFrames).last, level > 0, level < wanted else { return samples }
        let gain = min(wanted / level, mostGain)
        return samples.map { $0 * gain }
    }
}
