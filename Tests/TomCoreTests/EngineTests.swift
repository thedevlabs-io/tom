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
