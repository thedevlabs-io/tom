import CTranscribe
import Foundation
import TomCore

/// transcribe.cpp with one model loaded. It runs on the graphics processor, in a process of its own (`--engine`).
final class Engine {
    /// Where the model couldn't understand what was said.
    private static let gap = "[…]"
    private static let shortestPart = 2 * PieceCutter.sampleRate

    private let session: OpaquePointer
    private let voiceDetector: OpaquePointer
    private let language: String
    private let vocabulary: [String]

    /// Answers one piece of sound after the other, until Tom closes the connection.
    static func run() -> Never {
        endWithParent()
        do {
            guard let start = try EnginePipe.readStart(from: .standardInput) else { _exit(64) }
            let engine = try Engine(start)
            EnginePipe.write(.ready, to: .standardOutput)
            var isOpen = true
            while isOpen {
                // Without a pool for each piece, its sound stays in memory: 100 MB for ten minutes of a meeting.
                try autoreleasepool {
                    guard let samples = try EnginePipe.readSound(from: .standardInput) else { return isOpen = false }
                    EnginePipe.write(.words(try engine.words(in: samples)), to: .standardOutput)
                }
            }
        } catch {
            EnginePipe.write(.problem(error.localizedDescription), to: .standardOutput)
        }
        // The frameworks sometimes crash while they are taken down, and nobody needs that.
        _exit(0)
    }

    /// Even when it is stuck in the middle of a piece, so that it doesn't keep its memory for ever.
    private static func endWithParent() {
        let parent = DispatchSource.makeProcessSource(identifier: getppid(), eventMask: .exit, queue: .global())
        parent.setEventHandler { _exit(0) }
        parent.resume()
        watch = parent
    }

    private static var watch: DispatchSourceProcess?

    private init(_ start: EngineStart) throws {
        transcribe_log_set({ _, _, _ in }, nil)
        var session: OpaquePointer?, detector: OpaquePointer?, detection: OpaquePointer?
        try Self.check(transcribe_open(start.model, nil, nil, &session))
        try Self.check(transcribe_model_load_file(start.voiceDetector, nil, &detector))
        try Self.check(transcribe_vad_session_init(detector, nil, &detection))
        guard let session, let detection else { throw Failure("The model didn’t load.") }
        self.session = session
        voiceDetector = detection
        language = start.language
        let takesWords = transcribe_model_supports(transcribe_get_model(session), TRANSCRIBE_FEATURE_VOCABULARY)
        vocabulary = takesWords ? start.vocabulary : []
        if start.warmsUp { _ = try listen(to: [Float](repeating: 0, count: PieceCutter.sampleRate)) }
    }

    private func words(in samples: [Float]) throws -> [RecognisedWord] {
        // These models write invented sentences when nobody speaks.
        let speech = try findSpeech(in: samples)
        guard let first = speech.first, let last = speech.last else { return [] }
        let whole = try listen(to: samples) ? heardWords(during: speech) : nil
        if let whole, !MissedSpeech.isLikely(in: whole, during: speech) { return whole }

        // The model skipped a sentence, or repeated itself until it ran out of room. Half of the sound often helps.
        guard samples.count >= 2 * Self.shortestPart else {
            return whole ?? [RecognisedWord(Self.gap, start: first.lowerBound, end: last.upperBound)]
        }
        let middle = Self.pause(in: speech, nearestTo: samples.count / 2), start = Double(middle) / Double(PieceCutter.sampleRate)
        let halves = try words(in: Array(samples[..<middle])) + words(in: Array(samples[middle...])).map {
            RecognisedWord($0.text, start: $0.start + start, end: $0.end + start)
        }
        if let whole, !Transcript.saysMore(halves, than: whole) { return whole }
        return halves
    }

    /// When somebody speaks, in seconds.
    private func findSpeech(in samples: [Float]) throws -> [Range<Double>] {
        guard !samples.isEmpty else { return [] }
        try Self.check(transcribe_vad_run(voiceDetector, samples, Int32(samples.count), nil))
        var result = transcribe_vad_result()
        transcribe_vad_result_init(&result)
        try Self.check(transcribe_vad_get_result(voiceDetector, &result))
        return try (0..<result.n_segments).map { index in
            var segment = transcribe_vad_segment()
            transcribe_vad_segment_init(&segment)
            try Self.check(transcribe_vad_get_segment(voiceDetector, index, &segment))
            let rate = Double(PieceCutter.sampleRate)
            return Double(segment.start_sample) / rate..<Double(segment.end_sample) / rate
        }
    }

    /// Returns whether the model came to an end.
    private func listen(to samples: [Float]) throws -> Bool {
        var options = transcribe_run_params()
        transcribe_run_params_init(&options)
        let terms = vocabulary.map { strdup($0) }, code = strdup(language)
        defer { (terms + [code]).forEach { free($0) } }
        var pointers = terms.map { UnsafePointer($0) }
        options.language = UnsafePointer(code)
        let status = pointers.withUnsafeMutableBufferPointer { words in
            options.vocabulary = UnsafePointer(words.baseAddress)
            options.n_vocabulary = Int32(words.count)
            return transcribe_run(session, samples, Int32(samples.count), &options)
        }
        if status == TRANSCRIBE_ERR_OUTPUT_TRUNCATED || status == TRANSCRIBE_ERR_OUTPUT_REPETITION { return false }
        try Self.check(status)
        return true
    }

    private func heardWords(during speech: [Range<Double>]) -> [RecognisedWord] {
        let words = (0..<transcribe_n_words(session)).compactMap(word)
        return words.isEmpty ? (0..<transcribe_n_segments(session)).flatMap { wordsInSegment($0, during: speech) } : words
    }

    private func word(_ index: Int32) -> RecognisedWord? {
        var word = transcribe_word()
        transcribe_word_init(&word)
        guard transcribe_get_word(session, index, &word) == TRANSCRIBE_OK, let text = word.text else { return nil }
        return RecognisedWord(
            String(cString: text).trimmingCharacters(in: .whitespaces),
            start: Double(word.t0_ms) / 1000, end: Double(word.t1_ms) / 1000)
    }

    /// Whisper only times whole sentences, and lets them last until the next one.
    private func wordsInSegment(_ index: Int32, during speech: [Range<Double>]) -> [RecognisedWord] {
        var segment = transcribe_segment()
        transcribe_segment_init(&segment)
        guard transcribe_get_segment(session, index, &segment) == TRANSCRIBE_OK, let text = segment.text else { return [] }
        let words = String(cString: text).split(whereSeparator: \.isWhitespace).map(String.init)
        return WordTimes.spread(words, over: Double(segment.t0_ms) / 1000..<Double(segment.t1_ms) / 1000, during: speech)
    }

    /// The sample in a pause between words, or `middle` if there is none near it.
    private static func pause(in speech: [Range<Double>], nearestTo middle: Int) -> Int {
        let pauses = zip(speech, speech.dropFirst()).map { Int(($0.upperBound + $1.lowerBound) / 2 * Double(PieceCutter.sampleRate)) }
        let near = pauses.filter { abs($0 - middle) < middle / 2 }
        return near.min { abs($0 - middle) < abs($1 - middle) } ?? middle
    }

    private static func check(_ status: transcribe_status) throws {
        guard status == TRANSCRIBE_OK else { throw Failure(String(cString: transcribe_status_string(Int32(status.rawValue)))) }
    }
}
