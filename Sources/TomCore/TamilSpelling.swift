/// Spells one Tamil word in English letters, by sound. Tamil has a single letter for each of k/g, ch/s/j, t/d,
/// th/dh and p/b, and the letters around it decide which sound it makes.
enum TamilSpelling {
    /// A consonant, a vowel, or a consonant with its vowel.
    private struct Letter {
        let consonant: Unicode.Scalar?
        var vowel: String?

        var isBareConsonant: Bool { vowel == nil }
    }

    static func english(for word: String) -> String {
        let letters = letters(in: word)
        return letters.indices
            .map { consonant(at: $0, in: letters) + vowel(at: $0, in: letters) }
            .joined()
    }

    private static func letters(in word: String) -> [Letter] {
        var letters: [Letter] = []
        for scalar in word.unicodeScalars {
            if let vowel = vowels[scalar] {
                letters.append(Letter(consonant: nil, vowel: vowel))
            } else if let vowel = vowelSigns[scalar], !letters.isEmpty {
                letters[letters.count - 1].vowel = vowel
            } else if scalar == vowelRemover, !letters.isEmpty {
                letters[letters.count - 1].vowel = nil
            } else {
                letters.append(Letter(consonant: scalar, vowel: scalar == fMaker ? nil : "a"))
            }
        }
        return letters
    }

    // MARK: - Consonants

    private static func consonant(at index: Int, in letters: [Letter]) -> String {
        guard let consonant = letters[index].consonant else { return "" }
        let previous = index > 0 ? letters[index - 1] : nil
        let next = index + 1 < letters.count ? letters[index + 1] : nil
        let bareBefore = previous?.isBareConsonant == true ? previous?.consonant : nil

        if letters[index].isBareConsonant {
            // A doubled consonant is spelled where its second half stands.
            if next?.consonant == consonant { return "" }
            if bareBefore == fMaker { return afterFMaker[consonant] ?? hard[consonant] ?? plain[consonant] ?? "" }
            if consonant == "ய", previous?.vowel != nil { return "i" }
            if consonant == "ங", next?.consonant == "க", next?.isBareConsonant == false { return "n" }
            return hard[consonant] ?? plain[consonant] ?? ""
        }
        if bareBefore == consonant {
            let followsConsonant = index > 1 && letters[index - 2].isBareConsonant
            return doubled(consonant, followsConsonant: followsConsonant)
        }
        guard previous != nil else { return atStart[consonant] ?? plain[consonant] ?? "" }
        return sound(of: consonant, after: bareBefore)
    }

    private static func doubled(_ consonant: Unicode.Scalar, followsConsonant: Bool) -> String {
        switch consonant {
        case "ச": return "ch"
        case "த": return "th"
        case "ற": return "tr"
        default:
            let single = hard[consonant] ?? plain[consonant] ?? ""
            return followsConsonant ? single : single + single
        }
    }

    private static func sound(of consonant: Unicode.Scalar, after bare: Unicode.Scalar?) -> String {
        switch (bare, consonant) {
        case (fMaker, _): return afterFMaker[consonant] ?? soft[consonant] ?? plain[consonant] ?? ""
        case ("ஞ", "ச"): return "j"
        case ("ன", "ற"): return "dr"
        case ("ன", "க"): return "k"
        case (let bare?, _) where hard[bare] != nil || (hissing.contains(bare) && consonant != "ச"):
            return hard[consonant] ?? plain[consonant] ?? ""
        default: return soft[consonant] ?? plain[consonant] ?? ""
        }
    }

    private static let vowelRemover: Unicode.Scalar = "\u{0BCD}"
    /// ஃ turns the next p into f, and j into z.
    private static let fMaker: Unicode.Scalar = "ஃ"

    private static let hissing: Set<Unicode.Scalar> = ["ஸ", "ஷ"]
    private static let afterFMaker: [Unicode.Scalar: String] = ["ப": "f", "ஜ": "z"]
    private static let atStart: [Unicode.Scalar: String] = ["க": "k", "ச": "s", "ட": "t", "த": "th", "ப": "p", "ஞ": "ny"]
    private static let hard: [Unicode.Scalar: String] = ["க": "k", "ச": "ch", "ட": "t", "த": "th", "ப": "p", "ற": "r"]
    private static let soft: [Unicode.Scalar: String] = ["க": "g", "ச": "s", "ட": "d", "த": "dh", "ப": "b", "ற": "r"]
    private static let plain: [Unicode.Scalar: String] = [
        "ங": "ng", "ஞ": "n", "ண": "n", "ந": "n", "ம": "m", "ன": "n", "ய": "y", "ர": "r", "ல": "l", "வ": "v",
        "ழ": "zh", "ள": "l", "ஜ": "j", "ஷ": "sh", "ஸ": "s", "ஹ": "h", "ஶ": "sh",
    ]

    // MARK: - Vowels

    /// A long "aa" at the end of a longer word is usually typed as one "a": "அம்மா" is "amma", but "வா" is "vaa".
    private static func vowel(at index: Int, in letters: [Letter]) -> String {
        guard let vowel = letters[index].vowel else { return "" }
        let isLast = index == letters.count - 1
        let isOnlyVowel = !letters[..<index].contains { $0.vowel != nil }
        return vowel == "aa" && isLast && !isOnlyVowel ? "a" : vowel
    }

    private static let vowels: [Unicode.Scalar: String] = [
        "அ": "a", "ஆ": "aa", "இ": "i", "ஈ": "ee", "உ": "u", "ஊ": "oo",
        "எ": "e", "ஏ": "ye", "ஐ": "ai", "ஒ": "o", "ஓ": "o", "ஔ": "au",
    ]
    private static let vowelSigns: [Unicode.Scalar: String] = [
        "\u{0BBE}": "aa", "\u{0BBF}": "i", "\u{0BC0}": "ee", "\u{0BC1}": "u", "\u{0BC2}": "oo", "\u{0BC6}": "e",
        "\u{0BC7}": "e", "\u{0BC8}": "ai", "\u{0BCA}": "o", "\u{0BCB}": "o", "\u{0BCC}": "au",
    ]
}
