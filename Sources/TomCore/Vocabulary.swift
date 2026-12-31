import Foundation

/// A word or name that Tom should know, and how Tom has got it wrong before.
public struct VocabularyWord: Codable, Equatable, Identifiable, Sendable {
    public let id: UUID
    public var text: String
    public var mistakes: [String]
    /// Whether it is also an ordinary word, such as Will or IT. Then Tom must not change the capitals of every "will".
    public var isOrdinary: Bool

    public init(id: UUID = UUID(), _ text: String, insteadOf mistakes: [String] = [], isOrdinary: Bool = false) {
        self.id = id
        self.text = text
        self.mistakes = mistakes
        self.isOrdinary = isOrdinary
    }

    /// The first files didn't say whether a word is ordinary. Then Tom only corrects its mistakes.
    public init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            id: try values.decode(UUID.self, forKey: .id), try values.decode(String.self, forKey: .text),
            insteadOf: try values.decode([String].self, forKey: .mistakes),
            isOrdinary: try values.decodeIfPresent(Bool.self, forKey: .isOrdinary) ?? true
        )
    }
}

public struct Vocabulary: Equatable, Sendable {
    public private(set) var words: [VocabularyWord]
    /// The right word for each mistake, which is in lower case and has single spaces.
    private let corrections: [String: String]
    private let mistakes: NSRegularExpression?

    public init(_ words: [VocabularyWord] = []) {
        self.words = words
        // The newest word comes last, so that it wins.
        let pairs = words.reversed().flatMap { word in
            (word.isOrdinary ? [] : [(word.text, word.text)]) + word.mistakes.map { ($0, word.text) }
        }
        corrections = Dictionary(pairs.map { (Self.key($0.0), $0.1) }, uniquingKeysWith: { $1 })
        // Every word is looked for, also an ordinary one that stays as it is. Otherwise its mistake would be found inside it:
        // "Dev Labs" in "The Dev Labs".
        mistakes = Self.expression(finding: Set(corrections.keys).union(words.map { Self.key($0.text) }).filter { !$0.isEmpty })
    }

    /// Adds the mistakes to the word if it is there already. A text is either a word or a mistake, and the newest answer
    /// counts: if a word turns out to be a mistake, its own mistakes now belong to the new word.
    public mutating func add(_ text: String, insteadOf mistakes: [String], isOrdinary: Bool = false) {
        let text = Self.tidy(text), mistakes = mistakes.map(Self.tidy).filter { !$0.isEmpty }
        guard !text.isEmpty else { return }
        let keys = Set((mistakes + [text]).map(Self.key)), replaced = words.filter { keys.contains(Self.key($0.text)) }
        // If the user turns an answer around, the word itself was a mistake until now.
        let known = replaced.flatMap { word in word.mistakes.filter { Self.key(word.text) == Self.key(text) || Self.key($0) != Self.key(text) } }
        var all: [String] = []
        for mistake in known + mistakes where !all.contains(where: { Self.key($0) == Self.key(mistake) }) {
            all.append(mistake)
        }
        let others = words.filter { !keys.contains(Self.key($0.text)) }.map { word in
            var word = word
            word.mistakes.removeAll { keys.contains(Self.key($0)) }
            return word
        }
        let id = replaced.first { Self.key($0.text) == Self.key(text) }?.id ?? UUID()
        self = Vocabulary([VocabularyWord(id: id, text, insteadOf: all, isOrdinary: isOrdinary)] + others)
    }

    public mutating func remove(_ id: VocabularyWord.ID) {
        self = Vocabulary(words.filter { $0.id != id })
    }

    /// Replaces the mistakes, and writes the words themselves with the right capitals. It goes through the text only once:
    /// otherwise "The Dev Labs" instead of "Dev Labs" would turn into "The The Dev Labs".
    public func corrected(_ text: String) -> String {
        guard let mistakes else { return text }
        let result = NSMutableString(string: text)
        for match in mistakes.matches(in: text, range: NSRange(text.startIndex..., in: text)).reversed() {
            let found = result.substring(with: match.range)
            guard let correction = corrections[Self.key(found)] else { continue }
            result.replaceCharacters(in: match.range, with: Self.capitalised(correction, like: found))
        }
        return result as String
    }

    public static func == (first: Vocabulary, second: Vocabulary) -> Bool { first.words == second.words }

    /// Finds whole words only, whatever their capitals and the spaces between them. Of two that start at the same place, the
    /// longer one wins.
    private static func expression(finding mistakes: [String]) -> NSRegularExpression? {
        guard !mistakes.isEmpty else { return nil }
        let patterns = mistakes.sorted { $0.count > $1.count }.map { mistake in
            mistake.split(separator: " ").map { NSRegularExpression.escapedPattern(for: String($0)) }.joined(separator: "\\s+")
        }
        let letter = "[\\p{L}\\p{M}\\p{N}]"
        return try? NSRegularExpression(
            pattern: "(?<!\(letter))(?:\(patterns.joined(separator: "|")))(?!\(letter))", options: .caseInsensitive)
    }

    /// Keeps the capital at the start of a sentence. A name brings its own capitals.
    private static func capitalised(_ correction: String, like found: String) -> String {
        guard found.first?.isUppercase == true, !correction.contains(where: \.isUppercase) else { return correction }
        return correction.prefix(1).uppercased() + correction.dropFirst()
    }

    private static func key(_ text: String) -> String { tidy(text).lowercased() }

    private static func tidy(_ text: String) -> String {
        text.split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }
}

/// Where the vocabulary is kept.
public struct VocabularyStore: Sendable {
    public static let standard = VocabularyStore(folder: Storage.folder)

    private let folder: URL
    private var file: URL { folder.appending(path: "vocabulary.json") }
    private var damagedFile: URL { folder.appending(path: "vocabulary (damaged).json") }

    public init(folder: URL) {
        self.folder = folder
    }

    public func load() throws -> Vocabulary {
        guard FileManager.default.fileExists(atPath: file.path) else { return Vocabulary() }
        return Vocabulary(try JSONDecoder().decode([VocabularyWord].self, from: Data(contentsOf: file)))
    }

    /// Keeps a file that Tom can't read, so that the next word doesn't overwrite it.
    public func setDamagedFileAside() {
        _ = try? FileManager.default.replaceItemAt(damagedFile, withItemAt: file)
    }

    public func save(_ words: [VocabularyWord]) throws {
        try Storage.locked(folder) { try JSONEncoder().encode(words).write(to: file, options: .atomic) }
    }
}
