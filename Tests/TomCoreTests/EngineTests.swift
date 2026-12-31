import Foundation
@testable import TomCore
import Testing

struct EngineTests {
    @Test func sendsSoundThroughAPipe() throws {
        let pipe = Pipe(), sounds: [[Float]] = [[0.5, -0.25, 1], [], (0..<70_000).map { Float($0) / 70_000 }]
        DispatchQueue.global().async {
            for sound in sounds { try? EngineSound.write(sound, to: pipe.fileHandleForWriting) }
            try? pipe.fileHandleForWriting.close()
        }
        for sound in sounds { #expect(try EngineSound.read(from: pipe.fileHandleForReading) == sound) }
        #expect(try EngineSound.read(from: pipe.fileHandleForReading) == nil)
    }

    @Test(arguments: [EngineAnswer.ready, .words([RecognisedWord("Hello.", start: 0.5, end: 1)]), .problem("No memory.")])
    func survivesTheTripBetweenProcesses(answer: EngineAnswer) throws {
        #expect(try JSONDecoder().decode(EngineAnswer.self, from: JSONEncoder().encode(answer)) == answer)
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
