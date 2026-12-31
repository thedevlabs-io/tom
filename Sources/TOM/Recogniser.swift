import CTinyASR
import Foundation
import TomCore

struct Failure: LocalizedError {
    let errorDescription: String?

    init(_ description: String) {
        errorDescription = description
    }
}

/// tinyasr with the model for one language loaded. It runs on one thread. Four would write a short dictation up to
/// 0.06 s sooner, but would use 30 MB more for a long one.
final class Recogniser {
    private static let carefulSearch: UInt32 = 4
    private static let simpleSearch: UInt32 = 1

    private let models: OpaquePointer
    private let language: Language

    init(_ language: Language) throws {
        let folder = Bundle.main.bundleURL.appending(path: "Contents/Resources/Models")
        var reason = [CChar](repeating: 0, count: 512)
        guard let models = tinyasr_load_file(
            folder.appending(path: language.modelFile).path,
            folder.appending(path: "silero_vad.onnx").path,
            &reason, reason.count
        ) else {
            throw Failure("The \(language.name) model didn’t load: \(String(cString: reason))")
        }
        self.models = models
        self.language = language
    }

    deinit {
        tinyasr_free(models)
    }

    /// The careful search is more accurate, but it sometimes finds no words in clear speech. The simple one then finds
    /// them, and still finds none in noise or silence.
    func words(in samples: [Float]) throws -> [RecognisedWord] {
        let words = try words(in: samples, beam: Self.carefulSearch)
        return words.isEmpty ? try self.words(in: samples, beam: Self.simpleSearch) : words
    }

    private func words(in samples: [Float], beam: UInt32) throws -> [RecognisedWord] {
        var reason = [CChar](repeating: 0, count: 512)
        guard let recording = tinyasr_file_new(models, language.rawValue, beam, &reason, reason.count) else {
            throw Failure("tinyasr couldn’t start: \(String(cString: reason))")
        }
        defer { tinyasr_file_free(recording) }

        if !language.hints.isEmpty {
            tinyasr_file_set_context(recording, language.hints.joined(separator: ", "), nil, nil, 0)
        }
        tinyasr_file_push(recording, samples, samples.count)
        tinyasr_file_finish(recording)

        var words: [RecognisedWord] = []
        while let json = tinyasr_file_next(recording) {
            words += try JSONDecoder().decode([RecognisedWord].self, from: Data(String(cString: json).utf8))
        }
        return words
    }
}
