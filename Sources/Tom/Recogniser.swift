import CTinyASR
import Foundation
import TomCore

struct Failure: LocalizedError {
    let errorDescription: String?

    init(_ description: String) {
        errorDescription = description
    }
}

/// tinyasr with the model for one language loaded.
final class Recogniser {
    /// On an M4 Pro, four threads take 42 ms for a 4 s dictation. One takes 78 ms and saves 6 MB.
    private static let threads: UInt32 = 4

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
        tinyasr_set_threads(models, Self.threads)
        self.models = models
        self.language = language
    }

    deinit {
        tinyasr_free(models)
    }

    func words(in samples: [Float]) throws -> [RecognisedWord] {
        var reason = [CChar](repeating: 0, count: 512)
        guard let recording = tinyasr_file_new(models, language.rawValue, 0, &reason, reason.count) else {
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
