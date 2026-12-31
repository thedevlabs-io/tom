import Foundation
import TomCore

// Runs a model of transcribe.cpp for a dictation or a meeting, which sends it the sound and gets the words back. It is a
// program of its own, so that the rest of Tom doesn't have to load the frameworks for the graphics processor.
guard let request = CommandLine.arguments.dropFirst().first,
      let start = try? JSONDecoder().decode(EngineStart.self, from: Data(request.utf8))
else { exit(64) }

func answer(_ answer: EngineAnswer) {
    guard let line = try? JSONEncoder().encode(answer) else { return }
    try? FileHandle.standardOutput.write(contentsOf: line + Data("\n".utf8))
}

do {
    let engine = try Engine(
        model: start.model, voiceDetector: start.voiceDetector, language: start.language, vocabulary: start.vocabulary)
    if start.warmsUp { try engine.listen(to: [Float](repeating: 0, count: 16_000)) }
    answer(.ready)
    var isOpen = true
    while isOpen {
        // Without a pool for each piece, its sound stays in memory: 100 MB for ten minutes of a meeting.
        try autoreleasepool {
            guard let samples = try EngineSound.read(from: .standardInput) else { return isOpen = false }
            answer(.words(try engine.words(in: samples)))
        }
    }
    // The frameworks sometimes crash while they are taken down, and nobody needs that.
    _exit(0)
} catch {
    answer(.problem(error.localizedDescription))
    _exit(1)
}
