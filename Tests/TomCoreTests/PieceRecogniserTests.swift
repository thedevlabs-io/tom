@testable import TomCore
import Testing

struct PieceRecogniserTests {
    @Test func joinsSentencesAcrossACut() {
        var joiner = SentenceJoiner()
        #expect(joined(&joiner, ["Since", "the", "last..."], nextWord: "release", then: ["Release", "we", "moved."]) == "Since the last release we moved.")
        #expect(joined(&joiner, ["I", "asked..."], nextWord: "Priya", then: ["Priya", "about", "it."]) == "I asked Priya about it.")
        #expect(joined(&joiner, ["Spends", "a", "lot..."], nextWord: nil, then: ["Of", "time."]) == "Spends a lot of time.")
        #expect(joined(&joiner, ["When", "it", "works..."], nextWord: nil, then: ["I", "smile."]) == "When it works I smile.")
        #expect(joined(&joiner, ["It", "works..."], isInsideSentence: false, nextWord: nil, then: ["Thank", "you."]) == "It works. Thank you.")
        #expect(joined(&joiner, ["One", "specimen."], nextWord: nil, then: ["People", "wait."]) == "One specimen. People wait.")
        #expect(joined(&joiner, ["We", "sell..."], nextWord: nil, then: ["USB", "sticks."]) == "We sell USB sticks.")
        #expect(joined(&joiner, [], nextWord: nil, then: ["Hello."]) == "Hello.")
        #expect(joined(&joiner, ["it", "works."], isInsideSentence: false, nextWord: nil, then: ["the", "end."]) == "It works. The end.")
        #expect(joined(&joiner, ["iPhone", "calls."], isInsideSentence: false, nextWord: nil, then: ["[…]"]) == "iPhone calls. […]")
    }

    @Test(arguments: [
        ("ஆகும்.'.", "ஆகும்."), ("call...", "call."), ("call…", "call."), ("பண்ணு.'", "பண்ணு."), ("வருதா?'", "வருதா?"), ("call?", "call?"), ("don't", "don't"),
    ])
    func tidiesAnAbruptEnding(word: String, expected: String) {
        var joiner = SentenceJoiner()
        #expect(joiner.tidy([RecognisedWord("One"), RecognisedWord(word)]).map(\.text) == ["One", expected])
    }

    @Test func keepsAQuietEndingThatWasHeardBefore() throws {
        var pieces = PieceRecogniser { sound in
            guard sound.count > 5 * 16_000 else { return [] }
            let words = [RecognisedWord("We", start: 1, end: 6), RecognisedWord("stop", start: 6.2, end: 7), RecognisedWord("here.", start: 9.6, end: 9.9)]
            return words.filter { $0.start < Double(sound.count) / 16_000 }
        }
        let first = try pieces.add([Float](repeating: 0.1, count: PieceCutter.longestPiece + 1))
        let last = try pieces.finish()
        #expect(Transcript.text(of: first + last) == "We stop here.")
    }

    @Test func keepsASentenceThatTheSecondHearingMissed() throws {
        let words = ["The", "tests", "are", "done.", "Now", "we", "can", "merge", "it"].enumerated().map {
            RecognisedWord($0.element, start: Double($0.offset), end: Double($0.offset) + 0.8)
        }
        var pieces = PieceRecogniser { sound in
            sound.count == PieceCutter.longestPiece ? words : sound.count > 5 * 16_000 ? Array(words.prefix(2)) : []
        }
        let first = try pieces.add([Float](repeating: 0.1, count: PieceCutter.longestPiece + 1))
        #expect(Transcript.text(of: first).hasPrefix("The tests are done."))
    }

    /// Whisper guesses the times, and had put words before the cut that came after it.
    @Test func writesNothingTwiceAfterAMissedSentence() throws {
        func words(_ text: String) -> [RecognisedWord] {
            text.split(separator: " ").enumerated().map { RecognisedWord(String($0.element), start: Double($0.offset) * 0.6, end: Double($0.offset) * 0.6 + 0.5) }
        }
        var hearings = [words("It works provided that the base"), words("It works"), words("provided that the base station has dual radios.")]
        var pieces = PieceRecogniser { _ in hearings.removeFirst() }
        let whole = try pieces.add([Float](repeating: 0.1, count: PieceCutter.longestPiece + 1)) + pieces.finish()
        #expect(Transcript.text(of: whole) == "It works provided that the base station has dual radios.")
    }

    @Test func timesEveryWordFromTheFirstSoundAndHearsAllOfIt() throws {
        var heard = 0
        var pieces = PieceRecogniser { sound in
            heard = max(heard, sound.count)
            return stride(from: 0, to: sound.count, by: 16_000).map {
                RecognisedWord("Word.", start: Double($0) / 16_000 + 0.1, end: Double($0) / 16_000 + 0.5)
            }
        }
        var words: [RecognisedWord] = []
        for _ in 0..<500 { words += try pieces.add([Float](repeating: 0.1, count: 800)) }
        words += try pieces.finish()
        #expect(heard <= PieceCutter.longestPiece)
        #expect(words.map(\.start) == words.map(\.start).sorted())
        #expect((24...31).contains(words.count))
        #expect(try #require(words.last).start > 23)
    }

    private func joined(
        _ joiner: inout SentenceJoiner, _ first: [String], isInsideSentence: Bool = true, nextWord: String?, then second: [String]
    ) -> String {
        let cut = PieceCutter.Cut(length: 1, isInsideSentence: isInsideSentence, nextWord: nextWord.map { RecognisedWord($0) })
        let words = joiner.tidy(first.map { RecognisedWord($0) }, endingAt: cut) + joiner.tidy(second.map { RecognisedWord($0) })
        return Transcript.text(of: words)
    }
}
