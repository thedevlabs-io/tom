import Carbon.HIToolbox

/// What a shortcut does.
public enum ShortcutAction: String, CaseIterable, Sendable {
    case dictateEnglish
    case dictateTanglish
    case recordMeeting

    public var language: Language? {
        switch self {
        case .dictateEnglish: .english
        case .dictateTanglish: .tanglish
        case .recordMeeting: nil
        }
    }

    public var name: String {
        switch self {
        case .dictateEnglish: "Dictate in English"
        case .dictateTanglish: "Dictate in Tanglish"
        case .recordMeeting: "Start or stop recording a meeting"
        }
    }

    /// Meetings have none until the user picks one: a key pressed by accident must not start a recording.
    public var defaultShortcut: Shortcut? {
        switch self {
        case .dictateEnglish: Shortcut(key: UInt32(kVK_RightOption), modifiers: 0)
        case .dictateTanglish: Shortcut(key: UInt32(kVK_RightCommand), modifiers: 0)
        case .recordMeeting: nil
        }
    }
}

/// One key, such as the right Option key, or a key with its modifiers. In the codes that Carbon uses for shortcuts.
public struct Shortcut: Codable, Equatable, Sendable {
    public let key: UInt32
    public let modifiers: UInt32

    public init(key: UInt32, modifiers: UInt32) {
        self.key = key
        self.modifiers = modifiers
    }

    /// Whether this is a modifier key on its own.
    public var isSingleModifier: Bool { modifiers == 0 && Self.modifierKeys[Int(key)] != nil }

    /// A letter on its own can't be taken from every app: nobody could type it any more.
    public var isUsable: Bool {
        isSingleModifier || Self.functionKeys[Int(key)] != nil || modifiers & UInt32(controlKey | optionKey | cmdKey) != 0
    }

    /// Whether macOS already uses these keys, for example for Spotlight. Tom would never see them.
    public var isUsedByMacOS: Bool {
        var list: Unmanaged<CFArray>?
        guard CopySymbolicHotKeys(&list) == noErr, let shortcuts = list?.takeRetainedValue() as? [[String: Any]] else {
            return false
        }
        return shortcuts.contains {
            $0[kHISymbolicHotKeyEnabled] as? Bool == true
                && $0[kHISymbolicHotKeyCode] as? Int == Int(key)
                && $0[kHISymbolicHotKeyModifiers] as? Int == Int(modifiers)
        }
    }

    /// For example "⌃⇧Space".
    public var name: String {
        let symbols = [(controlKey, "⌃"), (optionKey, "⌥"), (shiftKey, "⇧"), (cmdKey, "⌘")]
            .filter { modifiers & UInt32($0.0) != 0 }
            .map(\.1)
        return symbols.joined() + keyName
    }

    private var keyName: String {
        Self.modifierKeys[Int(key)] ?? Self.functionKeys[Int(key)] ?? Self.namedKeys[Int(key)] ?? letter?.uppercased() ?? "Key \(key)"
    }

    /// What the key types on the current keyboard.
    private var letter: String? {
        guard let source = TISCopyCurrentASCIICapableKeyboardLayoutInputSource()?.takeRetainedValue(),
              let property = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData)
        else { return nil }
        let layout = Unmanaged<CFData>.fromOpaque(property).takeUnretainedValue() as Data
        var deadKeys: UInt32 = 0
        var length = 0
        var characters = [UniChar](repeating: 0, count: 4)
        let status = layout.withUnsafeBytes { bytes in
            UCKeyTranslate(
                bytes.bindMemory(to: UCKeyboardLayout.self).baseAddress, UInt16(key), UInt16(kUCKeyActionDisplay), 0,
                UInt32(LMGetKbdType()), OptionBits(kUCKeyTranslateNoDeadKeysMask), &deadKeys,
                characters.count, &length, &characters
            )
        }
        return status == noErr && length > 0 ? String(utf16CodeUnits: characters, count: length) : nil
    }

    private static let modifierKeys = [
        kVK_RightOption: "Right ⌥", kVK_Option: "Left ⌥", kVK_RightCommand: "Right ⌘", kVK_Command: "Left ⌘",
        kVK_RightControl: "Right ⌃", kVK_Control: "Left ⌃", kVK_RightShift: "Right ⇧", kVK_Shift: "Left ⇧", kVK_Function: "fn",
    ]
    private static let functionKeys = [
        kVK_F1: "F1", kVK_F2: "F2", kVK_F3: "F3", kVK_F4: "F4", kVK_F5: "F5", kVK_F6: "F6", kVK_F7: "F7",
        kVK_F8: "F8", kVK_F9: "F9", kVK_F10: "F10", kVK_F11: "F11", kVK_F12: "F12", kVK_F13: "F13", kVK_F14: "F14",
        kVK_F15: "F15", kVK_F16: "F16", kVK_F17: "F17", kVK_F18: "F18", kVK_F19: "F19", kVK_F20: "F20",
    ]
    private static let namedKeys = [
        kVK_Space: "Space", kVK_Return: "↩", kVK_Tab: "⇥", kVK_Delete: "⌫", kVK_ForwardDelete: "⌦", kVK_Escape: "⎋",
        kVK_LeftArrow: "←", kVK_RightArrow: "→", kVK_UpArrow: "↑", kVK_DownArrow: "↓", kVK_Home: "↖", kVK_End: "↘",
        kVK_PageUp: "⇞", kVK_PageDown: "⇟",
    ]
}
