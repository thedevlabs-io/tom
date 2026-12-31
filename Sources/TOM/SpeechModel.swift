import TomCore

extension Language {
    var modelFile: String {
        switch self {
        case .english: "en-ru-uk.tzf"
        case .tanglish: "ta-te-kn-ml.tzf"
        }
    }

    /// Words for tinyasr to lean towards when the sound is close. In a test with a synthetic voice, it wrote 15 of
    /// these 32 correctly inside Tamil sentences, against 5 without the hints.
    var hints: [String] {
        switch self {
        case .english: []
        case .tanglish: [
            "server", "deploy", "merge", "branch", "pull request", "commit", "build", "bug", "error", "logs",
            "update", "download", "upload", "website", "login", "password", "project", "schedule", "database",
            "staging", "production", "dashboard", "demo", "deck", "slides", "laptop", "payment", "invoice",
            "client", "call", "review",
        ]
        }
    }
}
