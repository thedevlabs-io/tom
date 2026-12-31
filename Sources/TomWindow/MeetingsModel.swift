import AppKit
import TomCore
import UniformTypeIdentifiers

final class MeetingsModel: ObservableObject {
    @Published private(set) var meetings: [Meeting] = []
    @Published private(set) var recordingID: Meeting.ID?
    @Published private(set) var paragraphs: [MeetingParagraph] = []
    @Published private(set) var problem: String?
    /// Folders with a meeting that Tom can't open.
    @Published private(set) var unreadable: [URL] = []
    @Published var open: Meeting? {
        didSet {
            guard open?.id != oldValue?.id else { return }
            if !edit.leave() { edit.cancel() }
            editedID = nil
            loadParagraphs()
        }
    }
    @Published var isConfirmingDelete = false
    /// What the user is correcting. The paragraphs stay as they are until that is done.
    let edit = TextEdit()
    @Published private(set) var editedID: MeetingParagraph.ID?
    @Published var language: Language { didSet { settings.meetingLanguage = language } }

    private let store: MeetingStore
    private let settings: Settings
    private let vocabulary: VocabularyStore

    init(store: MeetingStore = .standard, settings: Settings = Settings(), vocabulary: VocabularyStore = .standard) {
        self.store = store
        self.settings = settings
        self.vocabulary = vocabulary
        language = settings.meetingLanguage
        edit.onOpenOrClose = { [unowned self] in loadParagraphs() }
        load()
    }

    var isRecording: Bool { recordingID != nil }

    func load() {
        attempt {
            let found = try store.all()
            meetings = found.meetings
            unreadable = found.unreadable
            recordingID = meetings.first { store.isRecording($0.id) }?.id
            if let id = open?.id, !meetings.contains(where: { $0.id == id }) { closeDeleted() }
        }
        loadParagraphs()
    }

    func startOrStop() {
        settings.synchronise()
        MenuBarLink.send(isRecording ? .stopMeeting : .startMeeting)
    }

    func rename(_ title: String) {
        guard var meeting = open, !title.isEmpty, title != meeting.title else { return }
        meeting.title = title
        open = meeting
        attempt {
            try store.save(meeting)
            meetings = try store.all().meetings
        }
    }

    func correct(_ paragraph: MeetingParagraph) {
        guard let id = open?.id, edit.draft == nil || editedID != paragraph.id, edit.leave() else { return }
        // Closing the other text may have brought new sentences.
        guard let paragraph = paragraphs.first(where: { $0.id == paragraph.id }) else { return }
        editedID = paragraph.id
        edit.begin(paragraph.text) { [unowned self] text in attempt { try store.add(MeetingEdit(paragraph, text: text), to: id) } }
    }

    func deleteOpen() {
        guard let id = open?.id, attempt({ try store.delete(id) }) else { return }
        closeDeleted()
        load()
    }

    /// There is nothing left to save a correction to.
    private func closeDeleted() {
        edit.cancel()
        open = nil
    }

    func copyOpen() {
        if edit.leave(), let open { Clipboard.copy(plainText(of: open)) }
    }

    func saveOpenAsFile() {
        guard edit.leave(), let open else { return }
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.plainText]
        panel.nameFieldStringValue = open.title.replacing("/", with: "-") + ".txt"
        guard panel.runModal() == .OK, let file = panel.url else { return }
        attempt { try Data(plainText(of: open).utf8).write(to: file) }
    }

    private func loadParagraphs() {
        guard let open else { return paragraphs = [] }
        guard edit.draft == nil else { return }
        attempt {
            // Damaged corrections must not hide the meeting.
            paragraphs = try paragraphs(of: open, edits: [])
            paragraphs = try paragraphs(of: open, edits: store.edits(of: open.id))
        }
    }

    /// Everything that was said until now. The page stands still while the user corrects something.
    private func plainText(of meeting: Meeting) -> String {
        let newest = try? paragraphs(of: meeting, edits: store.edits(of: meeting.id))
        return MeetingText.plainText(of: meeting, newest ?? paragraphs)
    }

    private func paragraphs(of meeting: Meeting, edits: [MeetingEdit]) throws -> [MeetingParagraph] {
        MeetingText.paragraphs(
            from: try store.lines(of: meeting.id), edits: edits, in: meeting.language,
            vocabulary: (try? vocabulary.load()) ?? Vocabulary()
        )
    }

    @discardableResult private func attempt(_ work: () throws -> Void) -> Bool {
        do {
            try work()
            problem = nil
            return true
        } catch {
            problem = error.localizedDescription
            return false
        }
    }
}
