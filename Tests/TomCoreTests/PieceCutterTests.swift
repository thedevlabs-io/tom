import TomCore
import Testing

struct PieceCutterTests {
    private let second = PieceCutter.sampleRate

    @Test func keepsAShortRecordingWhole() {
        #expect(PieceCutter.lengthOfNextPiece(in: []) == nil)
        #expect(PieceCutter.lengthOfNextPiece(in: speech(seconds: 10)) == nil)
    }

    @Test func cutsInThePauseBetweenWords() throws {
        var samples = speech(seconds: 12)
        let pause = 8 * second..<8 * second + second * 3 / 10
        samples.replaceSubrange(pause, with: repeatElement(0, count: pause.count))
        let length = try #require(PieceCutter.lengthOfNextPiece(in: samples))
        #expect(pause.contains(length))
    }

    @Test func neverMakesAPieceLongerThanTenSeconds() {
        var samples = speech(seconds: 60)
        var pieces: [Int] = []
        while let length = PieceCutter.lengthOfNextPiece(in: samples) {
            pieces.append(length)
            samples.removeFirst(length)
        }
        pieces.append(samples.count)
        #expect(pieces.allSatisfy { $0 > 0 && $0 <= 10 * second })
        #expect(pieces.reduce(0, +) == 60 * second)
    }

    private func speech(seconds: Int) -> [Float] {
        (0..<seconds * second).map { $0.isMultiple(of: 2) ? 0.5 : -0.5 }
    }
}
