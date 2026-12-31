import Foundation
import TomCore
import Testing

struct TranscriptTests {
    @Test func readsWhatTinyasrReports() throws {
        let json = #"[{"text":"client","start":2.72,"end":3.08},{"text":"call","start":3.36,"end":3.40},{"text":"s.","start":3.4,"end":3.5,"join":true}]"#
        let words = try JSONDecoder().decode([RecognisedWord].self, from: Data(json.utf8))
        #expect(text(words) == "client calls.")
    }

    @Test(arguments: [
        ("call...", "call."), ("call…", "call."), ("பண்ணு.'", "பண்ணு."), ("வருதா?'", "வருதா?"), ("call?", "call?"), ("don't", "don't"),
    ])
    func tidiesAnAbruptEnding(word: String, expected: String) {
        #expect(text([RecognisedWord(word)]) == expected)
    }

    @Test func isEmptyWhenNothingWasSaid() {
        #expect(text([]) == "")
    }

    @Test func joinsPiecesCutInsideASentence() {
        #expect(text(["Since", "the", "last..."], cutBefore: "release", then: ["Release", "we", "moved."]) == "Since the last release we moved.")
        #expect(text(["I", "asked..."], cutBefore: "Priya", then: ["Priya", "about", "it."]) == "I asked Priya about it.")
        #expect(text(["Spends", "a", "lot..."], cutBefore: nil, then: ["Of", "time."]) == "Spends a lot of time.")
        #expect(text(["When", "it", "works..."], cutBefore: nil, then: ["I", "smile."]) == "When it works I smile.")
    }

    @Test func keepsSentencesApartWhenTheCutIsBetweenThem() {
        #expect(text(["It", "works..."], isInsideSentence: false, cutBefore: nil, then: ["Thank", "you."]) == "It works. Thank you.")
    }

    @Test func carriesOnAfterASilentPiece() {
        #expect(text([], cutBefore: nil, then: ["Hello."]) == "Hello.")
    }

    private func text(_ words: [RecognisedWord]) -> String {
        var transcript = Transcript()
        transcript.add(words)
        return transcript.text
    }

    private func text(
        _ first: [String], isInsideSentence: Bool = true, cutBefore nextWord: String?, then second: [String]
    ) -> String {
        let cut = PieceCutter.Cut(length: 1, isInsideSentence: isInsideSentence, nextWord: nextWord.map { RecognisedWord($0) })
        var transcript = Transcript()
        transcript.add(first.map { RecognisedWord($0) }, endingAt: cut)
        transcript.add(second.map { RecognisedWord($0) })
        return transcript.text
    }
}
