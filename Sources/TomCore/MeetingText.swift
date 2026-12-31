import Foundation

/// What one side said without the other side coming in.
public struct MeetingParagraph: Equatable, Identifiable, Sendable {
    public let speaker: Speaker
    public let start: Double
    /// When its last sentence started.
    let lastStart: Double
    let end: Double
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
    /// The two sides time their words slightly differently.
    private static let timingError = 0.5
    private static let echoShare = 0.6

    public static func paragraphs(
        from lines: [MeetingLine], edits: [MeetingEdit] = [], in language: Language, vocabulary: Vocabulary = Vocabulary()
    ) -> [MeetingParagraph] {
        let heard = withoutEchoes(lines).filter { line in !edits.contains { $0.covers(line.speaker, at: line.start) } }
        let parts = heard.map(Part.init) + edits.filter { !$0.text.isEmpty }.map(Part.init)
        var groups: [[Part]] = []
        for part in parts.sorted(by: { $0.start < $1.start }) {
            if let group = groups.last, continues(group, with: part) {
                groups[groups.count - 1].append(part)
            } else {
                groups.append([part])
            }
        }
        return groups.map { group in
            let last = group[group.count - 1]
            return MeetingParagraph(
                speaker: last.speaker, start: group[0].start, lastStart: last.lastStart, end: last.end,
                text: text(of: group) { vocabulary.corrected(language.readable($0)) }
            )
        }
    }

    /// A sentence that Tom heard, or a text that the user wrote.
    private struct Part {
        let speaker: Speaker
        let start: Double
        let lastStart: Double
        let end: Double
        let text: String
        let isEdited: Bool

        init(_ line: MeetingLine) {
            (speaker, start, lastStart, end) = (line.speaker, line.start, line.start, line.end)
            (text, isEdited) = (line.text, false)
        }

        init(_ edit: MeetingEdit) {
            (speaker, start, lastStart, end) = (edit.speaker, edit.start, edit.lastStart, edit.end)
            (text, isEdited) = (edit.text, true)
        }
    }

    /// What the user wrote stays exactly as it is.
    private static func text(of group: [Part], readable: (String) -> String) -> String {
        let runs = group.reduce(into: [(text: String, isEdited: Bool)]()) { runs, part in
            if let last = runs.last, !last.isEdited, !part.isEdited {
                runs[runs.count - 1].text += " " + part.text
            } else {
                runs.append((part.text, part.isEdited))
            }
        }
        return runs.map { $0.isEdited ? $0.text : readable($0.text) }.joined(separator: " ")
    }

    /// The whole meeting as text to copy or save.
    public static func plainText(of meeting: Meeting, _ paragraphs: [MeetingParagraph]) -> String {
        let heading = "\(meeting.title)\n\(meeting.start.formatted(date: .numeric, time: .shortened))"
        return ([heading] + paragraphs.map { "[\($0.time)] \($0.speaker.name): \($0.text)" }).joined(separator: "\n\n") + "\n"
    }

    private static func continues(_ group: [Part], with line: Part) -> Bool {
        guard let last = group.last else { return false }
        return last.speaker == line.speaker && line.start - last.end < longestPause
            && group.reduce(0) { $0 + $1.text.count } < longestParagraph
    }

    /// Without headphones, the microphone also hears what the Mac plays. Those lines would appear twice.
    private static func withoutEchoes(_ lines: [MeetingLine]) -> [MeetingLine] {
        let others = lines.filter { $0.speaker == .others }.sorted { $0.start < $1.start }
        return lines.filter { line in
            guard line.speaker == .you else { return true }
            let heard = words(in: line.text), played = others.filter { overlaps($0, line) }.flatMap { words(in: $0.text) }
            return heard.isEmpty || Double(sharedWords(heard, played)) < echoShare * Double(heard.count)
                || !isCovered(line, by: others)
        }
    }

    private static func overlaps(_ first: MeetingLine, _ second: MeetingLine) -> Bool {
        first.start - timingError < second.end && first.end + timingError > second.start
    }

    /// An echo comes while the others speak. A reply that repeats their words comes after, sometimes at once.
    private static func isCovered(_ line: MeetingLine, by others: [MeetingLine]) -> Bool {
        let covered = others.reduce(0.0) { sum, other in
            sum + max(0, min(line.end, other.end) - max(line.start, other.start - timingError))
        }
        return covered >= 0.5 * max(line.end - line.start, 0.1)
    }

    /// How many words appear in both, in the same order.
    private static func sharedWords(_ first: [String], _ second: [String]) -> Int {
        var row = [Int](repeating: 0, count: second.count + 1)
        for word in first {
            var diagonal = 0
            for (index, other) in second.enumerated() {
                let above = row[index + 1]
                row[index + 1] = word == other ? diagonal + 1 : max(above, row[index])
                diagonal = above
            }
        }
        return row[second.count]
    }

    private static func words(in text: String) -> [String] {
        text.lowercased().split { !$0.isLetter && !$0.isNumber && $0 != "'" }.map(String.init)
    }
}
