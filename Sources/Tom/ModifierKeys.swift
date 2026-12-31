import AppKit
import TomCore

/// Notices when a modifier key is used on its own, in any app. macOS tells every app about modifier keys without a
/// permission, but not about the other ones.
final class ModifierKeys {
    var actions: [UInt16: ShortcutAction] = [:] { didSet { held = nil } }
    /// Whether the user holds the key for as long as the action lasts. Otherwise a tap starts it.
    var isHeld: (ShortcutAction) -> Bool = { _ in true }
    var onPress: (ShortcutAction) -> Void = { _ in }
    var onRelease: (ShortcutAction) -> Void = { _ in }
    var onCancel: (ShortcutAction) -> Void = { _ in }

    /// Long enough to tell ⌘C from a held ⌘, and short enough not to miss the first word.
    private static let shortestHold = 0.12
    /// Another key this soon makes it a combination, such as ⌘C. Later it is an accident, which must not throw away what
    /// the user has said.
    private static let combinationTime = 1.0

    private struct Held {
        let key: UInt16
        let action: ShortcutAction
        let otherPresses: UInt32
        let start = Date.now
        var isReported = false
    }

    private var modifiers = ModifiersDown()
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
        let isAlone = modifiers.pressesAlone(event.keyCode, event.modifierFlags)
        if let held {
            if event.keyCode == held.key { release(held) } else if couldBeCombination(held) { cancel(held) }
        } else if let action = actions[event.keyCode], isAlone {
            held = Held(key: event.keyCode, action: action, otherPresses: Self.otherPresses)
            guard isHeld(action) else { return }
            timer = .scheduledTimer(withTimeInterval: Self.shortestHold, repeats: true) { [unowned self] _ in check() }
        }
    }

    /// Other keys and clicks aren't reported without a permission, but macOS says how many there were.
    private func check() {
        guard let held else { return }
        guard couldBeCombination(held) else { timer?.invalidate(); return }
        if Self.otherPresses != held.otherPresses { return cancel(held) }
        if !held.isReported {
            self.held?.isReported = true
            onPress(held.action)
        }
    }

    private func release(_ held: Held) {
        if couldBeCombination(held), Self.otherPresses != held.otherPresses { return cancel(held) }
        self.held = nil
        if !isHeld(held.action) {
            onPress(held.action)
        } else if held.isReported {
            onRelease(held.action)
        }
    }

    private func cancel(_ held: Held) {
        self.held = nil
        if held.isReported { onCancel(held.action) }
    }

    /// A tap counts only if nothing else was pressed, however long it takes.
    private func couldBeCombination(_ held: Held) -> Bool {
        !isHeld(held.action) || Date.now.timeIntervalSince(held.start) < Self.combinationTime
    }

    private static var otherPresses: UInt32 {
        CGEventSource.counterForEventType(.combinedSessionState, eventType: .keyDown)
            &+ CGEventSource.counterForEventType(.combinedSessionState, eventType: .leftMouseDown)
    }
}
