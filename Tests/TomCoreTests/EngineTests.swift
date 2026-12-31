import Foundation
@testable import TomCore
import Testing

struct EngineTests {
    @Test func sendsSoundThroughAPipe() throws {
        let pipe = Pipe(), sounds: [[Float]] = [[0.5, -0.25, 1], [], (0..<70_000).map { Float($0) / 70_000 }]
        DispatchQueue.global().async {
            for sound in sounds { try? EnginePipe.write(sound, to: pipe.fileHandleForWriting) }
            try? pipe.fileHandleForWriting.close()
        }
        for sound in sounds { #expect(try EnginePipe.readSound(from: pipe.fileHandleForReading) == sound) }
        #expect(try EnginePipe.readSound(from: pipe.fileHandleForReading) == nil)
    }

    @Test func givesWordsNoTimeInAPause() {
        let words = WordTimes.spread(["one", "two", "six"], over: 0..<10, during: [0.0..<2, 5.0..<6])
        #expect(words.map(\.start) == [0, 1, 5] && words.map(\.end) == [1, 2, 6])
        // The sentence ends before the second voice, which is someone else.
        #expect(WordTimes.spread(["one", "two"], over: 0..<4, during: [1.0..<3, 5.0..<6]).map(\.start) == [1, 2])
        #expect(WordTimes.spread(["one", "two"], over: 2..<4, during: []).map(\.end) == [3, 4])
    }

    /// What the models did in real recordings.
    @Test(arguments: [
        // A sentence of 4 s is missing at the end, and another at the start.
        (6, 0.0..<3.3, [0.1..<3.8, 5.7..<9.4], true), (12, 4.2..<8.8, [0.3..<3.0, 4.2..<8.8], true),
        // Whisper says that three words took all of 10 s.
        (3, 0.0..<10.0, [0.1..<2.0, 3.6..<7.1, 7.2..<9.7], true), (0, 0.0..<0.0, [1.0..<4.0], true),
        (33, 0.8..<9.3, [0.8..<6.8, 6.9..<9.3], false), (1, 0.5..<1.9, [0.5..<1.9], false), (6, 0.1..<3.0, [0.1..<3.2, 3.9..<4.6], false),
    ])
    func noticesWhatAModelLeftOut(words: Int, time: Range<Double>, speech: [Range<Double>], isMissing: Bool) {
        let heard = WordTimes.spread([String](repeating: "word", count: words), over: time, during: speech)
        #expect(MissedSpeech.isLikely(in: heard, during: speech) == isMissing)
    }

    @Test func comparesHowMuchTwoTextsSay() {
        func says(_ first: String, moreThan second: String) -> Bool {
            let texts = [first, second].map { $0.split(separator: " ").map { RecognisedWord(String($0)) } }
            return Transcript.saysMore(texts[0], than: texts[1])
        }
        #expect(says("In the yard. Their defence was good.", moreThan: "In the yard."))
        #expect(!says("Six thousand of the three hundred thousand people", moreThan: "6,000 of the 300,000 people"))
        let sentence = "Soon after the outbreak of hostilities, Britain initiated a naval blockade of Germany"
        #expect(!says(sentence + ", and the case of the case, and the case of the case, and the case.", moreThan: sentence))
        #expect(!says("We can not go.", moreThan: "We cannot go.") && says("Yes.", moreThan: "") && !says("", moreThan: ""))
    }

    @Test(arguments: [EngineAnswer.ready, .words([RecognisedWord("Hello.", start: 0.5, end: 1)]), .problem("No memory.")])
    func survivesTheTripBetweenProcesses(answer: EngineAnswer) throws {
        let pipe = Pipe()
        EnginePipe.write(answer, to: pipe.fileHandleForWriting)
        #expect(try EnginePipe.readAnswer(from: pipe.fileHandleForReading) == answer)
    }

    @Test func offersEveryModelOnce() {
        #expect(Set(SpeechModel.all.map(\.id)).count == SpeechModel.all.count)
        #expect(Set(SpeechModel.all.map(\.file)).count == SpeechModel.all.count)
        for language in Language.allCases { #expect(SpeechModel.of(language).first?.engine == .tinyasr) }
        // A fixed version and a checksum, so that nobody can exchange the file.
        for model in SpeechModel.all {
            #expect(model.checksum.count == 64)
            #expect(model.address.contains(#/\/resolve\/[0-9a-f]{40}\//#))
        }
    }
}
