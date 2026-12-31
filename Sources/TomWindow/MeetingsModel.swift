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
            edit.cancel()
            editedID = nil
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
            if let id = open?.id, !meetings.contains(where: { $0.id == id }) { open = nil }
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
        guard let id = open?.id else { return }
        editedID = paragraph.id
        edit.begin(paragraph.text) { [unowned self] text in attempt { try store.add(MeetingEdit(paragraph, text: text), to: id) } }
    }

    func deleteOpen() {
        guard let id = open?.id, attempt({ try store.delete(id) }) else { return }
        open = nil
        load()
    }

    func copyOpen() {
        if let open { Clipboard.copy(MeetingText.plainText(of: open, paragraphs)) }
    }

    func saveOpenAsFile() {
        guard let open else { return }
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.plainText]
        panel.nameFieldStringValue = open.title.replacing("/", with: "-") + ".txt"
        guard panel.runModal() == .OK, let file = panel.url else { return }
        attempt { try Data(MeetingText.plainText(of: open, paragraphs).utf8).write(to: file) }
    }

    private func loadParagraphs() {
        guard let open else { return paragraphs = [] }
        guard edit.draft == nil else { return }
        attempt {
            let lines = try store.lines(of: open.id), words = (try? vocabulary.load()) ?? Vocabulary()
            paragraphs = MeetingText.paragraphs(from: lines, in: open.language, vocabulary: words)
            paragraphs = MeetingText.paragraphs(from: lines, edits: try store.edits(of: open.id), in: open.language, vocabulary: words)
        }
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
