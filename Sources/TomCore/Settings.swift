import Foundation

/// What the user can change. Every TOM process reads the same values.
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

    /// The chosen microphone's Core Audio identifier, or nil for the one that macOS uses.
    public var microphone: String? {
        get { defaults.string(forKey: "microphone") }
        nonmutating set { defaults.set(newValue, forKey: "microphone") }
    }

    public var meetingLanguage: Language {
        get { defaults.string(forKey: "meetingLanguage").flatMap(Language.init) ?? .english }
        nonmutating set { defaults.set(newValue.rawValue, forKey: "meetingLanguage") }
    }

    /// Hands changes to, or picks them up from, the other TOM processes right away.
    public func synchronise() {
        defaults.synchronize()
    }

    private func key(for action: ShortcutAction) -> String { "shortcut." + action.rawValue }
}
