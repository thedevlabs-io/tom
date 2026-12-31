/// Finds where to cut a long recording. The recogniser's memory use grows with the length of what it is given.
public enum PieceCutter {
    public static let sampleRate = 16_000
    public static let longestPiece = 10 * sampleRate

    private static let shortestPiece = 6 * sampleRate
    private static let quietStretch = sampleRate / 5
    private static let step = sampleRate / 20

    /// How many samples the next piece should have, or nil while everything still fits in one piece.
    public static func lengthOfNextPiece(in samples: [Float]) -> Int? {
        guard samples.count > longestPiece else { return nil }
        let quietest = stride(from: shortestPiece, through: longestPiece - quietStretch, by: step)
            .map { (start: $0, loudness: loudness(of: samples[$0..<$0 + quietStretch])) }
            .min { $0.loudness < $1.loudness }
        return quietest.map { $0.start + quietStretch / 2 }
    }

    private static func loudness(of samples: ArraySlice<Float>) -> Float {
        samples.reduce(0) { $0 + $1 * $1 }
    }
}
