import Foundation
import TomCore

/// Writes one dictation while it is still being spoken.
final class Transcriber {
    private let language: Language
    // A damaged vocabulary must not stop a dictation. The window tells the user about it.
    private let vocabulary = (try? VocabularyStore.standard.load()) ?? Vocabulary()
    private let onFailure: (Error) -> Never
    private let recognition = DispatchQueue(label: "recognition", qos: .userInteractive)

    // Used on the recognition queue only.
    private var pieces: PieceRecogniser?
    private var words: [RecognisedWord] = []

    init(_ language: Language, model: SpeechModel?, onFailure: @escaping (Error) -> Never) {
        self.language = language
        self.onFailure = onFailure
        attempt { [self] in
            guard let model else { throw Failure("Download a model for \(language.name) in Tom first.") }
            let recogniser = try Recogniser(model, vocabulary: vocabulary)
            pieces = PieceRecogniser(hear: recogniser.words)
        }
    }

    func add(_ sound: [Float]) {
        attempt { [self] in words += try pieces?.add(sound) ?? [] }
    }

    /// Calls back on the recognition queue once everything added so far is recognised.
    func finish(_ completion: @escaping (String) -> Void) {
        attempt { [self] in
            words += try pieces?.finish() ?? []
            completion(vocabulary.corrected(language.readable(Transcript.text(of: words))))
        }
    }

    private func attempt(_ work: @escaping () throws -> Void) {
        recognition.async { [onFailure] in
            do { try work() } catch { onFailure(error) }
        }
    }
}
