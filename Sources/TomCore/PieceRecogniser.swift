/// Recognises sound while it is still arriving, a piece at a time.
public struct PieceRecogniser {
    private let hear: ([Float]) throws -> [RecognisedWord]
    private var waitingSound: [Float] = []
    private var finishedLength = 0
    private var joiner = SentenceJoiner()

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
        let words = timed(joiner.tidy(try hear(waitingSound)))
        waitingSound = []
        return words
    }

    /// Hears the piece twice: first to find where to cut it, then only the part before the cut. The times that tinyasr
    /// gives are too rough to say which words belong to that part.
    private mutating func recogniseFirstPiece() throws -> [RecognisedWord] {
        let piece = Array(waitingSound.prefix(PieceCutter.longestPiece))
        let cut = PieceCutter.cut(piece, heard: try hear(piece))
        let words = timed(joiner.tidy(try hear(Array(piece.prefix(cut.length))), endingAt: cut))
        waitingSound.removeFirst(cut.length)
        finishedLength += cut.length
        return words
    }

    private func timed(_ words: [RecognisedWord]) -> [RecognisedWord] {
        let start = Double(finishedLength) / Double(PieceCutter.sampleRate)
        return words.map { RecognisedWord($0.text, start: $0.start + start, end: $0.end + start, join: $0.join) }
    }
}
