import TomCore
import Testing

struct PieceCutterTests {
    private let second = PieceCutter.sampleRate

    @Test func cutsInTheGapAfterTheLastWholeSentence() {
        let words = [
            RecognisedWord("Done.", start: 3.5, end: 4), RecognisedWord("Next.", start: 7, end: 7.4),
            RecognisedWord("And", start: 8, end: 8.2), RecognisedWord("then...", start: 9, end: 9.9),
        ]
        let cut = PieceCutter.cut(speech(quietAt: 7.4..<8), heard: words)
        #expect((seconds(7.4)..<seconds(8)).contains(cut.length))
        #expect(!cut.isInsideSentence)
    }

    @Test func cutsAtTheQuietestMomentWithoutAWholeSentence() {
        let words = [RecognisedWord("we", start: 7, end: 7.5), RecognisedWord("moved", start: 8.4, end: 8.9)]
        let cut = PieceCutter.cut(speech(quietAt: 8..<8.3), heard: words)
        #expect((seconds(8)..<seconds(8.3)).contains(cut.length))
        #expect(cut.isInsideSentence && cut.nextWord == words[1])
    }

    @Test func keepsTheSentenceEndWhenThereIsNoPauseAfterIt() {
        let words = [RecognisedWord("done.", start: 7, end: 8), RecognisedWord("Next", start: 8.1, end: 8.9)]
        #expect(!PieceCutter.cut(speech(quietAt: 7.9..<8.1), heard: words).isInsideSentence)
    }

    @Test func knowsASentenceGoesOnWhenNoWordWasHeardAfterTheCut() {
        let words = [RecognisedWord("a", start: 8.5, end: 8.6), RecognisedWord("lot...", start: 9, end: 9.3)]
        let cut = PieceCutter.cut(speech(quietAt: 9.6..<9.9), heard: words)
        #expect(cut.isInsideSentence && cut.nextWord == nil)
    }

    @Test func doesNotCutOffAVeryShortSentence() {
        let words = [RecognisedWord("Yes.", start: 0.2, end: 0.6), RecognisedWord("But", start: 1.5, end: 2)]
        #expect(PieceCutter.cut(speech(quietAt: 0.6..<1.5), heard: words).length >= seconds(6))
    }

    @Test func alwaysLeavesSomethingForTheNextPiece() {
        let cut = PieceCutter.cut(speech(quietAt: 9.5..<10), heard: [])
        #expect(cut.length > 0 && cut.length < PieceCutter.longestPiece)
    }

    private func seconds(_ time: Double) -> Int { Int(time * Double(second)) }

    /// A piece of the longest length, loud everywhere else.
    private func speech(quietAt pause: Range<Double>) -> [Float] {
        let quiet = seconds(pause.lowerBound)..<seconds(pause.upperBound)
        return (0..<PieceCutter.longestPiece).map { quiet.contains($0) ? 0 : ($0.isMultiple(of: 2) ? 0.5 : -0.5) }
    }
}
