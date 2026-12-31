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
    private static let suspiciousGap = 3.0

    private let models: OpaquePointer
    private let language: Language

    init(_ language: Language) throws {
        let voiceDetector = Bundle.main.bundleURL.appending(path: "Contents/Resources/silero_vad.onnx")
        var reason = [CChar](repeating: 0, count: 512)
        guard let models = tinyasr_load_file(
            SpeechModel.of(language).file.path, voiceDetector.path, &reason, reason.count
        ) else {
            throw Failure("The \(language.name) model didn’t load: \(String(cString: reason))")
        }
        self.models = models
        self.language = language
    }

    deinit {
        tinyasr_free(models)
    }

    /// The careful search is more accurate, but it sometimes skips clear speech. A long gap between its words may be a
    /// pause or skipped speech, so the simple one then gets a try.
    func words(in samples: [Float]) throws -> [RecognisedWord] {
        let careful = try words(in: samples, beam: Self.carefulSearch)
        guard longestGap(in: careful, of: samples) >= Self.suspiciousGap || careful.isEmpty else { return careful }
        let simple = try words(in: samples, beam: Self.simpleSearch)
        return simple.count > careful.count ? simple : careful
    }

    private func longestGap(in words: [RecognisedWord], of samples: [Float]) -> Double {
        let starts = words.map(\.start) + [Double(samples.count) / Double(PieceCutter.sampleRate)]
        return zip(starts, [0] + words.map(\.end)).map { $0 - $1 }.max() ?? 0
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
