import AppKit
import TomCore

enum Pane: String, CaseIterable, Identifiable {
    case dictations = "Dictations"
    case meetings = "Meetings"
    case vocabulary = "Vocabulary"
    case models = "Models"
    case shortcuts = "Shortcuts"
    case settings = "Settings"

    var id: Self { self }

    var icon: String {
        switch self {
        case .dictations: "waveform"
        case .meetings: "person.2"
        case .vocabulary: "character.book.closed"
        case .models: "cpu"
        case .shortcuts: "command"
        case .settings: "slider.horizontal.3"
        }
    }
}

final class WindowModel: ObservableObject {
    static let shared = WindowModel(
        dictations: DictationsModel(), meetings: MeetingsModel(), vocabulary: VocabularyModel(), options: OptionsModel(),
        models: ModelsModel()
    )

    @Published var pane = Pane.dictations { didSet { if pane != oldValue { saveDrafts() } } }
    /// Shown for a moment at the bottom of the window.
    @Published private(set) var notice: String?
    let dictations: DictationsModel
    let meetings: MeetingsModel
    let vocabulary: VocabularyModel
    let options: OptionsModel
    let models: ModelsModel

    init(
        dictations: DictationsModel, meetings: MeetingsModel, vocabulary: VocabularyModel, options: OptionsModel,
        models: ModelsModel
    ) {
        self.dictations = dictations
        self.meetings = meetings
        self.vocabulary = vocabulary
        self.options = options
        self.models = models
        vocabulary.onChange = { meetings.load() }
        signal(SIGPIPE, SIG_IGN)
        MenuBarLink.onUpdate { [weak self] update in
            switch update {
            case .dictationsChanged: dictations.load()
            case .meetingsChanged: meetings.load()
            case .comeToFront: NSApp.activate()
            case .showModels:
                self?.pane = .models
                NSApp.activate()
            case .notice(let text): self?.show(text)
            }
        }
    }

    /// Before a page or the window goes away. What can't be saved stays open.
    func saveDrafts() {
        for edit in [dictations.edit, meetings.edit] { _ = edit.leave() }
    }

    private func show(_ text: String) {
        notice = text
        DispatchQueue.main.asyncAfter(deadline: .now() + 6) { [weak self] in
            if self?.notice == text { self?.notice = nil }
        }
    }
}

enum DayName {
    static func of(_ day: Date) -> String {
        if Calendar.current.isDateInToday(day) { return "Today" }
        if Calendar.current.isDateInYesterday(day) { return "Yesterday" }
        return day.formatted(date: .long, time: .omitted)
    }
}
