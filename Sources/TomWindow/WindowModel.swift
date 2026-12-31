import AppKit
import Combine
import TomCore

enum Pane: String, CaseIterable, Identifiable {
    case dictations = "Dictations"
    case meetings = "Meetings"
    case shortcuts = "Shortcuts"
    case settings = "Settings"

    var id: Self { self }

    var icon: String {
        switch self {
        case .dictations: "text.quote"
        case .meetings: "person.2.wave.2"
        case .shortcuts: "keyboard"
        case .settings: "gearshape"
        }
    }
}

final class WindowModel: ObservableObject {
    @Published var pane: Pane? = .dictations
    let dictations: DictationsModel
    let meetings: MeetingsModel
    let options: OptionsModel

    init(dictations: DictationsModel, meetings: MeetingsModel, options: OptionsModel) {
        self.dictations = dictations
        self.meetings = meetings
        self.options = options
        signal(SIGPIPE, SIG_IGN)
        MenuBarLink.onUpdate { update in
            switch update {
            case .dictationsChanged: dictations.load()
            case .meetingsChanged: meetings.load()
            case .comeToFront: NSApp.activate()
            }
        }
    }
}

enum Clipboard {
    static func copy(_ text: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(text, forType: .string)
    }
}
