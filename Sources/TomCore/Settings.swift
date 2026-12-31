import Foundation

/// What the user can change. Every Tom process reads the same values.
public struct Settings {
    private let defaults: UserDefaults

    public init(_ defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    public func shortcut(for action: ShortcutAction) -> Shortcut? {
        defaults.data(forKey: key(for: action)).flatMap { try? JSONDecoder().decode(Shortcut.self, from: $0) }
            ?? action.defaultShortcut
    }

    public func setShortcut(_ shortcut: Shortcut, for action: ShortcutAction) {
        defaults.set(try? JSONEncoder().encode(shortcut), forKey: key(for: action))
    }

    public func useDefaultShortcuts() {
        ShortcutAction.allCases.forEach { defaults.removeObject(forKey: key(for: $0)) }
    }

    /// Whether the user holds the shortcut while speaking, instead of pressing it once to start and once to stop.
    public var holdsToTalk: Bool {
        get { !defaults.bool(forKey: "pressToStartAndStop") }
        nonmutating set { defaults.set(!newValue, forKey: "pressToStartAndStop") }
    }

    public var historyLength: HistoryLength {
        get { (defaults.object(forKey: "historyDays") as? Int).flatMap(HistoryLength.init) ?? .month }
        nonmutating set { defaults.set(newValue.rawValue, forKey: "historyDays") }
    }

    /// Whether the user has been through the first steps.
    public var isSetUp: Bool {
        get { defaults.bool(forKey: "isSetUp") }
        nonmutating set { defaults.set(newValue, forKey: "isSetUp") }
    }

    public var appearance: Appearance {
        get { defaults.string(forKey: "appearance").flatMap(Appearance.init) ?? .system }
        nonmutating set { defaults.set(newValue.rawValue, forKey: "appearance") }
    }

    public var badgePosition: BadgePosition {
        get { defaults.string(forKey: "badgePosition").flatMap(BadgePosition.init) ?? .topRight }
        nonmutating set { defaults.set(newValue.rawValue, forKey: "badgePosition") }
    }

    public var accentColor: AccentColor {
        get { defaults.string(forKey: "accentColor").flatMap(AccentColor.init) ?? .orange }
        nonmutating set { defaults.set(newValue.rawValue, forKey: "accentColor") }
    }

    public var sidebarWidth: Double {
        get { defaults.object(forKey: "sidebarWidth") as? Double ?? 212 }
        nonmutating set { defaults.set(newValue, forKey: "sidebarWidth") }
    }

    /// The chosen microphone's Core Audio identifier, or nil for the one that macOS uses.
    public var microphone: String? {
        get { defaults.string(forKey: "microphone") }
        nonmutating set { defaults.set(newValue, forKey: "microphone") }
    }

    public var meetingLanguage: Language {
        get { defaults.string(forKey: "meetingLanguage").flatMap(Language.init) ?? .english }
        nonmutating set { defaults.set(newValue.rawValue, forKey: "meetingLanguage") }
    }

    /// Calls back when the user changes how a recording looks, for as long as the result is kept. The window that changes
    /// it is another process.
    public func whenLookChanges(_ react: @escaping () -> Void) -> [NSKeyValueObservation] {
        [\UserDefaults.accentColor, \.badgePosition].map { defaults.observe($0) { _, _ in react() } }
    }

    /// Hands changes to, or picks them up from, the other Tom processes right away.
    public func synchronise() {
        defaults.synchronize()
    }

    private func key(for action: ShortcutAction) -> String { "shortcut." + action.rawValue }
}

/// Whether the window is light or dark.
public enum Appearance: String, CaseIterable, Sendable {
    case system, light, dark

    public var name: String { rawValue.capitalized }
}

/// Only for noticing changes, which needs properties with the names of the settings.
private extension UserDefaults {
    @objc dynamic var accentColor: String? { string(forKey: "accentColor") }
    @objc dynamic var badgePosition: String? { string(forKey: "badgePosition") }
}
