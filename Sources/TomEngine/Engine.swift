import CTranscribe
import Foundation
import TomCore

/// transcribe.cpp with one model loaded. It runs on the graphics processor.
final class Engine {
    private let session: OpaquePointer
    private let voiceDetector: OpaquePointer
    private let language: String
    private let vocabulary: [String]

    init(model: String, voiceDetector: String, language: String, vocabulary: [String]) throws {
        transcribe_log_set({ _, _, _ in }, nil)
        var session: OpaquePointer?, detector: OpaquePointer?, detection: OpaquePointer?
        try Self.check(transcribe_open(model, nil, nil, &session))
        try Self.check(transcribe_model_load_file(voiceDetector, nil, &detector))
        try Self.check(transcribe_vad_session_init(detector, nil, &detection))
        guard let session, let detection else { throw Failure("The model didn’t load.") }
        self.session = session
        self.voiceDetector = detection
        self.language = language
        let takesWords = transcribe_model_supports(transcribe_get_model(session), TRANSCRIBE_FEATURE_VOCABULARY)
        self.vocabulary = takesWords ? vocabulary : []
    }

    func words(in samples: [Float]) throws -> [RecognisedWord] {
        // These models write invented sentences when nobody speaks.
        guard !samples.isEmpty, try hasSpeech(samples) else { return [] }
        try listen(to: samples)
        let words = (0..<transcribe_n_words(session)).compactMap(word)
        return words.isEmpty ? (0..<transcribe_n_segments(session)).flatMap(wordsInSegment) : words
    }

    private func hasSpeech(_ samples: [Float]) throws -> Bool {
        try Self.check(transcribe_vad_run(voiceDetector, samples, Int32(samples.count), nil))
        var result = transcribe_vad_result()
        transcribe_vad_result_init(&result)
        try Self.check(transcribe_vad_get_result(voiceDetector, &result))
        return result.n_segments > 0
    }

    func listen(to samples: [Float]) throws {
        var options = transcribe_run_params()
        transcribe_run_params_init(&options)
        let terms = vocabulary.map { strdup($0) }, code = strdup(language)
        defer { (terms + [code]).forEach { free($0) } }
        var pointers = terms.map { UnsafePointer($0) }
        options.language = UnsafePointer(code)
        try pointers.withUnsafeMutableBufferPointer { words in
            options.vocabulary = UnsafePointer(words.baseAddress)
            options.n_vocabulary = Int32(words.count)
            try Self.check(transcribe_run(session, samples, Int32(samples.count), &options))
        }
    }

    private func word(_ index: Int32) -> RecognisedWord? {
        var word = transcribe_word()
        transcribe_word_init(&word)
        guard transcribe_get_word(session, index, &word) == TRANSCRIBE_OK, let text = word.text else { return nil }
        return RecognisedWord(
            String(cString: text).trimmingCharacters(in: .whitespaces),
            start: Double(word.t0_ms) / 1000, end: Double(word.t1_ms) / 1000)
    }

    /// Whisper only times whole sentences, so their words share the time by their length.
    private func wordsInSegment(_ index: Int32) -> [RecognisedWord] {
        var segment = transcribe_segment()
        transcribe_segment_init(&segment)
        guard transcribe_get_segment(session, index, &segment) == TRANSCRIBE_OK, let text = segment.text else { return [] }
        let words = String(cString: text).split(whereSeparator: \.isWhitespace), length = words.reduce(0) { $0 + $1.count }
        let start = Double(segment.t0_ms) / 1000, duration = Double(segment.t1_ms) / 1000 - start
        var position = 0
        return words.map { word in
            let from = start + duration * Double(position) / Double(length)
            position += word.count
            return RecognisedWord(String(word), start: from, end: start + duration * Double(position) / Double(length))
        }
    }

    private static func check(_ status: transcribe_status) throws {
        guard status == TRANSCRIBE_OK else { throw Failure(String(cString: transcribe_status_string(Int32(status.rawValue)))) }
    }
}
