import Foundation

public struct Meeting: Codable, Identifiable, Equatable, Sendable {
    public let id: UUID
    public var title: String
    public let start: Date
    public let language: Language

    public init(id: UUID = UUID(), title: String, start: Date = .now, language: Language) {
        self.id = id
        self.title = title
        self.start = start
        self.language = language
    }
}

public enum Speaker: String, Codable, CaseIterable, Sendable {
    /// Whoever speaks into this Mac's microphone.
    case you
    /// Everyone the Mac plays.
    case others

    public var name: String {
        switch self {
        case .you: "You"
        case .others: "Others"
        }
    }
}

/// A sentence, with times in seconds since the meeting started. The text is as tinyasr wrote it.
public struct MeetingLine: Codable, Equatable, Sendable {
    public let speaker: Speaker
    public let start: Double
    public let end: Double
    public let text: String

    public init(speaker: Speaker, start: Double, end: Double, text: String) {
        self.speaker = speaker
        self.start = start
        self.end = end
        self.text = text
    }
}
