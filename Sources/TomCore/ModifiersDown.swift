import AppKit
import Carbon.HIToolbox

/// Follows which modifier keys are down. Without a permission, macOS says that an Option key is down, but not which one.
public struct ModifiersDown {
    private var keys: Set<UInt16> = []

    public init() {}

    /// Takes the next change of a modifier key. Returns whether it pressed that key while no other one was down.
    public mutating func pressesAlone(_ key: UInt16, _ flags: NSEvent.ModifierFlags) -> Bool {
        keys = keys.filter { Self.flag(of: $0).map(flags.contains) ?? false }
        guard let flag = Self.flag(of: key), flags.contains(flag) else { return false }
        // The flag stays while the same key on the other side is still down.
        if keys.remove(key) != nil { return false }
        keys.insert(key)
        return keys.count == 1 && flags.isDisjoint(with: Self.all.subtracting(flag))
    }

    private static let all: NSEvent.ModifierFlags = [.command, .option, .control, .shift, .function]

    private static func flag(of key: UInt16) -> NSEvent.ModifierFlags? {
        switch Int(key) {
        case kVK_Command, kVK_RightCommand: .command
        case kVK_Option, kVK_RightOption: .option
        case kVK_Control, kVK_RightControl: .control
        case kVK_Shift, kVK_RightShift: .shift
        case kVK_Function: .function
        default: nil
        }
    }
}
