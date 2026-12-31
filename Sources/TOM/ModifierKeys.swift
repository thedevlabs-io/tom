import AppKit
import Carbon.HIToolbox
import TomCore

/// Notices when a modifier key is held on its own, in any app. macOS tells every app about modifier keys without a
/// permission, but not about the other ones.
final class ModifierKeys {
    var actions: [UInt16: ShortcutAction] = [:] { didSet { held = nil } }
    var onPress: (ShortcutAction) -> Void = { _ in }
    var onRelease: (ShortcutAction) -> Void = { _ in }
    var onCancel: (ShortcutAction) -> Void = { _ in }

    /// Long enough to tell ⌘C from a held ⌘, and short enough not to miss the first word.
    private static let shortestHold = 0.12

    private struct Held {
        let key: UInt16
        let action: ShortcutAction
        let otherPresses: UInt32
        var isReported = false
    }

    private var held: Held? { didSet { if held == nil { timer?.invalidate() } } }
    private var timer: Timer?
    private var monitors: [Any?] = []

    init() {
        monitors = [
            NSEvent.addGlobalMonitorForEvents(matching: .flagsChanged) { [unowned self] in change($0) },
            NSEvent.addLocalMonitorForEvents(matching: .flagsChanged) { [unowned self] in change($0); return $0 },
        ]
    }

    private func change(_ event: NSEvent) {
        if let held {
            if event.keyCode == held.key { release() } else { cancel() }
        } else if let action = actions[event.keyCode], Self.isAlone(event) {
            held = Held(key: event.keyCode, action: action, otherPresses: Self.otherPresses)
            timer = .scheduledTimer(withTimeInterval: Self.shortestHold, repeats: true) { [unowned self] _ in check() }
        }
    }

    /// Other keys and clicks aren't reported without a permission, but macOS says how many there were.
    private func check() {
        guard let held else { return }
        if Self.otherPresses != held.otherPresses { return cancel() }
        if !held.isReported {
            self.held?.isReported = true
            onPress(held.action)
        }
    }

    private func release() {
        guard let held else { return }
        if Self.otherPresses != held.otherPresses { return cancel() }
        self.held = nil
        if held.isReported { onRelease(held.action) }
    }

    private func cancel() {
        guard let held else { return }
        self.held = nil
        if held.isReported { onCancel(held.action) }
    }

    private static var otherPresses: UInt32 {
        CGEventSource.counterForEventType(.combinedSessionState, eventType: .keyDown)
            &+ CGEventSource.counterForEventType(.combinedSessionState, eventType: .leftMouseDown)
    }

    /// Whether this event is the press of a modifier key while no other one is down.
    private static func isAlone(_ event: NSEvent) -> Bool {
        let down = event.modifierFlags.intersection([.command, .option, .control, .shift, .function])
        return down == flags[Int(event.keyCode)]
    }

    private static let flags: [Int: NSEvent.ModifierFlags] = [
        kVK_Command: .command, kVK_RightCommand: .command, kVK_Option: .option, kVK_RightOption: .option,
        kVK_Control: .control, kVK_RightControl: .control, kVK_Shift: .shift, kVK_RightShift: .shift, kVK_Function: .function,
    ]
}
