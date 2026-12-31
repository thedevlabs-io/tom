import TomCore
import Testing

struct VocabularyTests {
    private let vocabulary = Vocabulary([
        VocabularyWord("midweek", insteadOf: ["midweed", "mid weed"]), VocabularyWord("OpenBoard", insteadOf: ["open bored"]),
        VocabularyWord("C++", insteadOf: ["see plus plus"]),
    ])

    @Test(arguments: [
        ("I realise it midweed.", "I realise it midweek."), ("Mid weed is fine, midweed's too.", "Midweek is fine, midweek's too."),
        ("Put it on open  bored, not openboard.", "Put it on OpenBoard, not OpenBoard."), ("We write see plus plus.", "We write C++."),
        ("The midweeds stay.", "The midweeds stay."), ("Nothing to fix here.", "Nothing to fix here."),
    ])
    func replacesWholeWords(text: String, corrected: String) {
        #expect(vocabulary.corrected(text) == corrected)
    }

    @Test func collectsTheMistakesOfAWord() {
        var vocabulary = Vocabulary()
        vocabulary.add(" Open  Board ", insteadOf: ["open bored", ""])
        vocabulary.add("Akhshy", insteadOf: [])
        vocabulary.add("open board", insteadOf: ["Open Bored", " open  bord "])
        #expect(vocabulary.words.map(\.text) == ["open board", "Akhshy"])
        #expect(vocabulary.words[0].mistakes == ["open bored", "open bord"])
        vocabulary.remove(vocabulary.words[0].id)
        #expect(vocabulary.corrected("open bored") == "open bored")
    }

    @Test(arguments: [
        ("I realise it midweed.", "I realise it midweek.", ["midweed > midweek"]),
        ("Ask actually about the open bored.", "Ask Akhshy about the OpenBoard.", ["actually > Akhshy", "open bored > OpenBoard"]),
        ("We are ready", "We are nearly ready.", []), ("We are really ready.", "We are ready.", []), ("Same words.", "Same words!", []),
        ("It was all wrong from the start.", "Please call me back after lunch.", []),
    ])
    func learnsFromAnEdit(old: String, new: String, found: [String]) {
        #expect(Correction.all(from: old, to: new).map { "\($0.mistake) > \($0.correction)" } == found)
    }
}
