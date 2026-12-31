import TomCore

/// Turns sound into words, with the model that the user chose for the language.
final class Recogniser {
    private let listen: ([Float]) throws -> [RecognisedWord]

    init(_ model: SpeechModel, vocabulary: Vocabulary) throws {
        switch model.engine {
        case .tinyasr: listen = try TinyASR(model, vocabulary: vocabulary).words
        case .transcribe: listen = try EngineProcess(model, vocabulary: vocabulary).words
        }
    }

    func words(in samples: [Float]) throws -> [RecognisedWord] {
        try listen(Volume.raised(samples))
    }
}
