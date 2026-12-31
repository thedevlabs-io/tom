import Foundation

/// Another copy of Tom that runs one of the bigger models (`--engine`). It ends when this process does.
public final class EngineProcess {
    private let model: SpeechModel
    private let start: EngineStart
    private var connection: Connection

    /// Uses the model once, which takes a few seconds the first time: macOS prepares the code for the graphics processor and
    /// remembers it. It also shows whether the model works on this Mac.
    public static func prepare(_ model: SpeechModel) throws {
        _ = try EngineProcess(model, vocabulary: Vocabulary(), warmsUp: true)
    }

    public init(_ model: SpeechModel, vocabulary: Vocabulary, warmsUp: Bool = false) throws {
        self.model = model
        start = EngineStart(
            model: model.file.path,
            voiceDetector: Bundle.main.bundleURL.appending(path: "Contents/Resources/silero-vad-v6.2-F32.gguf").path,
            language: model.language.rawValue, vocabulary: vocabulary.words.map(\.text), warmsUp: warmsUp
        )
        connection = try Connection(start)
    }

    public func words(in samples: [Float]) throws -> [RecognisedWord] {
        try autoreleasepool {
            do {
                return try connection.words(in: samples)
            } catch {
                // It crashed, or was ended because the Mac ran out of memory. A new one gets the same sound once more.
                connection = try Connection(start)
                return try connection.words(in: samples)
            }
        }
    }

    private final class Connection {
        /// A slow Mac may need 20 s for a difficult piece. A model that takes longer hangs.
        private static let longestAnswer = 60.0

        private let process = Process()
        private let toEngine = Pipe()
        private let fromEngine = Pipe()

        init(_ start: EngineStart) throws {
            process.executableURL = Bundle.main.executableURL
            process.arguments = ["--engine"]
            process.standardInput = toEngine
            process.standardOutput = fromEngine
            try process.run()
            try EnginePipe.write(start, to: toEngine.fileHandleForWriting)
            _ = try answer()
        }

        func words(in samples: [Float]) throws -> [RecognisedWord] {
            try EnginePipe.write(samples, to: toEngine.fileHandleForWriting)
            guard case .words(let words) = try answer() else { throw Failure("The model gave an unexpected answer.") }
            return words
        }

        private func answer() throws -> EngineAnswer {
            let watchdog = DispatchWorkItem { [process] in kill(process.processIdentifier, SIGKILL) }
            DispatchQueue.global().asyncAfter(deadline: .now() + Self.longestAnswer, execute: watchdog)
            defer { watchdog.cancel() }
            guard let answer = try EnginePipe.readAnswer(from: fromEngine.fileHandleForReading) else {
                throw Failure("The model stopped unexpectedly. Your Mac may not have enough free memory for it.")
            }
            if case .problem(let text) = answer { throw Failure("The model can’t work: \(text)") }
            return answer
        }
    }
}
