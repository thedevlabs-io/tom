/// What a dictation or meeting process tells the menu bar app, one line each on standard output.
public enum HelperEvent: Equatable {
    case listening
    case askingForMicrophone
    /// The user has just allowed it, but the key that started the dictation was let go long ago.
    case microphoneAllowed
    case microphoneOff
    case problem(String)

    /// Tom put the text where the cursor is.
    case pasted(String)
    /// The text is only on the clipboard, because Tom may not paste.
    case copied(String)
    /// The user copied something else before Tom could paste, so the text is only in the menu and the history.
    case kept(String)
    case nothingHeard

    case meetingChanged
    case othersNotHeard
    /// Something is wrong, but the meeting is still being recorded.
    case warning(String)
    case meetingSaved
    case callEnded
    case meetingWentQuiet

    private static let withoutDetails: [(line: String, event: HelperEvent)] = [
        ("listening", .listening), ("asking for microphone", .askingForMicrophone),
        ("microphone allowed", .microphoneAllowed), ("microphone off", .microphoneOff),
        ("nothing heard", .nothingHeard),
        ("meeting changed", .meetingChanged), ("others not heard", .othersNotHeard),
        ("meeting saved", .meetingSaved), ("call ended", .callEnded), ("meeting went quiet", .meetingWentQuiet),
    ]
    private static let withText: [(prefix: String, event: (String) -> HelperEvent)] = [
        ("problem: ", problem), ("warning: ", warning), ("pasted: ", pasted), ("copied: ", copied), ("kept: ", kept),
    ]

    /// Whether the dictation or meeting is over.
    public var isFinal: Bool {
        switch self {
        case .listening, .askingForMicrophone, .meetingChanged, .othersNotHeard, .warning: false
        default: true
        }
    }

    public init?(line: String) {
        if let match = Self.withoutDetails.first(where: { $0.line == line }) {
            self = match.event
        } else if let match = Self.withText.first(where: { line.hasPrefix($0.prefix) }) {
            self = match.event(String(line.dropFirst(match.prefix.count)))
        } else {
            return nil
        }
    }

    public var line: String {
        switch self {
        case .problem(let text): "problem: " + text.replacing("\n", with: " ")
        case .warning(let text): "warning: " + text.replacing("\n", with: " ")
        case .pasted(let text): "pasted: " + text.replacing("\n", with: " ")
        case .copied(let text): "copied: " + text.replacing("\n", with: " ")
        case .kept(let text): "kept: " + text.replacing("\n", with: " ")
        default: Self.withoutDetails.first { $0.event == self }?.line ?? ""
        }
    }
}

/// What the window asks the menu bar app to do.
public enum WindowRequest: String, Sendable {
    case startMeeting
    case stopMeeting
    /// Shortcuts, or the languages that they are for, have changed.
    case useNewShortcuts
    /// The user is picking a shortcut, so the current ones must not react.
    case pauseShortcuts
    case askToPaste
}

/// What the menu bar app tells the window, one line each.
public enum WindowUpdate: Equatable, Sendable {
    case dictationsChanged
    case meetingsChanged
    case comeToFront
    /// The user wants to use a language without a model.
    case showModels
    /// Something the user should read.
    case notice(String)

    private static let withoutDetails: [String: WindowUpdate] = [
        "dictations changed": .dictationsChanged, "meetings changed": .meetingsChanged, "come to front": .comeToFront,
        "show models": .showModels,
    ]
    private static let noticePrefix = "notice: "

    public init?(line: String) {
        if let update = Self.withoutDetails[line] {
            self = update
        } else if line.hasPrefix(Self.noticePrefix) {
            self = .notice(String(line.dropFirst(Self.noticePrefix.count)))
        } else {
            return nil
        }
    }

    public var line: String {
        if case .notice(let text) = self { return Self.noticePrefix + text.replacing("\n", with: " ") }
        return Self.withoutDetails.first { $0.value == self }?.key ?? ""
    }
}
