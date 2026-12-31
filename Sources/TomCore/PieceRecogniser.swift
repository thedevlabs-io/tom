/// Recognises sound while it is still arriving, a piece at a time.
public struct PieceRecogniser {
    private let hear: ([Float]) throws -> [RecognisedWord]
    private var waitingSound: [Float] = []
    private var finishedLength = 0
    private var joiner = SentenceJoiner()
    /// What the first hearing of the last cut piece found after the cut.
    private var wordsAfterCut: [RecognisedWord] = []
    /// Words of the last piece that only its first hearing found. Its times are rough, so some may come again after the cut.
    private var uncertainWords: [RecognisedWord] = []

    /// `hear` recognises one piece of sound.
    public init(hear: @escaping ([Float]) throws -> [RecognisedWord]) {
        self.hear = hear
    }

    /// Returns the words that are final now, timed from the first sound.
    public mutating func add(_ sound: [Float]) throws -> [RecognisedWord] {
        waitingSound += sound
        var words: [RecognisedWord] = []
        while waitingSound.count > PieceCutter.longestPiece { words += try recogniseFirstPiece() }
        return words
    }

    public mutating func finish() throws -> [RecognisedWord] {
        // A short, quiet ending can go unnoticed on its own, although it was heard together with what came before.
        let heard = withoutRepetition(try hear(waitingSound))
        let words = timed(joiner.tidy(heard.isEmpty ? wordsAfterCut : heard))
        waitingSound = []
        return words
    }

    /// Hears the piece twice: first to find where to cut it, then only the part before the cut. The times that tinyasr
    /// gives are too rough to say which words belong to that part, so they only count when the second hearing missed some.
    private mutating func recogniseFirstPiece() throws -> [RecognisedWord] {
        let piece = Array(waitingSound.prefix(PieceCutter.longestPiece))
        let heard = try hear(piece)
        let cut = PieceCutter.cut(piece, heard: heard)
        let cutTime = Double(cut.length) / Double(PieceCutter.sampleRate)
        wordsAfterCut = heard.filter { $0.start >= cutTime }
            .map { RecognisedWord($0.text, start: $0.start - cutTime, end: $0.end - cutTime, join: $0.join) }
        let again = try hear(Array(piece.prefix(cut.length))), known = heard.filter { $0.end <= cutTime }
        let isUncertain = Transcript.saysMore(known, than: again), before = withoutRepetition(isUncertain ? known : again)
        if isUncertain { uncertainWords = before }
        // Some models only guess their times. With as many words before the cut as in the whole piece, none came after it.
        if before.count >= heard.count { wordsAfterCut = [] }
        let words = timed(joiner.tidy(before, endingAt: cut))
        waitingSound.removeFirst(cut.length)
        finishedLength += cut.length
        return words
    }

    private mutating func withoutRepetition(_ words: [RecognisedWord]) -> [RecognisedWord] {
        let last = uncertainWords.map(\.letters), next = words.map(\.letters)
        uncertainWords = []
        let count = stride(from: min(last.count, next.count), through: 2, by: -1).first { last.suffix($0) == next.prefix($0) }
        return Array(words.dropFirst(count ?? 0))
    }

    private func timed(_ words: [RecognisedWord]) -> [RecognisedWord] {
        let start = Double(finishedLength) / Double(PieceCutter.sampleRate)
        return words.map { RecognisedWord($0.text, start: $0.start + start, end: $0.end + start, join: $0.join) }
    }
}
