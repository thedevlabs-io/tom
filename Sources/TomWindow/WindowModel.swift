import AppKit
import TomCore

enum Pane: String, CaseIterable, Identifiable {
    case dictations = "Dictations"
    case meetings = "Meetings"
    case vocabulary = "Vocabulary"
    case shortcuts = "Shortcuts"
    case settings = "Settings"

    var id: Self { self }

    var icon: String {
        switch self {
        case .dictations: "waveform"
        case .meetings: "person.2"
        case .vocabulary: "character.book.closed"
        case .shortcuts: "command"
        case .settings: "slider.horizontal.3"
        }
    }
}

final class WindowModel: ObservableObject {
    static let shared = WindowModel(
        dictations: DictationsModel(), meetings: MeetingsModel(), vocabulary: VocabularyModel(), options: OptionsModel(),
        languages: LanguagesModel()
    )

    @Published var pane = Pane.dictations
    /// Shown for a moment at the bottom of the window.
    @Published private(set) var notice: String?
    let dictations: DictationsModel
    let meetings: MeetingsModel
    let vocabulary: VocabularyModel
    let options: OptionsModel
    let languages: LanguagesModel

    init(
        dictations: DictationsModel, meetings: MeetingsModel, vocabulary: VocabularyModel, options: OptionsModel,
        languages: LanguagesModel
    ) {
        self.dictations = dictations
        self.meetings = meetings
        self.vocabulary = vocabulary
        self.options = options
        self.languages = languages
        vocabulary.onChange = { meetings.load() }
        signal(SIGPIPE, SIG_IGN)
        MenuBarLink.onUpdate { [weak self] update in
            switch update {
            case .dictationsChanged: dictations.load()
            case .meetingsChanged: meetings.load()
            case .comeToFront: NSApp.activate()
            case .showLanguages:
                self?.pane = .settings
                NSApp.activate()
            case .notice(let text): self?.show(text)
            }
        }
    }

    private func show(_ text: String) {
        notice = text
        DispatchQueue.main.asyncAfter(deadline: .now() + 6) { [weak self] in
            if self?.notice == text { self?.notice = nil }
        }
    }
}

enum Clipboard {
    static func copy(_ text: String) {
        // Otherwise macOS would offer the text to the user's iPhone and other Macs.
        NSPasteboard.general.prepareForNewContents(with: .currentHostOnly)
        NSPasteboard.general.setString(text, forType: .string)
    }
}

enum DayName {
    static func of(_ day: Date) -> String {
        if Calendar.current.isDateInToday(day) { return "Today" }
        if Calendar.current.isDateInYesterday(day) { return "Yesterday" }
        return day.formatted(date: .long, time: .omitted)
    }
}
