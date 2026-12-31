/// Decides where to cut a long recording. The recogniser's memory use grows with the length of what it is given.
public enum PieceCutter {
    public struct Cut: Equatable {
        /// How many samples come before the cut.
        public let length: Int
        public let isInsideSentence: Bool
        /// The first word after the cut, if one was heard.
        public let nextWord: RecognisedWord?

        public init(length: Int, isInsideSentence: Bool, nextWord: RecognisedWord?) {
            self.length = length
            self.isInsideSentence = isInsideSentence
            self.nextWord = nextWord
        }
    }

    public static let sampleRate = 16_000
    public static let longestPiece = 10 * sampleRate

    /// Cutting off less than this would mean hearing the rest of the piece again too often.
    private static let shortestPiece = 3 * sampleRate
    private static let shortestPieceInsideSentence = 6 * sampleRate
    private static let pause = sampleRate / 5
    private static let step = sampleRate / 20

    /// Cuts a piece of the longest length after its last whole sentence, so that the recogniser gets each sentence in
    /// one go. Without a whole sentence, it cuts at the quietest moment near the end.
    public static func cut(_ piece: [Float], heard words: [RecognisedWord]) -> Cut {
        if let gap = lastGapBetweenSentences(in: words) {
            return Cut(length: quietestMoment(of: piece, in: gap), isInsideSentence: false, nextWord: nil)
        }
        let length = quietestMoment(of: piece, in: shortestPieceInsideSentence..<longestPiece)
        let wordsBefore = words.prefix { sample(at: $0.start) < length }
        return Cut(
            length: length,
            isInsideSentence: wordsBefore.last.map { !$0.endsSentence } ?? false,
            nextWord: words.dropFirst(wordsBefore.count).first
        )
    }

    private static func lastGapBetweenSentences(in words: [RecognisedWord]) -> Range<Int>? {
        zip(words, words.dropFirst())
            .filter { word, _ in word.endsSentence }
            .map { word, next in (start: max(sample(at: word.end), shortestPiece), end: sample(at: next.start)) }
            .last { $0.end - $0.start >= pause }
            .map { $0.start..<$0.end }
    }

    private static func quietestMoment(of piece: [Float], in range: Range<Int>) -> Int {
        let starts = stride(from: range.lowerBound, through: range.upperBound - pause, by: step)
        let quietest = starts.min { loudness(of: piece, at: $0) < loudness(of: piece, at: $1) }
        return (quietest ?? range.lowerBound) + pause / 2
    }

    private static func loudness(of piece: [Float], at start: Int) -> Float {
        piece[start..<start + pause].reduce(0) { $0 + $1 * $1 }
    }

    private static func sample(at seconds: Double) -> Int {
        min(Int(seconds * Double(sampleRate)), longestPiece)
    }
}
