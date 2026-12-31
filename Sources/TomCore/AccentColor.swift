import Foundation

/// A colour with parts from 0 to 1.
public struct RGB: Equatable, Sendable {
    public let red: Double
    public let green: Double
    public let blue: Double

    public static let black = RGB(0x000000)
    public static let white = RGB(0xFFFFFF)

    public init(_ hex: Int) {
        self.init(red: Double(hex >> 16 & 0xFF) / 255, green: Double(hex >> 8 & 0xFF) / 255, blue: Double(hex & 0xFF) / 255)
    }

    private init(red: Double, green: Double, blue: Double) {
        self.red = red
        self.green = green
        self.blue = blue
    }

    /// As in a drawing, such as #f47c20.
    public var hex: String {
        "#" + [red, green, blue].map { String(format: "%02x", Int(($0 * 255).rounded())) }.joined()
    }

    func mixed(with other: RGB, _ share: Double) -> RGB {
        func mix(_ own: Double, _ other: Double) -> Double { own + (other - own) * share }
        return RGB(red: mix(red, other.red), green: mix(green, other.green), blue: mix(blue, other.blue))
    }

    /// From 1 to 21, as the accessibility guidelines define it.
    func contrast(with other: RGB) -> Double {
        let light = max(brightness, other.brightness), dark = min(brightness, other.brightness)
        return (light + 0.05) / (dark + 0.05)
    }

    private var brightness: Double {
        func linear(_ part: Double) -> Double { part <= 0.04045 ? part / 12.92 : pow((part + 0.055) / 1.055, 2.4) }
        return 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
    }
}

/// The colour that Tom uses for what is active: a recording, a choice, a voice.
public enum AccentColor: String, CaseIterable, Sendable {
    case orange, red, pink, violet, blue, teal, green, graphite

    /// What the accessibility guidelines ask for.
    static let readableText = 4.5
    static let visibleMark = 3.0

    public var name: String { rawValue.capitalized }

    public var color: RGB {
        switch self {
        case .orange: RGB(0xF47C20)
        case .red: RGB(0xE5484D)
        case .pink: RGB(0xE354A0)
        case .violet: RGB(0x8E6CF0)
        case .blue: RGB(0x3E8BF5)
        case .teal: RGB(0x18A9A0)
        case .green: RGB(0x3BA55C)
        case .graphite: RGB(0x8B8A93)
        }
    }

    public func text(on surface: RGB) -> RGB { color(on: surface, contrast: Self.readableText) }

    /// The colour for icons and dots.
    public func mark(on surface: RGB) -> RGB { color(on: surface, contrast: Self.visibleMark) }

    /// Moves the colour towards black or white until it stands out enough.
    private func color(on surface: RGB, contrast: Double) -> RGB {
        let target: RGB = surface.contrast(with: .white) > surface.contrast(with: .black) ? .white : .black
        let steps = stride(from: 0.0, through: 1, by: 0.05).map { color.mixed(with: target, $0) }
        return steps.first { $0.contrast(with: surface) >= contrast } ?? target
    }

    /// A quiet version for backgrounds.
    public func tint(on surface: RGB) -> RGB { surface.mixed(with: color, 0.16) }
}
