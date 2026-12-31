import Carbon.HIToolbox
import Foundation
import TomCore
import Testing

struct ShortcutTests {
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

    @Test func remembersNewShortcutsUntilTheyAreReset() throws {
        let name = "TomTests-\(UUID().uuidString)"
        let defaults = try #require(UserDefaults(suiteName: name))
        defer { defaults.removePersistentDomain(forName: name) }
        let settings = Settings(defaults)
        let shortcut = Shortcut(key: UInt32(kVK_F5), modifiers: 0)
        settings.setShortcut(shortcut, for: .dictateEnglish)
        #expect(settings.shortcut(for: .dictateEnglish) == shortcut)
        #expect(settings.shortcut(for: .dictateTanglish) == ShortcutAction.dictateTanglish.defaultShortcut)
        settings.useDefaultShortcuts()
        #expect(settings.shortcut(for: .dictateEnglish) == ShortcutAction.dictateEnglish.defaultShortcut)
    }

    @Test func startsWithSensibleSettings() throws {
        let settings = Settings(try #require(UserDefaults(suiteName: "TomTests-\(UUID().uuidString)")))
        #expect(settings.holdsToTalk && settings.historyLength == .month && settings.microphone == nil)
        #expect(settings.shortcut(for: .dictateEnglish)?.isSingleModifier == true)
        #expect(settings.shortcut(for: .dictateTanglish)?.isSingleModifier == true)
        #expect(settings.shortcut(for: .dictateEnglish) != settings.shortcut(for: .dictateTanglish))
        #expect(settings.shortcut(for: .recordMeeting) == nil)
    }
}
