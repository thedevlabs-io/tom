import Foundation

/// Writes Tamil the way people type it in English letters, so "ஆயிடுச்சு" becomes "aayiduchu".
public enum Tanglish {
    public static func inEnglishLetters(_ text: String) -> String {
        let runs = runs(in: text.precomposedStringWithCanonicalMapping)
        let converted = runs.indices.map { index in
            guard isTamil(runs[index]) else { return runs[index] }
            if let spelling = KnownWords.spelling(of: runs[index]) { return spelling }
            let nextWord = index + 2 < runs.count && runs[index + 1] == " " ? runs[index + 2] : nil
            return TamilSpelling.english(for: withoutLink(runs[index], to: nextWord))
        }
        return startingSentencesWithCapitals(converted.joined())
    }

    /// Splits the text into stretches that are entirely Tamil or entirely something else.
    private static func runs(in text: String) -> [String] {
        text.unicodeScalars.reduce(into: []) { runs, scalar in
            if let last = runs.last, isTamil(last) == isTamil(String(scalar)) {
                runs[runs.count - 1].unicodeScalars.append(scalar)
            } else {
                runs.append(String(scalar))
            }
        }
    }

    private static func isTamil(_ run: String) -> Bool {
        run.unicodeScalars.first.map { ("\u{0B80}"..."\u{0BFF}").contains($0) } ?? false
    }

    /// Written Tamil repeats the next word's first consonant at the end of a word ("நாளைக்குக் காலை"). Nobody types it.
    private static func withoutLink(_ word: String, to nextWord: String?) -> String {
        let ending = Array(word.unicodeScalars.suffix(2))
        guard ending.count == 2, "கசதப".unicodeScalars.contains(ending[0]), ending[1] == vowelRemover,
              nextWord?.unicodeScalars.first == ending[0]
        else { return word }
        let rest = Array(word.unicodeScalars.dropLast(2))
        // Tamil words that tinyasr links end in a vowel. Words of one syllable are English ones, like "டைப்".
        guard rest.last != vowelRemover, rest.last != "ஃ", syllableCount(of: rest) > 1 else { return word }
        return String(String.UnicodeScalarView(rest))
    }

    private static func syllableCount(of letters: [Unicode.Scalar]) -> Int {
        let bareConsonants = letters.filter { $0 == vowelRemover }.count
        return letters.filter { ("\u{0B85}"..."\u{0BB9}").contains($0) }.count - bareConsonants
    }

    private static let vowelRemover: Unicode.Scalar = "\u{0BCD}"

    private static func startingSentencesWithCapitals(_ text: String) -> String {
        var isStart = true
        var sentenceEnded = false
        return String(text.map { character -> Character in
            if character.isWhitespace {
                isStart = isStart || sentenceEnded
                return character
            }
            sentenceEnded = ".?!".contains(character)
            guard isStart, character.isLetter || character.isNumber else { return character }
            isStart = false
            return Character(character.uppercased())
        })
    }
}
