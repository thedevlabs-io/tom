import AppKit
import Carbon.HIToolbox
import TomCore
import Testing

struct ModifiersDownTests {
    @Test func noticesASingleKey() {
        #expect(presses((kVK_RightOption, .option), (kVK_RightOption, []), (kVK_RightOption, .option)) == [true, false, true])
    }

    @Test func doesNotMistakeLettingGoForAPressWhileTheOtherSideIsDown() {
        let both: [(Int, NSEvent.ModifierFlags)] = [
            (kVK_Option, .option), (kVK_RightOption, .option), (kVK_RightOption, .option), (kVK_Option, []),
        ]
        #expect(presses(both) == [true, false, false, false])
    }

    @Test func leavesCombinationsAlone() {
        let combination: [(Int, NSEvent.ModifierFlags)] = [
            (kVK_Command, .command), (kVK_Shift, [.command, .shift]), (kVK_Shift, .command), (kVK_Command, []),
        ]
        #expect(presses(combination) == [true, false, false, false])
    }

    private func presses(_ changes: (Int, NSEvent.ModifierFlags)...) -> [Bool] { presses(changes) }

    private func presses(_ changes: [(Int, NSEvent.ModifierFlags)]) -> [Bool] {
        var modifiers = ModifiersDown()
        return changes.map { modifiers.pressesAlone(UInt16($0.0), $0.1) }
    }
}
