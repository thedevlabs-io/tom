/// One word as a model reports it, with times in seconds.
public struct RecognisedWord: Codable, Equatable, Sendable {
    public var text: String
    public var start: Double
    public var end: Double
    /// True when the word continues the previous one, without a space between them.
    public let join: Bool?

    public init(_ text: String, start: Double = 0, end: Double = 0, join: Bool? = nil) {
        self.text = text
        self.start = start
        self.end = end
        self.join = join
    }

    /// Without capitals and punctuation, to compare it with others.
    var letters: String { text.lowercased().filter { $0.isLetter || $0.isNumber } }

    var endsSentence: Bool {
        let ending = text.hasSuffix("'") ? text.dropLast() : text[...]
        return !ending.hasSuffix("...") && ".?!".contains { ending.last == $0 }
    }
}

public enum Transcript {
    /// Whether one text says clearly more than another. A digit takes as long to say as a word. Every word counts once,
    /// because a model that is stuck writes the same ones again and again.
    public static func saysMore(_ first: [RecognisedWord], than second: [RecognisedWord]) -> Bool {
        func amount(_ words: [RecognisedWord]) -> Int {
            Set(words.map(\.letters)).reduce(0) { $0 + $1.reduce(0) { $0 + ($1.isNumber ? 5 : 1) } }
        }
        return 4 * amount(first) > 5 * amount(second)
    }

    public static func text(of words: some Sequence<RecognisedWord>) -> String {
        words.reduce(into: "") { text, word in
            if !text.isEmpty && word.join != true { text += " " }
            text += word.text
        }
    }
}

/// Tidies the words of each piece, so that sentences read on across a cut.
struct SentenceJoiner {
    private var isInsideSentence = false
    private var wordHeardNext: String?

    /// `cut` is what ends the piece. The last piece has none.
    mutating func tidy(_ piece: [RecognisedWord], endingAt cut: PieceCutter.Cut? = nil) -> [RecognisedWord] {
        guard !piece.isEmpty else { return [] }
        var words = piece
        for index in words.indices { words[index].text = Self.withoutAbruptEnding(words[index].text) }
        words[0].text = isInsideSentence ? continuingSentence(words[0].text) : Self.startingSentence(words[0].text)
        // With no word after the cut, the pause was still going on, and a long pause makes the first hearing unsure.
        let endedInPause = cut?.nextWord == nil && piece[piece.count - 1].endsSentence
        isInsideSentence = cut?.isInsideSentence == true && !endedInPause
        wordHeardNext = cut?.nextWord?.text
        if isInsideSentence, words[words.count - 1].text.hasSuffix(".") { words[words.count - 1].text.removeLast() }
        return words
    }

    /// tinyasr starts every piece with a capital. Inside a sentence, only a name, an abbreviation or "I" keeps it.
    private func continuingSentence(_ word: String) -> String {
        let hadCapital = wordHeardNext?.first?.isUppercase == true
        let isAbbreviation = word.dropFirst().contains(where: \.isUppercase)
        guard !hadCapital, !isAbbreviation, word != "I", !word.hasPrefix("I'") else { return word }
        return word.prefix(1).lowercased() + word.dropFirst()
    }

    /// Whisper sometimes starts a piece with a small letter.
    private static func startingSentence(_ word: String) -> String {
        guard word == word.lowercased() else { return word }
        return word.prefix(1).uppercased() + word.dropFirst()
    }

    /// When a piece stops right after its last word, tinyasr ends it with "..." in English and ".'" or "?'" in Tamil.
    private static func withoutAbruptEnding(_ word: String) -> String {
        for (ending, replacement) in [("...", "."), ("…", "."), (".'.", "."), (".'", "."), ("?'", "?"), ("!'", "!")]
        where word.hasSuffix(ending) {
            return word.dropLast(ending.count) + replacement
        }
        return word
    }
}
