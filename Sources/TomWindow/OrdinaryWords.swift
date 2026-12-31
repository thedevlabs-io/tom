import AppKit
import TomCore

/// What the Mac's English dictionary knows.
enum OrdinaryWords {
    /// Words like "he" are in every second sentence. Replacing them everywhere would spoil most texts.
    private static let shortest = 4
    /// A name in place of one of these only makes a text clearer.
    private static let pronouns: Set = ["they", "them", "their", "this", "that", "these", "those", "someone", "everyone"]

    static func contains(_ text: String) -> Bool {
        let checker = NSSpellChecker.shared
        return checker.checkSpelling(
            of: text, startingAt: 0, language: "en", wrap: false, inSpellDocumentWithTag: 0, wordCount: nil
        ).location == NSNotFound
    }

    /// Whether the user only changed their mind, such as "here" for "there" or "Monday" for "Friday". Remembering that would
    /// spoil other texts. A name in place of ordinary words is something that Tom misheard.
    static func explain(_ correction: Correction) -> Bool {
        guard contains(correction.mistake) else { return false }
        let mistake = correction.mistake.lowercased()
        if mistake.count < shortest || pronouns.contains(mistake) { return true }
        // "Will" in place of every "will" would spoil most texts too.
        if !mistake.contains(" "), mistake == correction.correction.lowercased() { return true }
        return contains(correction.correction) && !isMisheardName(correction)
    }

    private static func isMisheardName(_ correction: Correction) -> Bool {
        guard !isName(correction.mistake), !isAboutMyself(correction.correction) else { return false }
        // At the start of a sentence, the first capital says nothing.
        let telling = correction.startsSentence ? correction.correction.dropFirst() : correction.correction[...]
        let hasNewCapital = telling.contains(where: \.isUppercase) && !correction.mistake.contains(where: \.isUppercase)
        return hasNewCapital || isName(correction.correction)
    }

    /// The dictionary only knows a name with its capital.
    private static func isName(_ text: String) -> Bool { !contains(text.lowercased()) }

    /// "I" and "I'm" have a capital, but they aren't names.
    private static func isAboutMyself(_ text: String) -> Bool {
        text.split(separator: " ").contains { $0 == "I" || $0.hasPrefix("I'") || $0.hasPrefix("I’") }
    }
}
