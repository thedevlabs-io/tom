import Foundation
import TomCore
import Testing

struct VolumeTests {
    @Test func makesQuietSpeechLoud() {
        let quiet = tone(0.004, seconds: 1), loud = tone(0.6, seconds: 1)
        #expect(abs(loudest(Volume.raised(quiet)) - 0.12 * 1.0) < 0.01)
        #expect(Volume.raised(loud) == loud)
    }

    @Test func findsShortWordsInALongSilence() {
        let silence = [Float](repeating: 0, count: 16_000 * 8)
        #expect(loudest(Volume.raised(silence + tone(0.05, seconds: 0.4) + silence)) > 0.4)
        #expect(Volume.raised(silence) == silence)
        #expect(Volume.raised([]).isEmpty)
    }

    @Test func isNotFooledByAKnock() {
        let knock = tone(1, seconds: 0.05)
        #expect(loudest(Volume.raised(tone(0.03, seconds: 2) + knock)) > 10)
    }

    private func tone(_ height: Float, seconds: Double) -> [Float] {
        (0..<Int(seconds * 16_000)).map { height * sin(Float($0) * 0.3) }
    }

    private func loudest(_ sound: [Float]) -> Float { sound.map(abs).max() ?? 0 }
}
