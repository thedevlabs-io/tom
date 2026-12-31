import Foundation
import TomCore

/// Turns sound into text while it is still arriving, a piece at a time.
final class Transcriber {
    private let language: Language
    private let onFailure: (Error) -> Never
    private let recognition = DispatchQueue(label: "recognition", qos: .userInteractive)

    // Used on the recognition queue only.
    private var recogniser: Recogniser?
    private var waitingSound: [Float] = []
    private var transcript = Transcript()

    init(_ language: Language, onFailure: @escaping (Error) -> Never) {
        self.language = language
        self.onFailure = onFailure
        attempt { [self] in recogniser = try Recogniser(language) }
    }

    func add(_ sound: [Float]) {
        attempt { [self] in
            waitingSound += sound
            while waitingSound.count > PieceCutter.longestPiece { try writeFirstPiece() }
        }
    }

    /// Calls back on the recognition queue once everything added so far is recognised.
    func finish(_ completion: @escaping (String) -> Void) {
        attempt { [self] in
            transcript.add(try words(in: waitingSound))
            completion(language.finalText(of: transcript))
        }
    }

    /// Hears the piece twice: first to find where to cut it, then only the part before the cut. The times that tinyasr
    /// gives are too rough to say which words belong to that part.
    private func writeFirstPiece() throws {
        let piece = Array(waitingSound.prefix(PieceCutter.longestPiece))
        let cut = PieceCutter.cut(piece, heard: try words(in: piece))
        transcript.add(try words(in: Array(piece.prefix(cut.length))), endingAt: cut)
        waitingSound.removeFirst(cut.length)
    }

    private func words(in sound: [Float]) throws -> [RecognisedWord] {
        try recogniser?.words(in: sound) ?? []
    }

    private func attempt(_ work: @escaping () throws -> Void) {
        recognition.async { [onFailure] in
            do { try work() } catch { onFailure(error) }
        }
    }
}
