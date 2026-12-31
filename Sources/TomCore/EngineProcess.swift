import Foundation

/// The program that runs the bigger models. It ends when this does.
public final class EngineProcess {
    private let process = Process()
    private let sound = Pipe()
    private let answers = Pipe()
    private var unread = Data()

    /// Uses the model once, which takes a few seconds the first time: macOS prepares the code for the graphics processor and
    /// remembers it. It also shows whether the model works on this Mac.
    public static func prepare(_ model: SpeechModel) throws {
        _ = try EngineProcess(model, vocabulary: Vocabulary(), warmsUp: true)
    }

    public init(_ model: SpeechModel, vocabulary: Vocabulary, warmsUp: Bool = false) throws {
        let start = EngineStart(
            model: model.file.path,
            voiceDetector: Bundle.main.bundleURL.appending(path: "Contents/Resources/silero-vad-v6.2-F32.gguf").path,
            language: model.language.rawValue, vocabulary: vocabulary.words.map(\.text), warmsUp: warmsUp
        )
        process.executableURL = Bundle.main.executableURL?.deletingLastPathComponent().appending(path: "TomEngine")
        process.arguments = [String(decoding: try JSONEncoder().encode(start), as: UTF8.self)]
        process.standardInput = sound
        process.standardOutput = answers
        try process.run()
        guard try answer() == .ready else { throw Failure("\(model.name) didn’t load.") }
    }

    public func words(in samples: [Float]) throws -> [RecognisedWord] {
        try autoreleasepool {
            try EngineSound.write(samples, to: sound.fileHandleForWriting)
            guard case .words(let words) = try answer() else { throw Failure("The model gave an unexpected answer.") }
            return words
        }
    }

    private func answer() throws -> EngineAnswer {
        while !unread.contains(UInt8(ascii: "\n")) {
            let data = answers.fileHandleForReading.availableData
            guard !data.isEmpty else { throw Failure("The model stopped unexpectedly. Your Mac may not have enough free memory for it.") }
            unread += data
        }
        let end = unread.firstIndex(of: UInt8(ascii: "\n")) ?? unread.endIndex
        defer { unread = Data(unread[(end + 1)...]) }
        let answer = try JSONDecoder().decode(EngineAnswer.self, from: unread[..<end])
        if case .problem(let text) = answer { throw Failure("The model can’t work: \(text)") }
        return answer
    }
}
