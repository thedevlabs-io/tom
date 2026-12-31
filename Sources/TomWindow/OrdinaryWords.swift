import AppKit
import TomCore

/// What the Mac's English dictionary knows.
enum OrdinaryWords {
    static func contains(_ text: String) -> Bool {
        let checker = NSSpellChecker.shared
        return checker.checkSpelling(
            of: text, startingAt: 0, language: "en", wrap: false, inSpellDocumentWithTag: 0, wordCount: nil
        ).location == NSNotFound
    }

    /// Whether the user only changed their mind, such as "on" for "in" or "Monday" for "Friday". Remembering that would spoil
    /// other texts. A name in place of ordinary words is something that Tom misheard.
    static func explain(_ correction: Correction) -> Bool {
        contains(correction.mistake) && contains(correction.correction)
            && (isName(correction.mistake) || !isName(correction.correction))
    }

    /// The dictionary only knows a name with its capital.
    private static func isName(_ text: String) -> Bool { !contains(text.lowercased()) }
}
