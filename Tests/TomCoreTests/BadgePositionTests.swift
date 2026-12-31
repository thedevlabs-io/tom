import CoreGraphics
import TomCore
import Testing

struct BadgePositionTests {
    /// A second screen, to the right of the first one.
    private let area = CGRect(x: 2000, y: 100, width: 1000, height: 600)

    @Test(arguments: BadgePosition.allCases)
    func staysOnItsScreen(position: BadgePosition) {
        for row in 0...1 {
            let origin = position.origin(width: 214, in: area, row: row)
            #expect(area.contains(CGRect(origin: origin, size: CGSize(width: 214, height: BadgePosition.height))))
        }
    }

    @Test func isAtTheTopRightCorner() {
        #expect(BadgePosition.topRight.origin(width: 200, in: area, row: 0) == CGPoint(x: 2784, y: 644))
    }

    @Test(arguments: BadgePosition.allCases)
    func makesRoomForASecondBadge(position: BadgePosition) {
        let first = position.origin(width: 214, in: area, row: 0), second = position.origin(width: 116, in: area, row: 1)
        #expect(abs(first.y - second.y) >= BadgePosition.height)
    }
}
