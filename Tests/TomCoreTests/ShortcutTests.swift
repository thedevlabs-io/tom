import Carbon.HIToolbox
import Foundation
import TomCore
import Testing

final class ShortcutTests {
    /// In a temporary folder, so that nothing stays in the Library.
    private let file = FileManager.default.temporaryDirectory.appending(path: "TomTests-\(UUID().uuidString)")
    private let settings: Settings

    init() throws {
        settings = Settings(try #require(UserDefaults(suiteName: file.path)))
    }

    deinit { try? FileManager.default.removeItem(at: file.appendingPathExtension("plist")) }

    @Test(arguments: [
        (kVK_Space, controlKey | shiftKey, "⌃⇧Space"), (kVK_F5, 0, "F5"), (kVK_LeftArrow, optionKey | cmdKey, "⌥⌘←"),
        (kVK_RightOption, 0, "Right ⌥"), (kVK_Function, 0, "fn"),
    ])
    func hasAReadableName(key: Int, modifiers: Int, name: String) {
        #expect(Shortcut(key: UInt32(key), modifiers: UInt32(modifiers)).name == name)
    }

    @Test func leavesKeysAloneThatPeopleTypeWith() {
        #expect(Shortcut(key: UInt32(kVK_ANSI_T), modifiers: UInt32(cmdKey)).isUsable)
        #expect(Shortcut(key: UInt32(kVK_F5), modifiers: 0).isUsable)
        #expect(!Shortcut(key: UInt32(kVK_ANSI_T), modifiers: UInt32(shiftKey)).isUsable)
    }

    @Test func remembersNewShortcutsUntilTheyAreReset() {
        let shortcut = Shortcut(key: UInt32(kVK_F5), modifiers: 0)
        settings.setShortcut(shortcut, for: .dictateEnglish)
        #expect(settings.shortcut(for: .dictateEnglish) == shortcut)
        #expect(settings.shortcut(for: .dictateTanglish) == ShortcutAction.dictateTanglish.defaultShortcut)
        settings.useDefaultShortcuts()
        #expect(settings.shortcut(for: .dictateEnglish) == ShortcutAction.dictateEnglish.defaultShortcut)
    }

    @Test func startsWithSensibleSettings() {
        #expect(settings.holdsToTalk && settings.historyLength == .month && settings.microphone == nil)
        #expect(settings.shortcut(for: .dictateEnglish)?.isSingleModifier == true)
        #expect(settings.shortcut(for: .dictateTanglish)?.isSingleModifier == true)
        #expect(settings.shortcut(for: .dictateEnglish) != settings.shortcut(for: .dictateTanglish))
        #expect(settings.shortcut(for: .recordMeeting) == nil)
    }
}
