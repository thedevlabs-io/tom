import CoreText
import SwiftUI
import TomCore

/// The Dev Labs look: near-black surfaces, the Geist typeface, and one accent colour that the user can choose.
enum Theme {
    static let background = color(dark: 0x0E0E10, light: 0xF4F3F1)
    static let sidebar = color(dark: 0x131316, light: 0xEBE9E4)
    static let card = color(dark: 0x1A1A1D, light: 0xFFFDFA)
    /// The chosen item in the sidebar.
    static let selected = color(dark: 0x26262B, light: 0xFFFDFA)
    static let raised = color(dark: 0x26262B, light: 0xECEAE6)
    static let text = color(dark: 0xF4F3F1, light: 0x0E0E10)
    static let muted = color(dark: 0xA3A09A, light: 0x5A5960)
    static let border = color(dark: 0x2B2B31, light: 0xDCDAD5)
    static let danger = color(dark: 0xFF8A80, light: 0xB3261E)

    static let title = sans(22, .semibold)

    static func sans(_ size: Double, _ weight: Font.Weight = .regular) -> Font { .custom("Geist", size: size).weight(weight) }
    static func mono(_ size: Double, _ weight: Font.Weight = .regular) -> Font { .custom("Geist Mono", size: size).weight(weight) }

    /// The fonts come with the app, so other apps don't see them.
    static func registerFonts() {
        let fonts = ["Geist", "GeistMono"].compactMap { Bundle.main.url(forResource: $0, withExtension: "ttf") }
        CTFontManagerRegisterFontURLs(fonts as CFArray, .process, true, nil)
    }

    private static func color(dark: Int, light: Int) -> Color { color(dark: RGB(dark), light: RGB(light)) }

    static func color(dark: RGB, light: RGB) -> Color {
        Color(nsColor: NSColor(name: nil) { NSColor($0.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light) })
    }
}

/// Small corners, as in the VS Code extensions of The Dev Labs.
enum Corner {
    static let card = 8.0
    static let control = 6.0
    static let mark = 4.0
}

/// The colour that the user chose. It marks what is active, such as a recording; buttons and text stay neutral. Views take
/// it from their environment, so that they change with it.
struct Accent {
    let fill: Color
    let text: Color
    /// A quiet version for backgrounds.
    let soft: Color

    init(_ color: AccentColor) {
        fill = Theme.color(dark: color.mark(on: RGB(0x1A1A1D)), light: color.mark(on: RGB(0xEBE9E4)))
        text = Theme.color(dark: color.text(on: RGB(0x1A1A1D)), light: color.text(on: RGB(0xEBE9E4)))
        soft = Theme.color(dark: color.tint(on: RGB(0x1A1A1D)), light: color.tint(on: RGB(0xFFFDFA)))
    }
}

extension EnvironmentValues {
    var accent: Accent {
        get { self[AccentKey.self] }
        set { self[AccentKey.self] = newValue }
    }
}

private struct AccentKey: EnvironmentKey {
    static let defaultValue = Accent(.orange)
}

public extension NSColor {
    convenience init(_ color: RGB) {
        self.init(srgbRed: color.red, green: color.green, blue: color.blue, alpha: 1)
    }
}

/// A value that belongs to one view. SwiftUI's own @State needs Xcode to build.
final class Local<Value>: ObservableObject {
    @Published var value: Value

    init(_ value: Value) {
        self.value = value
    }
}
