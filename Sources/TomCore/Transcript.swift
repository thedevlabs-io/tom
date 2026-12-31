/// One word as tinyasr reports it, with times in seconds.
public struct RecognisedWord: Decodable, Equatable {
    public let text: String
    public let start: Double
    public let end: Double
    /// True when the word continues the previous one, without a space between them.
    public let join: Bool?

    public init(_ text: String, start: Double = 0, end: Double = 0, join: Bool? = nil) {
        self.text = text
        self.start = start
        self.end = end
        self.join = join
    }

    var endsSentence: Bool {
        let ending = text.hasSuffix("'") ? text.dropLast() : text[...]
        return !ending.hasSuffix("...") && ".?!".contains { ending.last == $0 }
    }
}

/// The text of one dictation, put together from pieces.
public struct Transcript {
    public private(set) var text = ""
    private var isInsideSentence = false
    private var wordHeardNext: String?

    public init() {}

    /// Adds the next piece, and the cut that ends it unless it is the last one.
    public mutating func add(_ piece: [RecognisedWord], endingAt cut: PieceCutter.Cut? = nil) {
        guard !piece.isEmpty else { return }
        var words = piece.map { Self.withoutAbruptEnding($0.text) }
        if isInsideSentence { words[0] = continuingSentence(words[0]) }
        isInsideSentence = cut?.isInsideSentence == true
        wordHeardNext = cut?.nextWord?.text
        if isInsideSentence, words[words.count - 1].hasSuffix(".") { words[words.count - 1].removeLast() }

        for (word, isJoined) in zip(words, piece.map { $0.join == true }) {
            if !text.isEmpty && !isJoined { text += " " }
            text += word
        }
    }

    /// tinyasr starts every piece with a capital. Inside a sentence, only a name or "I" keeps it.
    private func continuingSentence(_ word: String) -> String {
        let hadCapital = wordHeardNext?.first?.isUppercase == true
        guard !hadCapital, word != "I", !word.hasPrefix("I'") else { return word }
        return word.prefix(1).lowercased() + word.dropFirst()
    }

    /// When a piece stops right after its last word, tinyasr ends it with "..." in English and ".'" or "?'" in Tamil.
    private static func withoutAbruptEnding(_ word: String) -> String {
        for (ending, replacement) in [("...", "."), ("…", "."), (".'", "."), ("?'", "?"), ("!'", "!")]
        where word.hasSuffix(ending) {
            return word.dropLast(ending.count) + replacement
        }
        return word
    }
}
