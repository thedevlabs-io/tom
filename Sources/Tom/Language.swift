import Carbon.HIToolbox
import TomCore

enum Language: String, CaseIterable {
    case english = "en"
    case tanglish = "ta"

    var name: String {
        switch self {
        case .english: "English"
        case .tanglish: "Tanglish"
        }
    }

    var modelFile: String {
        switch self {
        case .english: "en-ru-uk.tzf"
        case .tanglish: "ta-te-kn-ml.tzf"
        }
    }

    /// Pressed together with Control and Shift.
    var shortcutKey: Int {
        switch self {
        case .english: kVK_Space
        case .tanglish: kVK_ANSI_T
        }
    }

    var shortcutName: String {
        switch self {
        case .english: "⌃⇧Space"
        case .tanglish: "⌃⇧T"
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

    func text(from words: [RecognisedWord]) -> String {
        let text = Transcript.text(from: words)
        switch self {
        case .english: return text
        case .tanglish: return Tanglish.inEnglishLetters(text)
        }
    }
}
