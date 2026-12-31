import Foundation

/// A word or name that Tom should know, and how Tom has got it wrong before.
public struct VocabularyWord: Codable, Equatable, Identifiable, Sendable {
    public let id: UUID
    public var text: String
    public var mistakes: [String]

    public init(id: UUID = UUID(), _ text: String, insteadOf mistakes: [String] = []) {
        self.id = id
        self.text = text
        self.mistakes = mistakes
    }
}

public struct Vocabulary: Equatable, Sendable {
    public private(set) var words: [VocabularyWord]
    private var replacements: [Replacement]

    public init(_ words: [VocabularyWord] = []) {
        self.words = words
        // Longer mistakes first, so that "open bored" wins over "open".
        replacements = words.flatMap { word in ([word.text] + word.mistakes).compactMap { Replacement($0, with: word.text) } }
            .sorted { $0.length > $1.length }
    }

    /// Adds the mistakes to the word if it is there already.
    public mutating func add(_ text: String, insteadOf mistakes: [String]) {
        let text = Self.tidy(text), known = words.first { $0.text.lowercased() == text.lowercased() }
        guard !text.isEmpty else { return }
        var all = known?.mistakes ?? []
        for mistake in mistakes.map(Self.tidy) where !mistake.isEmpty && !all.contains(where: { $0.lowercased() == mistake.lowercased() }) {
            all.append(mistake)
        }
        let others = words.filter { $0.id != known?.id }
        self = Vocabulary([VocabularyWord(id: known?.id ?? UUID(), text, insteadOf: all)] + others)
    }

    public mutating func remove(_ id: VocabularyWord.ID) {
        self = Vocabulary(words.filter { $0.id != id })
    }

    private static func tidy(_ text: String) -> String {
        text.split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    /// Replaces the mistakes, and writes the words themselves with the right capitals.
    public func corrected(_ text: String) -> String {
        replacements.reduce(text) { $1.apply(to: $0) }
    }

    public static func == (first: Vocabulary, second: Vocabulary) -> Bool { first.words == second.words }

    private struct Replacement: Sendable {
        let length: Int
        private let mistake: NSRegularExpression
        private let correction: String

        /// Finds whole words only, whatever their capitals and the spaces between them.
        init?(_ mistake: String, with correction: String) {
            let parts = mistake.split(whereSeparator: \.isWhitespace).map { NSRegularExpression.escapedPattern(for: String($0)) }
            guard !parts.isEmpty, let expression = try? NSRegularExpression(
                pattern: "(?<![\\p{L}\\p{M}\\p{N}])" + parts.joined(separator: "\\s+") + "(?![\\p{L}\\p{M}\\p{N}])",
                options: .caseInsensitive
            ) else { return nil }
            self.mistake = expression
            self.correction = correction
            length = mistake.count
        }

        func apply(to text: String) -> String {
            let result = NSMutableString(string: text)
            for match in mistake.matches(in: text, range: NSRange(text.startIndex..., in: text)).reversed() {
                let found = result.substring(with: match.range)
                result.replaceCharacters(in: match.range, with: capitalised(like: found))
            }
            return result as String
        }

        /// Keeps the capital at the start of a sentence. A name brings its own capitals.
        private func capitalised(like found: String) -> String {
            guard found.first?.isUppercase == true, !correction.contains(where: \.isUppercase) else { return correction }
            return correction.prefix(1).uppercased() + correction.dropFirst()
        }
    }
}

/// Where the vocabulary is kept.
public struct VocabularyStore: Sendable {
    public static let standard = VocabularyStore(folder: Storage.folder)

    private let folder: URL
    private var file: URL { folder.appending(path: "vocabulary.json") }

    public init(folder: URL) {
        self.folder = folder
    }

    public func load() throws -> Vocabulary {
        guard FileManager.default.fileExists(atPath: file.path) else { return Vocabulary() }
        return Vocabulary(try JSONDecoder().decode([VocabularyWord].self, from: Data(contentsOf: file)))
    }

    public func save(_ words: [VocabularyWord]) throws {
        try Storage.locked(folder) { try JSONEncoder().encode(words).write(to: file, options: .atomic) }
    }
}
