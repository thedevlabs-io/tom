import TomCore

extension Language {
    /// Words for tinyasr to lean towards when the sound is close. It takes up to 32.
    ///
    /// In English these are the user's own, the newest first. In Tamil sentences the user's words gained nothing from it,
    /// so there it stays with common English words. With a synthetic voice, it wrote 17 of those correctly, against 5
    /// without the hints.
    func hints(from vocabulary: Vocabulary) -> [String] {
        switch self {
        case .english: vocabulary.words.prefix(32).map(\.text)
        case .tanglish: [
            "server", "deploy", "merge", "branch", "pull request", "commit", "build", "bug", "error", "logs",
            "update", "download", "upload", "website", "login", "password", "project", "schedule", "database",
            "staging", "production", "dashboard", "demo", "deck", "slides", "laptop", "payment", "invoice",
            "client", "call", "review",
        ]
        }
    }

    /// How far tinyasr leans towards the hints. More than this, and it writes words that nobody said. In an English test
    /// with 25 names and words in the vocabulary, Tom wrote 99 of 125 correctly, against 50 without. Ordinary speech stayed as
    /// accurate.
    var lean: Float {
        switch self {
        case .english: 2.5
        case .tanglish: 1.3
        }
    }
}
