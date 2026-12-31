import Carbon.HIToolbox

/// The shortcuts, which work in every app. Registering them needs no permission from macOS.
final class Shortcuts {
    var onPress: (Language) -> Void = { _ in }
    var onRelease: (Language) -> Void = { _ in }

    /// Returns the languages whose shortcut is already taken by another app.
    func register() -> [Language] {
        let kinds = [kEventHotKeyPressed, kEventHotKeyReleased].map {
            EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32($0))
        }
        InstallEventHandler(
            GetApplicationEventTarget(), handleShortcut, kinds.count, kinds,
            Unmanaged.passUnretained(self).toOpaque(), nil
        )
        return Language.allCases.enumerated().filter { index, language in
            var hotKey: EventHotKeyRef?
            let id = EventHotKeyID(signature: 0x5045_5355, id: UInt32(index))
            let status = RegisterEventHotKey(
                UInt32(language.shortcutKey), UInt32(controlKey | shiftKey), id, GetApplicationEventTarget(), 0, &hotKey
            )
            return status != noErr
        }.map(\.element)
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
    guard status == noErr, Int(id.id) < Language.allCases.count else { return OSStatus(eventNotHandledErr) }

    let shortcuts = Unmanaged<Shortcuts>.fromOpaque(context).takeUnretainedValue()
    let language = Language.allCases[Int(id.id)]
    if GetEventKind(event) == UInt32(kEventHotKeyPressed) {
        shortcuts.onPress(language)
    } else {
        shortcuts.onRelease(language)
    }
    return noErr
}
