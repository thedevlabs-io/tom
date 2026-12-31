import Foundation
import Synchronization
import TomCore

/// Writes one dictation while it is still being spoken.
final class Transcriber {
    private let language: Language
    // A damaged vocabulary must not stop a dictation. The window tells the user about it.
    private let vocabulary = (try? VocabularyStore.standard.load()) ?? Vocabulary()
    private let onFailure: (Error) -> Void
    private let recognition = DispatchQueue(label: "recognition", qos: .userInteractive)

    // Used on the recognition queue only.
    private var pieces: PieceRecogniser?
    private var failure: Error?
    /// The words until now, or nil once they are handed over. A model that hangs blocks the queue, but not this.
    private let written = Mutex<[RecognisedWord]?>([])

    /// After a failure, called on the recognition queue, nothing more is recognised. What was written until then stays.
    init(_ language: Language, model: SpeechModel?, onFailure: @escaping (Error) -> Void) {
        self.language = language
        self.onFailure = onFailure
        attempt { [self] in
            guard let model else { throw Failure("Download a model for \(language.name) in Tom first.") }
            let recogniser = try Recogniser(model, vocabulary: vocabulary)
            pieces = PieceRecogniser(hear: recogniser.words)
        }
    }

    func add(_ sound: [Float]) {
        attempt { [self] in write(try pieces?.add(sound) ?? []) }
    }

    /// Calls back once, on any queue: when everything added so far is recognised, or with the reason why it isn't.
    func finish(within seconds: Double, _ completion: @escaping (String, Error?) -> Void) {
        attempt { [self] in write(try pieces?.finish() ?? []) }
        let handOver = { [self] (failure: Error?) in
            let words = written.withLock { written in
                defer { written = nil }
                return written
            }
            guard let words else { return }
            completion(vocabulary.corrected(language.readable(Transcript.text(of: words))), failure)
        }
        recognition.async { [self] in handOver(failure) }
        DispatchQueue.global().asyncAfter(deadline: .now() + seconds) {
            handOver(Failure("The model took too long, so some or all of the text is missing."))
        }
    }

    private func write(_ new: [RecognisedWord]) {
        written.withLock { $0? += new }
    }

    private func attempt(_ work: @escaping () throws -> Void) {
        recognition.async { [self] in
            guard failure == nil else { return }
            do { try work() } catch {
                failure = error
                onFailure(error)
            }
        }
    }
}
