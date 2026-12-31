import Carbon.HIToolbox
import TomCore

/// The shortcuts, which work in every app. Registering them needs no permission from macOS.
final class Shortcuts {
    var onPress: (ShortcutAction) -> Void = { _ in }
    var onRelease: (ShortcutAction) -> Void = { _ in }

    private var hotKeys: [EventHotKeyRef] = []

    init() {
        let kinds = [kEventHotKeyPressed, kEventHotKeyReleased].map {
            EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32($0))
        }
        InstallEventHandler(
            GetApplicationEventTarget(), handleShortcut, kinds.count, kinds,
            Unmanaged.passUnretained(self).toOpaque(), nil
        )
    }

    /// Replaces the current shortcuts. Returns the ones that macOS refused.
    func register(_ shortcut: (ShortcutAction) -> Shortcut) -> [Shortcut] {
        unregister()
        return ShortcutAction.allCases.enumerated().compactMap { index, action in
            let shortcut = shortcut(action)
            var hotKey: EventHotKeyRef?
            let id = EventHotKeyID(signature: 0x544F_4D20, id: UInt32(index))
            let status = RegisterEventHotKey(
                shortcut.key, shortcut.modifiers, id, GetApplicationEventTarget(), 0, &hotKey
            )
            guard status == noErr, let hotKey else { return shortcut }
            hotKeys.append(hotKey)
            return nil
        }
    }

    func unregister() {
        hotKeys.forEach { UnregisterEventHotKey($0) }
        hotKeys = []
    }
}

private func handleShortcut(
    _: EventHandlerCallRef?, event: EventRef?, context: UnsafeMutableRawPointer?
) -> OSStatus {
    guard let event, let context else { return OSStatus(eventNotHandledErr) }
    var id = EventHotKeyID()
    let status = GetEventParameter(
        event, EventParamName(kEventParamDirectObject), EventParamType(typeEventHotKeyID), nil,
        MemoryLayout<EventHotKeyID>.size, nil, &id
    )
    guard status == noErr, Int(id.id) < ShortcutAction.allCases.count else { return OSStatus(eventNotHandledErr) }

    let shortcuts = Unmanaged<Shortcuts>.fromOpaque(context).takeUnretainedValue()
    let action = ShortcutAction.allCases[Int(id.id)]
    if GetEventKind(event) == UInt32(kEventHotKeyPressed) {
        shortcuts.onPress(action)
    } else {
        shortcuts.onRelease(action)
    }
    return noErr
}
