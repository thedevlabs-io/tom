import Foundation

/// What one side said without the other side coming in.
public struct MeetingParagraph: Equatable, Identifiable, Sendable {
    public let speaker: Speaker
    public let start: Double
    public let text: String

    public var id: String { "\(speaker.rawValue) \(start)" }

    /// For example "1:02:09", since the meeting started.
    public var time: String {
        Duration.seconds(start).formatted(.time(pattern: start < 3600 ? .minuteSecond : .hourMinuteSecond))
    }
}

public enum MeetingText {
    private static let longestPause = 5.0
    private static let longestParagraph = 600
    private static let echoReach = 3.0
    private static let fewestEchoWords = 3
    private static let echoShare = 0.6

    public static func paragraphs(from lines: [MeetingLine], in language: Language) -> [MeetingParagraph] {
        var groups: [[MeetingLine]] = []
        for line in withoutEchoes(lines).sorted(by: { $0.start < $1.start }) {
            if let group = groups.last, continues(group, with: line) {
                groups[groups.count - 1].append(line)
            } else {
                groups.append([line])
            }
        }
        return groups.map { group in
            let text = language.readable(group.map(\.text).joined(separator: " "))
            return MeetingParagraph(speaker: group[0].speaker, start: group[0].start, text: text)
        }
    }

    /// The whole meeting as text to copy or save.
    public static func plainText(of meeting: Meeting, _ paragraphs: [MeetingParagraph]) -> String {
        let heading = "\(meeting.title)\n\(meeting.start.formatted(date: .numeric, time: .shortened))"
        return ([heading] + paragraphs.map { "[\($0.time)] \($0.speaker.name): \($0.text)" }).joined(separator: "\n\n") + "\n"
    }

    private static func continues(_ group: [MeetingLine], with line: MeetingLine) -> Bool {
        guard let last = group.last else { return false }
        return last.speaker == line.speaker && line.start - last.end < longestPause
            && group.reduce(0) { $0 + $1.text.count } < longestParagraph
    }

    /// Without headphones, the microphone also hears what the Mac plays. Those lines would appear twice.
    private static func withoutEchoes(_ lines: [MeetingLine]) -> [MeetingLine] {
        let others = lines.filter { $0.speaker == .others }
        return lines.filter { line in
            guard line.speaker == .you else { return true }
            let nearby = others.filter { $0.start < line.end + echoReach && $0.end > line.start - echoReach }
            return !isEcho(words(in: line.text), of: Set(nearby.flatMap { words(in: $0.text) }))
        }
    }

    private static func isEcho(_ words: [String], of played: Set<String>) -> Bool {
        words.count >= fewestEchoWords && Double(words.filter(played.contains).count) >= echoShare * Double(words.count)
    }

    private static func words(in text: String) -> [String] {
        text.lowercased().split { !$0.isLetter && !$0.isNumber && $0 != "'" }.map(String.init)
    }
}
