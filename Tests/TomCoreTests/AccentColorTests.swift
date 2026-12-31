@testable import TomCore
import Testing

struct AccentColorTests {
    /// The cards and the sidebar, dark and light.
    private let surfaces = [RGB(0x1A1A1D), RGB(0x131316), RGB(0xFFFDFA), RGB(0xEBE9E4)]

    @Test(arguments: AccentColor.allCases)
    func isReadableAsTextEverywhere(accent: AccentColor) {
        for surface in surfaces { #expect(accent.text(on: surface).contrast(with: surface) >= AccentColor.readable) }
    }

    @Test(arguments: AccentColor.allCases)
    func canBeSeenOnTheDarkBadgeAndBothWindows(accent: AccentColor) {
        for surface in [RGB(0x0E0E10)] + surfaces { #expect(accent.color.contrast(with: surface) >= 2) }
    }

    @Test func measuresContrastLikeTheGuidelines() {
        #expect(abs(RGB.black.contrast(with: .white) - 21) < 0.01)
        #expect(RGB.white.contrast(with: .white) == 1)
    }
}
