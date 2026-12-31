import Foundation
import TomCore
import Testing

final class StorageTests {
    private let folder = FileManager.default.temporaryDirectory.appending(path: "TomTests-\(UUID().uuidString)")

    deinit { try? FileManager.default.removeItem(at: folder) }

    @Test func keepsDictationsNewestFirst() throws {
        let history = DictationHistory(folder: folder)
        #expect(try history.all().isEmpty)
        try history.add(dictation("first", daysAgo: 1), keeping: .month)
        try history.add(dictation("second", daysAgo: 0), keeping: .month)
        #expect(try history.all().map(\.text) == ["second", "first"])
    }

    @Test func forgetsDictationsThatAreTooOld() throws {
        let history = DictationHistory(folder: folder)
        try history.add(dictation("old", daysAgo: 8), keeping: .forever)
        try history.add(dictation("new", daysAgo: 0), keeping: .forever)
        #expect(try history.all().count == 2)
        try history.deleteOld(keeping: .week)
        #expect(try history.all().map(\.text) == ["new"])
        try history.deleteOld(keeping: .nothing)
        #expect(try history.all().isEmpty)
    }

    @Test func deletesOneOrAll() throws {
        let history = DictationHistory(folder: folder)
        let wrong = dictation("wrong", daysAgo: 0)
        for item in [dictation("a", daysAgo: 0), wrong, dictation("b", daysAgo: 0)] { try history.add(item, keeping: .month) }
        try history.delete(wrong.id)
        #expect(try history.all().map(\.text) == ["b", "a"])
        try history.deleteAll()
        #expect(try history.all().isEmpty)
    }

    @Test func changesADictation() throws {
        let history = DictationHistory(folder: folder)
        let wrong = dictation("midweed", daysAgo: 0)
        for item in [wrong, dictation("other", daysAgo: 0)] { try history.add(item, keeping: .month) }
        try history.change("midweek", of: wrong.id)
        #expect(try history.all().map(\.text) == ["other", "midweek"])
    }

    @Test func keepsOnlyTheNewestEditOfAParagraph() throws {
        let store = MeetingStore(folder: folder), meeting = Meeting(title: "Call", language: .english)
        try store.save(meeting)
        try store.add([MeetingLine(speaker: .you, start: 1, end: 2, text: "midweed")], to: meeting.id)
        for text in ["mid week", "midweek"] {
            let paragraphs = MeetingText.paragraphs(from: try store.lines(of: meeting.id), edits: try store.edits(of: meeting.id), in: .english)
            try store.add(MeetingEdit(paragraphs[0], text: text), to: meeting.id)
        }
        #expect(try store.edits(of: meeting.id).map(\.text) == ["midweek"])
    }

    @Test func keepsTheVocabulary() throws {
        let store = VocabularyStore(folder: folder), words = [VocabularyWord("Karthik", insteadOf: ["car thick"])]
        #expect(try store.load().words.isEmpty)
        try store.save(words)
        #expect(try store.load().words == words)
    }

    @Test func losesNothingWhenDictationsEndTogether() async throws {
        let history = DictationHistory(folder: folder)
        try await withThrowingTaskGroup(of: Void.self) { group in
            for number in 0..<20 {
                group.addTask { try history.add(SavedDictation(language: .english, text: "\(number)"), keeping: .month) }
            }
            try await group.waitForAll()
        }
        #expect(try history.all().count == 20)
    }

    @Test func onlyThisUserCanOpenTheFolder() throws {
        try DictationHistory(folder: folder).add(dictation("private", daysAgo: 0), keeping: .month)
        let permissions = try FileManager.default.attributesOfItem(atPath: folder.path)[.posixPermissions] as? Int
        #expect(permissions == 0o700)
    }

    @Test func keepsMeetingsWithTheirLines() throws {
        let store = MeetingStore(folder: folder)
        var meeting = Meeting(title: "Zoom call", language: .english)
        try store.save(meeting)
        let lines = [
            MeetingLine(speaker: .others, start: 0, end: 2, text: "Shall we start?"),
            MeetingLine(speaker: .you, start: 3, end: 4, text: "Yes."),
        ]
        for line in lines { try store.add([line], to: meeting.id) }
        #expect(try store.lines(of: meeting.id) == lines)

        meeting.title = "Weekly call"
        try store.save(meeting)
        #expect(try store.all().meetings.map(\.title) == ["Weekly call"])
        #expect(try store.lines(of: meeting.id) == lines)

        try store.delete(meeting.id)
        #expect(try store.all().meetings.isEmpty)
    }

    @Test func startsAgainAfterADamagedFileAndKeepsIt() throws {
        let history = DictationHistory(folder: folder)
        try history.add(dictation("lost", daysAgo: 0), keeping: .month)
        try Data("not a list".utf8).write(to: folder.appending(path: "dictations.json"))
        #expect(try history.all().isEmpty)
        try history.add(dictation("new", daysAgo: 0), keeping: .month)
        #expect(try history.all().map(\.text) == ["new"])
        let kept = try #require(history.fileSetAside)
        #expect(try String(contentsOf: kept, encoding: .utf8) == "not a list")
    }

    @Test func oneDamagedMeetingDoesNotHideTheOthers() throws {
        let store = MeetingStore(folder: folder)
        let good = Meeting(title: "Good", language: .english), damaged = Meeting(title: "Damaged", language: .english)
        try store.save(good)
        try store.save(damaged)
        let damagedFolder = folder.appending(path: damaged.id.uuidString)
        try Data("{".utf8).write(to: damagedFolder.appending(path: "meeting.json"))
        let found = try store.all()
        #expect(found.meetings == [good])
        #expect(found.unreadable.map(\.lastPathComponent) == [damaged.id.uuidString])
    }

    @Test func knowsWhichMeetingIsBeingRecorded() throws {
        let store = MeetingStore(folder: folder)
        let meeting = Meeting(title: "Now", language: .english), earlier = Meeting(title: "Earlier", language: .english)
        try store.save(meeting)
        try store.save(earlier)
        store.markAsRecording(meeting.id)
        #expect(store.isRecording(meeting.id))
        #expect(!store.isRecording(earlier.id))
    }

    private func dictation(_ text: String, daysAgo days: Double) -> SavedDictation {
        SavedDictation(date: .now - days * 86_400, language: .english, text: text)
    }
}
