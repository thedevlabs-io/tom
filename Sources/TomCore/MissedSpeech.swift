/// Notices when a model left out something that was said. Some skip a whole sentence without reporting an error.
public enum MissedSpeech {
    /// So many seconds of speech without a word, which is almost never a pause.
    private static let longestGap = 1.5
    /// In a second of speech. Even slow speakers say about two.
    private static let fewestWords = 1.3
    /// A single slow word can take this long.
    private static let shortestSpeech = 2.0

    /// `speech` is when somebody speaks, in seconds.
    public static func isLikely(in words: [RecognisedWord], during speech: [Range<Double>]) -> Bool {
        let duration = length(of: speech, from: 0, to: .infinity)
        if duration >= shortestSpeech, Double(words.count) < fewestWords * duration { return true }
        return zip([0] + words.map(\.end), words.map(\.start) + [.infinity]).contains { end, nextStart in
            length(of: speech, from: end, to: nextStart) >= longestGap
        }
    }

    private static func length(of speech: [Range<Double>], from start: Double, to end: Double) -> Double {
        speech.reduce(0) { $0 + max(0, min($1.upperBound, end) - max($1.lowerBound, start)) }
    }
}
