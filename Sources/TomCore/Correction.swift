import Foundation

/// Words that the user replaced in a text. Tom can remember them for the next time.
public struct Correction: Equatable, Sendable {
    public let mistake: String
    public let correction: String

    /// More words than this are a new sentence, not a misheard word.
    private static let longest = 3

    /// The replaced words in a text that the user edited. Words that were only added or removed teach nothing.
    public static func all(from old: String, to new: String) -> [Correction] {
        let before = words(in: old), after = words(in: new)
        var corrections: [Correction] = []
        var (first, second) = (0, 0)
        for (oldIndex, newIndex) in unchanged(before, after) + [(before.count, after.count)] {
            let mistake = before[first..<oldIndex], correction = after[second..<newIndex]
            if (1...longest).contains(mistake.count), (1...longest).contains(correction.count) {
                corrections.append(Correction(mistake: mistake.joined(separator: " "), correction: correction.joined(separator: " ")))
            }
            (first, second) = (oldIndex + 1, newIndex + 1)
        }
        return corrections
    }

    /// The places of the words that stayed, in both texts.
    private static func unchanged(_ first: [String], _ second: [String]) -> [(Int, Int)] {
        var lengths = [[Int]](repeating: [Int](repeating: 0, count: second.count + 1), count: first.count + 1)
        for i in first.indices.reversed() {
            for j in second.indices.reversed() {
                lengths[i][j] = first[i] == second[j] ? lengths[i + 1][j + 1] + 1 : max(lengths[i + 1][j], lengths[i][j + 1])
            }
        }
        var places: [(Int, Int)] = [], (i, j) = (0, 0)
        while i < first.count, j < second.count {
            if first[i] == second[j] {
                places.append((i, j))
                (i, j) = (i + 1, j + 1)
            } else if lengths[i + 1][j] >= lengths[i][j + 1] {
                i += 1
            } else {
                j += 1
            }
        }
        return places
    }

    /// Without the punctuation around them.
    private static func words(in text: String) -> [String] {
        text.split(whereSeparator: \.isWhitespace)
            .map { $0.trimmingCharacters(in: .punctuationCharacters) }
            .filter { !$0.isEmpty }
    }
}
