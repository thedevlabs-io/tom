import Foundation
import TomCore

/// Turns sound into text while it is still arriving, a piece at a time.
final class Transcriber {
    private let language: Language
    private let recognition = DispatchQueue(label: "recognition", qos: .userInteractive)
    private var waitingSound: [Float] = []

    // Used on the recognition queue only.
    private var recogniser: Recogniser?
    private var words: [RecognisedWord] = []
    private var failure: Error?

    init(_ language: Language) {
        self.language = language
        attempt { [self] in recogniser = try Recogniser(language) }
    }

    func add(_ sound: [Float]) {
        waitingSound += sound
        guard let length = PieceCutter.lengthOfNextPiece(in: waitingSound) else { return }
        recognise(Array(waitingSound.prefix(length)))
        waitingSound.removeFirst(length)
    }

    /// Calls back on the recognition queue once everything added so far is recognised.
    func finish(_ completion: @escaping (Result<String, Error>) -> Void) {
        recognise(waitingSound)
        waitingSound = []
        recognition.async { [self] in
            if let failure {
                completion(.failure(failure))
            } else {
                completion(.success(language.text(from: words)))
            }
        }
    }

    private func recognise(_ sound: [Float]) {
        attempt { [self] in words += try recogniser?.words(in: sound) ?? [] }
    }

    /// The first failure ends the dictation, so later work is skipped.
    private func attempt(_ work: @escaping () throws -> Void) {
        recognition.async { [self] in
            guard failure == nil else { return }
            do { try work() } catch { failure = error }
        }
    }
}
