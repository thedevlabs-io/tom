import CoreGraphics

/// Where the badge floats while Tom records.
public enum BadgePosition: String, CaseIterable, Sendable {
    case topLeft, top, topRight, bottomLeft, bottom, bottomRight

    public static let height = 24.0
    private static let margin = 12.0
    private static let gap = 6.0

    public var name: String {
        switch self {
        case .topLeft: "Top left"
        case .top: "Top"
        case .topRight: "Top right"
        case .bottomLeft: "Bottom left"
        case .bottom: "Bottom"
        case .bottomRight: "Bottom right"
        }
    }

    public var isAtTop: Bool { [.topLeft, .top, .topRight].contains(self) }

    /// How far to the right it is, from 0 to 1.
    public var alignment: Double {
        switch self {
        case .topLeft, .bottomLeft: 0
        case .top, .bottom: 0.5
        case .topRight, .bottomRight: 1
        }
    }

    /// The lower left corner of a badge, on a screen without its menu bar and Dock. A second badge goes in row 1, further
    /// from the edge.
    public func origin(width: Double, in area: CGRect, row: Int) -> CGPoint {
        let x = area.minX + Self.margin + alignment * (area.width - 2 * Self.margin - width)
        let distance = Self.margin + Double(row) * (Self.height + Self.gap)
        return CGPoint(x: x, y: isAtTop ? area.maxY - distance - Self.height : area.minY + distance)
    }
}
