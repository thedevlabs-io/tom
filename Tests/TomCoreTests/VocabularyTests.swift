import TomCore
import Testing

struct VocabularyTests {
    private let vocabulary = Vocabulary([
        VocabularyWord("midweek", insteadOf: ["midweed", "mid weed"]), VocabularyWord("Postbox", insteadOf: ["post bugs"]),
        VocabularyWord("C++", insteadOf: ["see plus plus"]),
    ])

    @Test(arguments: [
        ("I realise it midweed.", "I realise it midweek."), ("Mid weed is fine, midweed's too.", "Midweek is fine, midweek's too."),
        ("Send it with post  bugs, not postbox.", "Send it with Postbox, not Postbox."), ("We write see plus plus.", "We write C++."),
        ("The midweeds stay.", "The midweeds stay."), ("Nothing to fix here.", "Nothing to fix here."),
    ])
    func replacesWholeWords(text: String, corrected: String) {
        #expect(vocabulary.corrected(text) == corrected)
    }

    @Test(arguments: [
        ("The Dev Labs is hiring. Dev Labs grows.", "The Dev Labs is hiring. The Dev Labs grows."), ("Karthik Raja called.", "Karthik Raja called."),
        ("Karthik called.", "Karthik Raja called."), ("When will they tell us that it works?", "When will they tell us that it works?"),
        ("Use the port, not the bort.", "Use the board, not the port."),
    ])
    func correctsEveryWordOnlyOnce(text: String, corrected: String) {
        let vocabulary = Vocabulary([
            VocabularyWord("The Dev Labs", insteadOf: ["Dev Labs"], isOrdinary: true), VocabularyWord("Karthik Raja", insteadOf: ["Karthik"]),
            VocabularyWord("Will", isOrdinary: true), VocabularyWord("US", isOrdinary: true), VocabularyWord("IT", isOrdinary: true),
            VocabularyWord("board", insteadOf: ["port"], isOrdinary: true), VocabularyWord("port", insteadOf: ["bort"], isOrdinary: true),
        ])
        #expect(vocabulary.corrected(text) == corrected)
    }

    @Test func countsOnTheNewestAnswer() {
        var vocabulary = Vocabulary()
        vocabulary.add("Kartik", insteadOf: ["car thick"])
        vocabulary.add("Karthik", insteadOf: ["Kartik"])
        #expect(vocabulary.corrected("Kartik and car thick") == "Karthik and Karthik")
        // There is a second person, who really is called Kartik.
        vocabulary.add("Kartik", insteadOf: [], isOrdinary: true)
        #expect(vocabulary.corrected("Kartik and car thick") == "Kartik and Karthik")
        vocabulary.add("Cartier", insteadOf: ["car thick"])
        #expect(vocabulary.corrected("car thick") == "Cartier")
        // Turning an answer around doesn't make a word its own mistake.
        vocabulary.add("Marc", insteadOf: ["Mark"])
        vocabulary.add("Mark", insteadOf: ["Marc"], isOrdinary: true)
        #expect(vocabulary.corrected("Let me mark what Marc said") == "Let me mark what Mark said")
    }

    @Test func collectsTheMistakesOfAWord() {
        var vocabulary = Vocabulary()
        vocabulary.add(" Post  Box ", insteadOf: ["post bugs", ""])
        vocabulary.add("Karthik", insteadOf: [])
        vocabulary.add("post box", insteadOf: ["Post Bugs", " post  bocks "])
        #expect(vocabulary.words.map(\.text) == ["post box", "Karthik"])
        #expect(vocabulary.words[0].mistakes == ["post bugs", "post bocks"])
        vocabulary.remove(vocabulary.words[0].id)
        #expect(vocabulary.corrected("post bugs") == "post bugs")
    }

    @Test(arguments: [
        ("I realise it midweed.", "I realise it midweek.", ["midweed > midweek"]),
        ("Ask car thick about the post bugs.", "Ask Karthik about the Postbox.", ["car thick > Karthik", "post bugs > Postbox"]),
        ("We use see sharp with dot net and “post bugs”.", "We use C# with .NET and “Postbox”.", ["see sharp > C#", "dot net > .NET", "post bugs > Postbox"]),
        ("We are ready", "We are nearly ready.", []), ("We are really ready.", "We are ready.", []), ("Same words.", "Same words!", []),
        ("It was all wrong from the start.", "Please call me back after lunch.", []),
    ])
    func learnsFromAnEdit(old: String, new: String, found: [String]) {
        #expect(Correction.all(from: old, to: new).map { "\($0.mistake) > \($0.correction)" } == found)
    }

    @Test func knowsWhereASentenceStarts() {
        func starts(_ old: String, _ new: String) -> [Bool] { Correction.all(from: old, to: new).map(\.startsSentence) }
        #expect(starts("It is done and we can ship.", "It is done. We can ship.") == [true])
        #expect(starts("post box is new.", "Postbox is new.") == [true])
        #expect(starts("Ask car thick about it.", "Ask Karthik about it.") == [false])
        #expect(starts("Version 2.5 of post box.", "Version 2.5 of Postbox.") == [false])
    }
}
