/// One word as tinyasr reports it.
public struct RecognisedWord: Decodable, Equatable {
    public let text: String
    /// True when the word continues the previous one, without a space between them.
    public let join: Bool?

    public init(text: String, join: Bool? = nil) {
        self.text = text
        self.join = join
    }
}

public enum Transcript {
    public static func text(from words: [RecognisedWord]) -> String {
        words.reduce(into: "") { text, word in
            if !text.isEmpty && word.join != true { text += " " }
            text += withoutAbruptEnding(word.text)
        }
    }

    /// When a piece stops right after its last word, tinyasr ends it with "..." in English and ".'" in Tamil.
    private static func withoutAbruptEnding(_ word: String) -> String {
        for ending in ["...", "…", ".'"] where word.hasSuffix(ending) {
            return word.dropLast(ending.count) + "."
        }
        return word
    }
}
