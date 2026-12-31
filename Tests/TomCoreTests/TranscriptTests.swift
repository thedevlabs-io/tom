import Foundation
import TomCore
import Testing

struct TranscriptTests {
    @Test func readsWhatTinyasrReports() throws {
        let json = #"[{"text":"client","start":2.72,"end":3.08},{"text":"call","start":3.36,"end":3.40},{"text":"s.","start":3.4,"end":3.5,"join":true}]"#
        let words = try JSONDecoder().decode([RecognisedWord].self, from: Data(json.utf8))
        #expect(Transcript.text(from: words) == "client calls.")
    }

    @Test(arguments: [("call...", "call."), ("call…", "call."), ("பண்ணு.'", "பண்ணு."), ("call?", "call?"), ("don't", "don't")])
    func endsAnAbruptPieceWithAFullStop(word: String, expected: String) {
        #expect(Transcript.text(from: [RecognisedWord(text: word)]) == expected)
    }

    @Test func isEmptyWhenNothingWasSaid() {
        #expect(Transcript.text(from: []) == "")
    }
}
