public enum Language: String, Codable, CaseIterable, Sendable {
    case english = "en"
    case tanglish = "ta"

    public var name: String {
        switch self {
        case .english: "English"
        case .tanglish: "Tanglish"
        }
    }

    /// Text as the user should see it. The Tamil model writes Tamil letters.
    public func readable(_ text: String) -> String {
        switch self {
        case .english: text
        case .tanglish: Tanglish.inEnglishLetters(text)
        }
    }
}
