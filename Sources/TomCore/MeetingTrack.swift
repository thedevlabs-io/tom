/// One side of a meeting. Turns its sound into sentences that know when they were said.
public struct MeetingTrack {
    /// Sound stops arriving while nothing plays or a device changes.
    private static let longestGap = 1.0
    private static let longestPauseInSentence = 1.5

    private let speaker: Speaker
    private let hear: ([Float]) throws -> [RecognisedWord]
    private var pieces: PieceRecogniser
    private var start = 0.0
    private var length = 0

    public init(speaker: Speaker, hear: @escaping ([Float]) throws -> [RecognisedWord]) {
        self.speaker = speaker
        self.hear = hear
        pieces = PieceRecogniser(hear: hear)
    }

    /// `time` is when the sound began, in seconds since the meeting started. Returns the sentences that are final now.
    public mutating func add(_ sound: [Float], at time: Double) throws -> [MeetingLine] {
        var lines: [MeetingLine] = []
        if time - (start + Double(length) / Double(PieceCutter.sampleRate)) > Self.longestGap {
            lines = try finish()
            pieces = PieceRecogniser(hear: hear)
            start = time
            length = 0
        }
        length += sound.count
        return lines + sentences(in: try pieces.add(sound))
    }

    public mutating func finish() throws -> [MeetingLine] {
        sentences(in: try pieces.finish())
    }

    private func sentences(in words: [RecognisedWord]) -> [MeetingLine] {
        var sentences: [[RecognisedWord]] = []
        for word in words {
            let continues = sentences.last?.last.map {
                !$0.endsSentence && word.start - $0.end < Self.longestPauseInSentence
            } ?? false
            if continues { sentences[sentences.count - 1].append(word) } else { sentences.append([word]) }
        }
        return sentences.map { sentence in
            MeetingLine(
                speaker: speaker, start: start + sentence[0].start, end: start + sentence[sentence.count - 1].end,
                text: Transcript.text(of: sentence)
            )
        }
    }
}
